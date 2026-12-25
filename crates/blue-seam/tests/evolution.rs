use blue_seam::fault::{Fault, NonCanonical, VerifyRefusal};
use blue_seam::schema::{Layout, OVERLAP_FIXTURE, SHIPPING, V1};
use blue_seam::{read, to_flat, to_flat_in, verify_in, verify_signed_in, SeamBudget, SeamType};
use tatara_lisp_eval::value::MapKey;
use tatara_lisp_eval::Value;

fn battery() -> Value {
    Value::list(vec![
        Value::Nil,
        Value::Bool(true),
        Value::Int(-7),
        Value::Int(i64::MAX),
        Value::Float(2.5),
        Value::Str("é".into()),
        Value::Keyword("k".into()),
        Value::Symbol("s".into()),
        Value::list(vec![Value::Int(1), Value::list(vec![])]),
        Value::map(vec![(MapKey::Keyword("n".into()), Value::Int(3))]),
    ])
}

fn emit(schema: &'static blue_seam::Schema) -> Vec<u8> {
    to_flat_in(&SeamType::Value, &battery(), &mut SeamBudget::new(), schema)
        .unwrap()
        .0
}

fn take(buf: &[u8], catalogue: &blue_seam::Catalogue) -> Result<Vec<u8>, Fault> {
    let v = verify_in(buf, &SeamType::Value, &mut SeamBudget::new(), catalogue)?;
    let value = read::to_value_in(buf, &SeamType::Value, &v, catalogue)?;
    Ok(v1_bytes(&value))
}

fn v1_bytes(value: &Value) -> Vec<u8> {
    to_flat(&SeamType::Value, value, &mut SeamBudget::new())
        .unwrap()
        .0
}

fn int_tags(buf: &[u8], catalogue: &blue_seam::Catalogue) -> Vec<u8> {
    let v = verify_in(buf, &SeamType::Value, &mut SeamBudget::new(), catalogue).unwrap();
    let mut tags: Vec<u8> = v
        .layout
        .nodes
        .iter()
        .filter(|n| n.tag == Layout::Int.code())
        .map(|n| buf[n.slot_pos as usize])
        .collect();
    tags.dedup();
    tags
}

#[test]
fn the_shipping_writer_is_the_version_one_writer() {
    let plain = to_flat(&SeamType::Value, &battery(), &mut SeamBudget::new())
        .unwrap()
        .0;
    assert_eq!(plain, emit(&V1));
    assert_eq!(plain[0], 1);
}

#[test]
fn a_version_one_emitter_reaches_a_consumer_that_holds_both_versions() {
    let v1 = emit(SHIPPING.emitting());
    assert_eq!(take(&v1, &OVERLAP_FIXTURE).unwrap(), v1_bytes(&battery()));
    assert_eq!(take(&v1, &SHIPPING).unwrap(), v1_bytes(&battery()));
}

#[test]
fn a_version_two_emitter_moves_integers_to_the_new_tag_and_only_a_version_two_consumer_reads_it() {
    let v2 = emit(OVERLAP_FIXTURE.emitting());
    assert_eq!(v2[0], 2);
    assert_eq!(int_tags(&v2, &OVERLAP_FIXTURE), vec![10]);
    assert_eq!(int_tags(&emit(&V1), &SHIPPING), vec![2]);
    assert_eq!(take(&v2, &OVERLAP_FIXTURE).unwrap(), v1_bytes(&battery()));
    assert_eq!(
        take(&v2, &SHIPPING),
        Err(Fault::Verify(VerifyRefusal::BadVersion { tag: 2 }))
    );
}

#[test]
fn a_tag_a_later_version_adds_is_refused_by_tag_in_an_earlier_version() {
    let mut forged = emit(OVERLAP_FIXTURE.emitting());
    forged[0] = 1;
    match take(&forged, &OVERLAP_FIXTURE) {
        Err(Fault::Verify(VerifyRefusal::BadTag {
            tag: 10, expected, ..
        })) => {
            assert!(expected.contains("version 1"), "{expected}");
        }
        other => panic!("a v1 buffer carrying tag 10 was {other:?}"),
    }
}

#[test]
fn a_deprecated_tag_reads_in_its_later_version_but_is_never_its_canonical_form() {
    let mut old_ints = emit(&V1);
    old_ints[0] = 2;
    assert_eq!(
        take(&old_ints, &OVERLAP_FIXTURE).unwrap(),
        v1_bytes(&battery())
    );
    assert!(matches!(
        verify_signed_in(
            &old_ints,
            &SeamType::Value,
            &mut SeamBudget::new(),
            &OVERLAP_FIXTURE
        ),
        Err(Fault::Verify(VerifyRefusal::NonCanonical {
            why: NonCanonical::TrailingGarbage { .. },
            ..
        }))
    ));
    let v2 = emit(OVERLAP_FIXTURE.emitting());
    assert!(verify_signed_in(
        &v2,
        &SeamType::Value,
        &mut SeamBudget::new(),
        &OVERLAP_FIXTURE
    )
    .is_ok());
}

#[test]
fn a_version_no_catalogue_holds_is_refused_by_version() {
    let mut future = emit(&V1);
    future[0] = 3;
    for c in [&SHIPPING, &OVERLAP_FIXTURE] {
        assert_eq!(
            take(&future, c),
            Err(Fault::Verify(VerifyRefusal::BadVersion { tag: 3 }))
        );
    }
}
