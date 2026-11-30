use std::path::PathBuf;
use std::process::ExitCode;

use blue_seam::ty::{SeamType, NODE_HEADER, TAG_LIST, TAG_STR};
use blue_seam::{Fault, SeamBudget};
use serde_json::{json, Value as Json};
use tatara_lisp_eval::Value;

#[derive(clap::Subcommand)]
pub enum SeamCmd {
    #[command(
        about = "S1: marshal every corpus value through the seam — emit, verify, read back, compare structurally, and re-emit to compare bytes. The receipt is green only when every row round-trips and the canonical emission is byte-stable"
    )]
    Roundtrip {
        #[arg(
            value_name = "VALUES_JSON",
            help = "the value battery's receipt (rows with a wire column)"
        )]
        values: PathBuf,
    },
    #[command(
        about = "S2: derive the deterministic fault rows from the corpus buffers — bit flips at declared offsets (version byte, node pad, relative-offset high bit, length high bit), cyclic zero offsets, overlapping regions, misaligned targets, invalid UTF-8, trailing garbage — and refuse every one with its typed refusal. The receipt is green only when no row is accepted"
    )]
    Battery {
        #[arg(
            value_name = "VALUES_JSON",
            help = "the value battery's receipt (rows with a wire column)"
        )]
        values: PathBuf,
    },
}

pub fn run(cmd: SeamCmd) -> Result<ExitCode, String> {
    match cmd {
        SeamCmd::Roundtrip { values } => roundtrip(&values),
        SeamCmd::Battery { values } => battery(&values),
    }
}

fn read_rows(path: &PathBuf) -> Result<Vec<(String, Value)>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let json: Json = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let rows = json
        .as_array()
        .ok_or("the values receipt is not an array")?;
    let mut out = Vec::new();
    for row in rows {
        let name = row
            .get("name")
            .and_then(|v| v.as_str())
            .ok_or("a values row has no name")?
            .to_string();
        let Some(wire) = row.get("wire") else {
            continue;
        };
        let value =
            blue_seam::marshal::wire_to_value(wire).map_err(|e| format!("{name}: wire: {e}"))?;
        out.push((name, value));
    }
    Ok(out)
}

fn roundtrip(path: &PathBuf) -> Result<ExitCode, String> {
    let rows = read_rows(path)?;
    let ty = SeamType::Value;
    let mut receipts = Vec::new();
    let mut failures = Vec::new();
    for (name, value) in &rows {
        let mut budget = SeamBudget::new();
        let outcome = (|| -> Result<(), Fault> {
            let (bytes, layout) = blue_seam::to_flat(&ty, value, &mut budget)?;
            let verified = blue_seam::verify(&bytes, &ty, &mut budget)?;
            if verified.layout != layout {
                return Err(Fault::Marshal(
                    blue_seam::fault::MarshalRefusal::TypeMismatch {
                        expected: "verifier layout".to_string(),
                        found: "writer layout".to_string(),
                    },
                ));
            }
            let back = blue_seam::marshal::flat_to_sexp(&bytes, &verified)?;
            let (again, _) = blue_seam::to_flat(&ty, &back, &mut budget)?;
            if again != bytes {
                return Err(Fault::Marshal(
                    blue_seam::fault::MarshalRefusal::TypeMismatch {
                        expected: "canonical emission".to_string(),
                        found: "re-emitted bytes differ".to_string(),
                    },
                ));
            }
            Ok(())
        })();
        match outcome {
            Ok(()) => {
                receipts.push(json!({"name": name, "ok": true, "bytes": bytes_hex(&ty, value)}))
            }
            Err(e) => failures.push(json!({"name": name, "fault": e.to_string()})),
        }
    }
    let receipt = json!({
        "schema": "blue-seam-s1/1",
        "rows": receipts.len(),
        "failures": failures,
    });
    println!("{receipt}");
    if failures.is_empty() {
        Ok(ExitCode::SUCCESS)
    } else {
        Err(format!(
            "S1: {} row(s) failed the round-trip",
            failures.len()
        ))
    }
}

fn bytes_hex(ty: &SeamType, value: &Value) -> String {
    let mut budget = SeamBudget::new();
    match blue_seam::to_flat(ty, value, &mut budget) {
        Ok((bytes, _)) => blue_seam::hex_encode(&bytes),
        Err(_) => String::new(),
    }
}

struct Row {
    name: String,
    expect: &'static str,
    buffer: Vec<u8>,
    signed: bool,
}

fn battery(path: &PathBuf) -> Result<ExitCode, String> {
    let rows = read_rows(path)?;
    let ty = SeamType::Value;
    let mut fault_rows: Vec<Row> = Vec::new();
    for (name, value) in &rows {
        let mut budget = SeamBudget::new();
        let Ok((bytes, layout)) = blue_seam::to_flat(&ty, value, &mut budget) else {
            continue;
        };
        let total = bytes.len() as u64;
        let Some(first) = layout.nodes.first() else {
            continue;
        };
        let mut add =
            |suffix: &str, expect: &'static str, signed: bool, mutate: &dyn Fn(&mut Vec<u8>)| {
                let mut buffer = bytes.clone();
                mutate(&mut buffer);
                fault_rows.push(Row {
                    name: format!("{name}/{suffix}"),
                    expect,
                    buffer,
                    signed,
                });
            };
        let pad = (first.slot_pos + 1) as usize;
        add("version", "bad_version", false, &|b| b[0] ^= 1);
        add("pad", "non_canonical", false, &|b| b[pad] ^= 1);
        add("pad-signed", "non_canonical", true, &|b| b[pad] ^= 1);
        add("trailing", "non_canonical", false, &|b| b.push(0x41));
        if let Some(node) = layout.nodes.iter().find(|n| is_reference(n.tag)) {
            let rel_at = (node.slot_pos + NODE_HEADER) as usize;
            add("rel-negative", "oob_offset", false, &|b| {
                b[rel_at + 3] ^= 0x80
            });
            add("len-huge", "oob_offset", false, &|b| b[rel_at + 7] ^= 0x80);
            add("cyclic", "non_canonical", false, &|b| {
                b[rel_at..rel_at + 4].copy_from_slice(&0i32.to_le_bytes())
            });
        }
        let strings: Vec<_> = layout
            .nodes
            .iter()
            .filter(|n| n.tag == TAG_STR && n.len > 0)
            .collect();
        if let Some(v0) = strings.first() {
            let target = v0.target as usize;
            add("bad-utf8", "bad_utf8", false, &|b| b[target] ^= 0x80);
        }
        if let (Some(v0), Some(victim)) = (strings.first(), strings.iter().max_by_key(|n| n.target))
        {
            let start = victim.target as usize;
            let end = start + v0.len as usize;
            let rel = victim.target as i64 - (v0.slot_pos + NODE_HEADER) as i64;
            if victim.target != v0.target
                && end as u64 <= total
                && rel > 0
                && std::str::from_utf8(&bytes[start..end]).is_ok()
            {
                let rel_at = (v0.slot_pos + NODE_HEADER) as usize;
                add("overlap", "overlap", false, &|b| {
                    b[rel_at..rel_at + 4].copy_from_slice(&(rel as i32).to_le_bytes())
                });
            }
        }
        if let Some(list) = layout.nodes.iter().find(|n| n.tag == TAG_LIST && n.len > 0) {
            let rel_at = (list.slot_pos + NODE_HEADER) as usize;
            let rel = list.rel as i32;
            add("misaligned", "bad_alignment", false, &|b| {
                b[rel_at..rel_at + 4].copy_from_slice(&(rel + 1).to_le_bytes())
            });
        }
    }
    let mut refused = 0usize;
    let mut mismatches = Vec::new();
    for row in &fault_rows {
        let mut budget = SeamBudget::new();
        let outcome = if row.signed {
            blue_seam::verify_signed(&row.buffer, &ty, &mut budget)
        } else {
            blue_seam::verify(&row.buffer, &ty, &mut budget)
        };
        match outcome {
            Err(fault) => {
                if refusal_name(&fault) == row.expect {
                    refused += 1;
                } else {
                    mismatches.push(json!({
                        "name": row.name,
                        "expect": row.expect,
                        "got": fault.to_string(),
                    }));
                }
            }
            Ok(_) => mismatches.push(json!({
                "name": row.name,
                "expect": row.expect,
                "got": "ACCEPTED",
            })),
        }
    }
    let receipt = json!({
        "schema": "blue-seam-s2/1",
        "rows": fault_rows.len(),
        "refused": refused,
        "mismatches": mismatches,
    });
    println!("{receipt}");
    if mismatches.is_empty() {
        Ok(ExitCode::SUCCESS)
    } else {
        Err(format!(
            "S2: {} fault row(s) were not refused with their typed refusal",
            mismatches.len()
        ))
    }
}

fn is_reference(tag: u8) -> bool {
    tag >= TAG_STR
}

fn refusal_name(fault: &Fault) -> String {
    match fault {
        Fault::Verify(blue_seam::fault::VerifyRefusal::OobOffset { .. }) => "oob_offset".into(),
        Fault::Verify(blue_seam::fault::VerifyRefusal::BadTag { .. }) => "bad_tag".into(),
        Fault::Verify(blue_seam::fault::VerifyRefusal::Overlap { .. }) => "overlap".into(),
        Fault::Verify(blue_seam::fault::VerifyRefusal::NonCanonical { .. }) => {
            "non_canonical".into()
        }
        Fault::Verify(blue_seam::fault::VerifyRefusal::BadAlignment { .. }) => {
            "bad_alignment".into()
        }
        Fault::Verify(blue_seam::fault::VerifyRefusal::BadUtf8 { .. }) => "bad_utf8".into(),
        Fault::Verify(blue_seam::fault::VerifyRefusal::BadVersion { .. }) => "bad_version".into(),
        other => format!("{other}"),
    }
}
