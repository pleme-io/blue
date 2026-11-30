use blue_seam::fault::{Fault, VerifyRefusal};
use blue_seam::ty::{StructField, SeamType, VERSION};
use blue_seam::{verify, verify_signed, Layout, SeamBudget, Verified};
use std::sync::Arc;
use tatara_lisp_eval::value::MapKey;
use tatara_lisp_eval::Value;

fn typed_ty() -> SeamType {
    SeamType::Struct(vec![
        StructField {
            name: "tag".into(),
            ty: SeamType::Str,
        },
        StructField {
            name: "n".into(),
            ty: SeamType::I64,
        },
        StructField {
            name: "big".into(),
            ty: SeamType::Str,
        },
    ])
}

fn list_ty() -> SeamType {
    SeamType::Struct(vec![
        StructField {
            name: "xs".into(),
            ty: SeamType::List(Box::new(SeamType::I64)),
        },
        StructField {
            name: "tail".into(),
            ty: SeamType::Str,
        },
    ])
}

fn str_map(pairs: &[(&str, Value)]) -> Value {
    Value::map(
        pairs
            .iter()
            .map(|(k, v)| (MapKey::Keyword(Arc::from(*k)), v.clone())),
    )
}

fn typed_value() -> Value {
    str_map(&[
        ("tag", Value::Str(Arc::from("abcdef"))),
        ("n", Value::Int(-3)),
        ("big", Value::Str(Arc::from("0123456789"))),
    ])
}

fn list_value() -> Value {
    str_map(&[
        (
            "xs",
            Value::list([Value::Int(1), Value::Int(2), Value::Int(3)]),
        ),
        ("tail", Value::Str(Arc::from("end"))),
    ])
}

fn value_sample() -> Value {
    str_map(&[
        (
            "a",
            Value::list([
                Value::Int(1),
                Value::Str(Arc::from("two")),
                Value::Keyword(Arc::from("three")),
            ]),
        ),
        ("b", Value::Str(Arc::from("payload"))),
    ])
}

fn emit(ty: &SeamType, v: &Value) -> (Vec<u8>, Layout) {
    blue_seam::to_flat(ty, v, &mut SeamBudget::new()).expect("emit")
}

fn refusal_name(err: &Fault) -> String {
    match err {
        Fault::Verify(VerifyRefusal::OobOffset { .. }) => "oob_offset".into(),
        Fault::Verify(VerifyRefusal::BadTag { .. }) => "bad_tag".into(),
        Fault::Verify(VerifyRefusal::Overlap { .. }) => "overlap".into(),
        Fault::Verify(VerifyRefusal::NonCanonical { .. }) => "non_canonical".into(),
        Fault::Verify(VerifyRefusal::BadAlignment { .. }) => "bad_alignment".into(),
        Fault::Verify(VerifyRefusal::BadUtf8 { .. }) => "bad_utf8".into(),
        Fault::Verify(VerifyRefusal::BadVersion { .. }) => "bad_version".into(),
        other => format!("{other}"),
    }
}

struct Row {
    name: String,
    buffer: Vec<u8>,
    signed: bool,
    expect: &'static str,
}

fn bit(bytes: &mut [u8], at: usize) {
    bytes[at] ^= 0x80;
}

fn battery() -> Vec<Row> {
    let mut rows = Vec::new();

    let (bytes, layout) = emit(&typed_ty(), &typed_value());
    rows.push(Row {
        name: "typed/version".into(),
        buffer: {
            let mut b = bytes.clone();
            b[0] ^= 1;
            b
        },
        signed: false,
        expect: "bad_version",
    });
    let tag_node = &layout.nodes[0];
    rows.push(Row {
        name: "typed/tag-flip".into(),
        buffer: {
            let mut b = bytes.clone();
            b[tag_node.slot_pos as usize] ^= 1;
            b
        },
        signed: false,
        expect: "bad_tag",
    });
    rows.push(Row {
        name: "typed/pad-flip".into(),
        buffer: {
            let mut b = bytes.clone();
            b[(tag_node.slot_pos + 1) as usize] ^= 1;
            b
        },
        signed: false,
        expect: "non_canonical",
    });
    rows.push(Row {
        name: "typed/pad-flip-signed".into(),
        buffer: {
            let mut b = bytes.clone();
            b[(tag_node.slot_pos + 1) as usize] ^= 1;
            b
        },
        signed: true,
        expect: "non_canonical",
    });
    rows.push(Row {
        name: "typed/rel-negative".into(),
        buffer: {
            let mut b = bytes.clone();
            bit(&mut b, (tag_node.slot_pos + 11) as usize);
            b
        },
        signed: false,
        expect: "oob_offset",
    });
    rows.push(Row {
        name: "typed/len-huge".into(),
        buffer: {
            let mut b = bytes.clone();
            bit(&mut b, (tag_node.slot_pos + 15) as usize);
            b
        },
        signed: false,
        expect: "oob_offset",
    });
    let big_node = &layout.nodes[1];
    rows.push(Row {
        name: "typed/overlap".into(),
        buffer: {
            let mut b = bytes.clone();
            let rel_at = (tag_node.slot_pos + 8) as usize;
            let rel = big_node.target as i64 - (tag_node.slot_pos + 8) as i64;
            b[rel_at..rel_at + 4].copy_from_slice(&(rel as i32).to_le_bytes());
            b
        },
        signed: false,
        expect: "overlap",
    });
    rows.push(Row {
        name: "typed/cyclic-zero".into(),
        buffer: {
            let mut b = bytes.clone();
            let rel_at = (tag_node.slot_pos + 8) as usize;
            b[rel_at..rel_at + 4].copy_from_slice(&0i32.to_le_bytes());
            b
        },
        signed: false,
        expect: "non_canonical",
    });
    let tag_target = tag_node.target as usize;
    rows.push(Row {
        name: "typed/bad-utf8".into(),
        buffer: {
            let mut b = bytes.clone();
            b[tag_target] ^= 0x80;
            b
        },
        signed: false,
        expect: "bad_utf8",
    });
    rows.push(Row {
        name: "typed/trailing-garbage".into(),
        buffer: {
            let mut b = bytes.clone();
            b.push(0x41);
            b
        },
        signed: false,
        expect: "non_canonical",
    });

    let (lbytes, llayout) = emit(&list_ty(), &list_value());
    let xs_node = &llayout.nodes[0];
    rows.push(Row {
        name: "list/misaligned-target".into(),
        buffer: {
            let mut b = lbytes.clone();
            let rel_at = (xs_node.slot_pos + 8) as usize;
            let rel = i32::from_le_bytes([b[rel_at], b[rel_at + 1], b[rel_at + 2], b[rel_at + 3]]);
            b[rel_at..rel_at + 4].copy_from_slice(&(rel + 1).to_le_bytes());
            b
        },
        signed: false,
        expect: "bad_alignment",
    });

    let (vbytes, vlayout) = emit(&SeamType::Value, &value_sample());
    rows.push(Row {
        name: "value/version".into(),
        buffer: {
            let mut b = vbytes.clone();
            b[0] ^= 1;
            b
        },
        signed: false,
        expect: "bad_version",
    });
    let first = &vlayout.nodes[0];
    rows.push(Row {
        name: "value/rel-negative".into(),
        buffer: {
            let mut b = vbytes.clone();
            bit(&mut b, (first.slot_pos + 11) as usize);
            b
        },
        signed: false,
        expect: "oob_offset",
    });
    rows.push(Row {
        name: "value/len-huge".into(),
        buffer: {
            let mut b = vbytes.clone();
            bit(&mut b, (first.slot_pos + 15) as usize);
            b
        },
        signed: false,
        expect: "oob_offset",
    });
    rows.push(Row {
        name: "value/trailing-garbage".into(),
        buffer: {
            let mut b = vbytes.clone();
            b.push(0x41);
            b
        },
        signed: false,
        expect: "non_canonical",
    });
    rows.push(Row {
        name: "value/pad-flip".into(),
        buffer: {
            let mut b = vbytes.clone();
            b[(first.slot_pos + 1) as usize] ^= 1;
            b
        },
        signed: false,
        expect: "non_canonical",
    });
    rows
}

fn run_row(row: &Row) -> Result<Verified, Fault> {
    let ty = if row.name.starts_with("value/") {
        SeamType::Value
    } else if row.name.starts_with("list/") {
        list_ty()
    } else {
        typed_ty()
    };
    let mut budget = SeamBudget::new();
    if row.signed {
        verify_signed(&row.buffer, &ty, &mut budget)
    } else {
        verify(&row.buffer, &ty, &mut budget)
    }
}

#[test]
fn s2_every_battery_row_is_refused_with_its_typed_name() {
    let rows = battery();
    let mut report = Vec::new();
    for row in &rows {
        let outcome = run_row(row).err();
        let got = outcome
            .as_ref()
            .map(refusal_name)
            .unwrap_or_else(|| "ACCEPTED".to_string());
        report.push(format!("{:>28}: {got}", row.name));
        assert_eq!(
            got, row.expect,
            "row {} refused as {got}, expected {}",
            row.name, row.expect
        );
    }
    println!("fault battery receipt:\n{}", report.join("\n"));
}

#[test]
fn red_run_without_the_verifier_the_rows_are_not_refused() {
    let rows = battery();
    let mut receipt = Vec::new();
    let mut unchecked_accepted = 0usize;
    let mut panicked = Vec::new();
    for row in &rows {
        let ty = if row.name.starts_with("value/") {
            SeamType::Value
        } else if row.name.starts_with("list/") {
            list_ty()
        } else {
            typed_ty()
        };
        let root = blue_seam::ty::align_up(1, ty.align().unwrap_or(1).max(1));
        let verified = Verified {
            layout: Layout {
                total: row.buffer.len() as u64,
                root,
                nodes: Vec::new(),
            },
            root,
        };
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            blue_seam::read::to_value(&row.buffer, &verified)
        }));
        let verdict = match &outcome {
            Ok(Ok(_)) => {
                unchecked_accepted += 1;
                "accepted (misread)"
            }
            Ok(Err(_)) => "read-error",
            Err(_) => {
                panicked.push(row.name.clone());
                "panic"
            }
        };
        receipt.push(format!("{:>28}: {verdict}", row.name));
        let _ = ty;
    }
    println!(
        "red-run receipt (verifier disabled, unchecked reads):\n{}",
        receipt.join("\n")
    );
    assert!(
        unchecked_accepted > 0,
        "no row passed unchecked: the red run proves nothing"
    );
    assert!(
        panicked.is_empty(),
        "an unchecked read panicked instead of faulting: {panicked:?}"
    );
}

#[test]
fn base_alignment_is_checked_at_the_api_boundary() {
    let err = blue_seam::verify::base_alignment(8).expect_err("misaligned base");
    assert_eq!(refusal_name(&err), "bad_alignment");
    blue_seam::verify::base_alignment(16).expect("aligned base");
}

#[test]
fn unknown_version_refuses_by_name() {
    let (mut bytes, _) = emit(&SeamType::Value, &Value::Nil);
    bytes[0] = 9;
    let err = verify(&bytes, &SeamType::Value, &mut SeamBudget::new()).expect_err("version");
    assert_eq!(refusal_name(&err), "bad_version");
    assert_eq!(VERSION, 1);
}
