use std::path::PathBuf;
use std::process::ExitCode;

use blue_seam::ty::SeamType;
use blue_seam::{Fault, SeamBudget};
use serde_json::{json, Value as Json};
use tatara_lisp_eval::Value;

#[derive(clap::Subcommand)]
pub enum SeamCmd {
    #[command(
        about = "S1: marshal every corpus value through the seam — emit, verify, read back, compare structurally, and re-emit to compare bytes. The receipt is green only when every row round-trips and the canonical emission is byte-stable"
    )]
    Roundtrip {
        #[arg(value_name = "VALUES_JSON", help = "the value battery's receipt (rows with a wire column)")]
        values: PathBuf,
    },
    #[command(
        about = "S2: derive the deterministic fault rows from the corpus buffers — bit flips at declared offsets (version byte, node pad, relative-offset high bit, length high bit), cyclic zero offsets, overlapping regions, misaligned targets, invalid UTF-8, trailing garbage — and refuse every one with its typed refusal. The receipt is green only when no row is accepted"
    )]
    Battery {
        #[arg(value_name = "VALUES_JSON", help = "the value battery's receipt (rows with a wire column)")]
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
    let json: Json =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let rows = json.as_array().ok_or("the values receipt is not an array")?;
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
        let value = blue_seam::marshal::wire_to_value(wire)
            .map_err(|e| format!("{name}: wire: {e}"))?;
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
                return Err(Fault::Marshal(blue_seam::fault::MarshalRefusal::TypeMismatch {
                    expected: "verifier layout".to_string(),
                    found: "writer layout".to_string(),
                }));
            }
            let back = blue_seam::marshal::flat_to_sexp(&bytes, &verified)?;
            let (again, _) = blue_seam::to_flat(&ty, &back, &mut budget)?;
            if again != bytes {
                return Err(Fault::Marshal(blue_seam::fault::MarshalRefusal::TypeMismatch {
                    expected: "canonical emission".to_string(),
                    found: "re-emitted bytes differ".to_string(),
                }));
            }
            Ok(())
        })();
        match outcome {
            Ok(()) => receipts.push(json!({"name": name, "ok": true, "bytes": bytes_hex(&ty, value)})),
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
        Err(format!("S1: {} row(s) failed the round-trip", failures.len()))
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
        let total = bytes.len();
        let first = match layout.nodes.first() {
            Some(n) => n,
            None => continue,
        };
        fn push(
            fault_rows: &mut Vec<Row>,
            name: &str,
            bytes: &[u8],
            base: u64,
            suffix: &str,
            expect: &'static str,
            mutate: &dyn Fn(&mut Vec<u8>, u64),
        ) {
            let mut b = bytes.to_vec();
            mutate(&mut b, base);
            fault_rows.push(Row {
                name: format!("{name}/{suffix}"),
                expect,
                buffer: b,
                signed: false,
            });
        }
        push(fault_rows, name, bytes, first.slot_pos, "version", "bad_version", &|b, _| {
            b[0] ^= 1
        });
        push(
            fault_rows,
            name,
            bytes,
            first.slot_pos,
            "pad",
            "non_canonical",
            &|b, base| b[(base + 1) as usize] ^= 1,
        );
        {
            let mut b = bytes.clone();
            b[(first.slot_pos + 1) as usize] ^= 1;
            fault_rows.push(Row {
                name: format!("{name}/pad-signed"),
                expect: "non_canonical",
                buffer: b,
                signed: true,
            });
        }
        push(fault_rows, name, bytes, first.slot_pos, "rel-negative", "oob_offset", &|b, base| {
            b[(base + 11) as usize] ^= 0x80
        });
        push(fault_rows, name, bytes, first.slot_pos, "len-huge", "oob_offset", &|b, base| {
            b[(base + 15) as usize] ^= 0x80
        });
        push(fault_rows, name, bytes, first.slot_pos, "cyclic", "non_canonical", &|b, base| {
            let at = (base + 8) as usize;
            b[at..at + 4].copy_from_slice(&0i32.to_le_bytes());
        });
        push(fault_rows, name, bytes, first.slot_pos, "trailing", "non_canonical", &|b, _| b.push(0x41));
        if let Some(str_node) = layout
            .nodes
            .iter()
            .find(|n| n.tag == blue_seam::ty::TAG_STR && n.len > 0)
        {
            let target = str_node.target as usize;
            push(fault_rows, name, bytes, first.slot_pos, "bad-utf8", "bad_utf8", &|b, _| b[target] ^= 0x80);
        }
        if let (Some(v0), Some(victim)) = (
            layout
                .nodes
                .iter()
                .find(|n| n.tag == blue_seam::ty::TAG_STR && n.len > 0),
            layout
                .nodes
                .iter()
                .filter(|n| n.tag == blue_seam::ty::TAG_STR && n.len > 0)
                .max_by_key(|n| n.target),
        ) {
            if victim.target != v0.target
                && victim.target as u64 + v0.len as u64 <= total as u64
            {
                let rel = victim.target as i64 - (v0.slot_pos + 8) as i64;
                if rel > 0 {
                    push("overlap", "overlap", &|b| {
                        let at = (v0.slot_pos + 8) as usize;
                        b[at..at + 4].copy_from_slice(&(rel as i32).to_le_bytes());
                    });
                }
            }
        }
        if let Some(mid) = layout.nodes.iter().find(|n| {
            n.target > 0
                && n.target + n.len as u64 < total as u64
                && n.tag == blue_seam::ty::TAG_LIST
        }) {
            let rel_at = (mid.slot_pos + 8) as usize;
            let rel = i32::from_le_bytes([
                bytes[rel_at],
                bytes[rel_at + 1],
                bytes[rel_at + 2],
                bytes[rel_at + 3],
            ]);
            if mid.target + 1 <= total as u64 {
                push("misaligned", "bad_alignment", &|b| {
                    b[rel_at..rel_at + 4].copy_from_slice(&(rel + 1).to_le_bytes());
                });
            }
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

fn refusal_name(fault: &Fault) -> String {
    match fault {
        Fault::Verify(blue_seam::fault::VerifyRefusal::OobOffset { .. }) => "oob_offset".into(),
        Fault::Verify(blue_seam::fault::VerifyRefusal::BadTag { .. }) => "bad_tag".into(),
        Fault::Verify(blue_seam::fault::VerifyRefusal::Overlap { .. }) => "overlap".into(),
        Fault::Verify(blue_seam::fault::VerifyRefusal::NonCanonical { .. }) => "non_canonical".into(),
        Fault::Verify(blue_seam::fault::VerifyRefusal::BadAlignment { .. }) => "bad_alignment".into(),
        Fault::Verify(blue_seam::fault::VerifyRefusal::BadUtf8 { .. }) => "bad_utf8".into(),
        Fault::Verify(blue_seam::fault::VerifyRefusal::BadVersion { .. }) => "bad_version".into(),
        other => format!("{other}"),
    }
}
