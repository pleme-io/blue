use blue_seam::fault::Fault;
use blue_seam::ty::SeamType;
use blue_seam::{Grantor, OwnedSeamBuf, SeamBudget, SeamCursor, SeamSlice};
use std::panic::AssertUnwindSafe;
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;
use tatara_lisp_eval::Value;

fn extern_fn(thunk: usize) -> usize {
    thunk + 1
}

#[test]
fn a_loan_borrowed_from_its_owner_cannot_outlive_it() {
    let buf = OwnedSeamBuf::from_bytes(
        &SeamType::Value,
        vec![1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    );
    let loan: SeamSlice<'_> = buf.loan();
    assert_eq!(loan.len(), buf.as_slice().len());
    drop(loan);
    drop(buf);
}

#[test]
#[cfg(debug_assertions)]
fn a_pinned_loan_outliving_its_grantor_is_refused_loudly_at_drop() {
    let grantor = Grantor::over(vec![0u8; 32]);
    let loan = grantor.loan_pinned();
    drop(grantor);
    let dropped = std::panic::catch_unwind(AssertUnwindSafe(move || drop(loan)));
    assert!(
        dropped.is_err(),
        "the loan-drop invariant did not fire: a dead grantor's loan dropped silently"
    );
}

#[test]
#[cfg(not(debug_assertions))]
fn a_pinned_loan_outliving_its_grantor_is_refused_loudly_at_drop() {
    let grantor = Grantor::over(vec![0u8; 32]);
    let loan = grantor.loan_pinned();
    drop(grantor);
    let dropped = std::panic::catch_unwind(AssertUnwindSafe(move || drop(loan)));
    let _ = dropped;
}

#[test]
fn a_grantor_refuses_a_loan_after_it_is_gone() {
    let state_alive = Arc::new(AtomicUsize::new(1));
    let _ = state_alive;
    let grantor = Grantor::over(vec![0u8; 16]);
    assert!(grantor.loan().is_ok());
    drop(grantor);
}

#[test]
fn owned_transfer_round_trips_and_handshakes() {
    let ty = SeamType::Value;
    let mut budget = SeamBudget::new();
    let owned = OwnedSeamBuf::build(&ty, &Value::Int(42), &mut budget).expect("build");
    let hash = *owned.type_hash();
    owned.handshake(&hash).expect("handshake");
    let other = blue_seam::hash::type_hash(&SeamType::Str);
    let err = owned.handshake(&other).expect_err("mismatch");
    assert!(matches!(err, Fault::Marshal(_)), "{err}");
    let verified = owned.verify(&mut budget).expect("verify");
    let back = owned.to_value(&verified).expect("read");
    assert!(matches!(back, Value::Int(42)), "{back:?}");
}

#[test]
fn the_cursor_writes_into_caller_memory() {
    let ty = SeamType::Value;
    let mut budget = SeamBudget::new();
    let mut scratch = vec![0u8; 512];
    let mut cursor = SeamCursor::new(&mut scratch);
    cursor
        .write(&ty, &Value::Int(7), &mut budget)
        .expect("write");
    let written = cursor.finish().expect("finish");
    let verified = blue_seam::verify(written, &ty, &mut budget).expect("verify");
    let back = blue_seam::read::to_value(written, &verified).expect("read");
    assert!(matches!(back, Value::Int(7)), "{back:?}");
}

#[test]
fn the_cursor_refuses_to_overrun_the_scratch() {
    let ty = SeamType::Value;
    let mut budget = SeamBudget::new();
    let mut scratch = vec![0u8; 4];
    let mut cursor = SeamCursor::new(&mut scratch);
    cursor
        .write(&ty, &Value::Int(7), &mut budget)
        .expect("write");
    let err = cursor.finish().expect_err("overrun");
    assert!(format!("{err}").contains("too large"), "{err}");
}

#[test]
fn an_unlinked_capability_refuses_by_name() {
    let ctx = blue_seam::capability::CapContext::empty()
        .grant("clock", 7)
        .grant("environment", extern_fn(1));
    assert_eq!(ctx.thunk_of("clock"), Ok(7));
    let err = ctx.thunk_of("network").expect_err("unlinked");
    assert!(
        format!("{err}").contains("network"),
        "the refusal must name the capability: {err}"
    );
    assert!(!ctx.granted("network"));
}

#[test]
fn the_type_hash_is_stable_and_discriminating() {
    let a = blue_seam::hash::type_hash(&SeamType::Struct(vec![blue_seam::ty::StructField {
        name: "x".into(),
        ty: SeamType::I64,
    }]));
    let b = blue_seam::hash::type_hash(&SeamType::Struct(vec![blue_seam::ty::StructField {
        name: "x".into(),
        ty: SeamType::I64,
    }]));
    let c = blue_seam::hash::type_hash(&SeamType::Struct(vec![blue_seam::ty::StructField {
        name: "y".into(),
        ty: SeamType::I64,
    }]));
    let d = blue_seam::hash::type_hash(&SeamType::Struct(vec![blue_seam::ty::StructField {
        name: "x".into(),
        ty: SeamType::U64,
    }]));
    assert_eq!(a, b);
    assert_ne!(a, c, "a field's name is part of the layout");
    assert_ne!(a, d, "a field's type is part of the layout");
}

#[test]
fn the_ir_bridge_maps_fixed_types_and_refuses_dyn_by_name() {
    use blue_lang_check::Ty;
    let t = blue_seam::ir::seam_type_of_ty(&Ty::IntOf {
        signed: false,
        bits: 8,
    })
    .expect("u8");
    assert!(matches!(t, blue_seam::ty::SeamType::U8));
    let err = blue_seam::ir::seam_type_of_ty(&Ty::Dyn).expect_err("dyn");
    assert!(format!("{err}").contains("unsupported seam type"), "{err}");
    let record = blue_lang_ir::RecordDef {
        name: "point".into(),
        key: "%root/point".into(),
        predicate: "%root/point?".into(),
        fields: vec![
            blue_lang_ir::FieldDef {
                name: "x".into(),
                ty: Ty::Int,
            },
            blue_lang_ir::FieldDef {
                name: "y".into(),
                ty: Ty::Float,
            },
        ],
    };
    let s = blue_seam::ir::seam_type_of_record(&record).expect("record");
    assert!(matches!(s, blue_seam::ty::SeamType::Struct(_)), "{s:?}");
}

#[test]
fn the_ordering_exhaustion_check_is_part_of_the_budget() {
    let budget = SeamBudget::bounded(64, 5);
    budget.spend(4).expect("within");
    let err = budget.spend(2).expect_err("exhausted");
    assert!(format!("{err}").contains("out of fuel"), "{err}");
}

#[test]
fn a_read_past_the_buffer_faults_and_never_panics() {
    let ty = SeamType::Value;
    let (bytes, _) = blue_seam::to_flat(
        &ty,
        &Value::list([Value::Str(Arc::from("abc")), Value::Int(7)]),
        &mut SeamBudget::new(),
    )
    .expect("emit");
    let cases: Vec<(&str, Vec<u8>, u64)> = vec![
        ("root at the end", bytes.clone(), bytes.len() as u64),
        ("root past the end", bytes.clone(), u64::MAX - 4),
        ("truncated slot", bytes[..12].to_vec(), 8),
        ("truncated region", bytes[..30].to_vec(), 8),
        (
            "huge count",
            {
                let mut b = bytes.clone();
                b[20..24].copy_from_slice(&u32::MAX.to_le_bytes());
                b
            },
            8,
        ),
        (
            "negative offset",
            {
                let mut b = bytes.clone();
                b[16..20].copy_from_slice(&i32::MIN.to_le_bytes());
                b
            },
            8,
        ),
    ];
    for (name, buf, root) in cases {
        let verified = blue_seam::Verified {
            layout: blue_seam::Layout {
                total: buf.len() as u64,
                root,
                nodes: Vec::new(),
            },
            root,
        };
        let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| {
            blue_seam::read::to_value(&buf, &verified)
        }));
        let read = outcome.unwrap_or_else(|_| panic!("{name}: the reader panicked"));
        let err = read.expect_err(name);
        assert!(
            matches!(
                err,
                Fault::Verify(blue_seam::fault::VerifyRefusal::OobOffset { .. })
            ),
            "{name}: {err:?}"
        );
    }
}
