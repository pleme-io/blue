use std::sync::Arc;

use blue_seam::cost::{crossing, flat_bytes, path_of, Crossing, Path};
use blue_seam::ty::{SeamType, StructField};
use blue_seam::SeamBudget;
use tatara_lisp_eval::value::MapKey;
use tatara_lisp_eval::Value;

fn field(name: &str, ty: SeamType) -> StructField {
    StructField {
        name: name.into(),
        ty,
    }
}

fn record(pairs: &[(&str, Value)]) -> Value {
    Value::map(
        pairs
            .iter()
            .map(|(k, v)| (MapKey::Keyword(Arc::from(*k)), v.clone())),
    )
}

fn measured(ty: &SeamType, v: &Value) -> u64 {
    let mut budget = SeamBudget::new();
    let (bytes, layout) = blue_seam::to_flat(ty, v, &mut budget).expect("emit");
    assert_eq!(
        bytes.len() as u64,
        layout.total,
        "the layout's total is the buffer it wrote"
    );
    bytes.len() as u64
}

fn cases() -> Vec<(SeamType, Value)> {
    vec![
        (SeamType::I64, Value::Int(-7)),
        (SeamType::U8, Value::Int(200)),
        (SeamType::I32, Value::Int(-70_000)),
        (SeamType::F64, Value::Float(2.5)),
        (SeamType::Bool, Value::Bool(true)),
        (
            SeamType::Struct(vec![field("x", SeamType::I64), field("y", SeamType::I64)]),
            record(&[("x", Value::Int(1)), ("y", Value::Int(2))]),
        ),
        (
            SeamType::Struct(vec![
                field("a", SeamType::U8),
                field("b", SeamType::I64),
                field("c", SeamType::U16),
            ]),
            record(&[
                ("a", Value::Int(1)),
                ("b", Value::Int(2)),
                ("c", Value::Int(3)),
            ]),
        ),
        (
            SeamType::Struct(vec![
                field("x", SeamType::I64),
                field("y", SeamType::I64),
                field("z", SeamType::I64),
            ]),
            record(&[
                ("x", Value::Int(1)),
                ("y", Value::Int(2)),
                ("z", Value::Int(3)),
            ]),
        ),
        (
            SeamType::FixedArray {
                elem: Box::new(SeamType::I32),
                len: 5,
            },
            Value::list((0..5).map(Value::Int)),
        ),
        (
            SeamType::Struct(vec![
                field(
                    "p",
                    SeamType::Struct(vec![field("x", SeamType::F64), field("y", SeamType::F64)]),
                ),
                field("n", SeamType::U32),
            ]),
            record(&[
                (
                    "p",
                    record(&[("x", Value::Float(0.5)), ("y", Value::Float(-1.0))]),
                ),
                ("n", Value::Int(9)),
            ]),
        ),
    ]
}

#[test]
fn the_static_cost_of_every_fixed_type_is_the_bytes_the_writer_emits() {
    for (ty, v) in cases() {
        assert_eq!(
            flat_bytes(&ty).expect("a fixed type has a static cost"),
            measured(&ty, &v),
            "{ty:?}"
        );
    }
}

#[test]
fn a_fixed_type_of_sixteen_bytes_or_less_takes_the_register_path() {
    assert_eq!(
        path_of(&SeamType::I64).unwrap(),
        Path::Registers { words: 1 }
    );
    assert_eq!(
        path_of(&SeamType::Bool).unwrap(),
        Path::Registers { words: 1 }
    );
    let pair = SeamType::Struct(vec![field("x", SeamType::I64), field("y", SeamType::I64)]);
    assert_eq!(path_of(&pair).unwrap(), Path::Registers { words: 2 });
    let triple = SeamType::Struct(vec![
        field("x", SeamType::I64),
        field("y", SeamType::I64),
        field("z", SeamType::I64),
    ]);
    let Path::Slice { bytes } = path_of(&triple).unwrap() else {
        panic!("24 bytes do not fit two registers");
    };
    assert_eq!(
        bytes,
        measured(
            &triple,
            &record(&[
                ("x", Value::Int(1)),
                ("y", Value::Int(2)),
                ("z", Value::Int(3))
            ])
        )
    );
}

#[test]
fn a_variable_type_is_sized_at_runtime_and_never_given_a_static_cost() {
    for ty in [
        SeamType::Str,
        SeamType::Value,
        SeamType::List(Box::new(SeamType::I64)),
        SeamType::Struct(vec![field("tag", SeamType::Str), field("n", SeamType::I64)]),
    ] {
        assert_eq!(path_of(&ty).unwrap(), Path::Sized, "{ty:?}");
        assert!(flat_bytes(&ty).is_err(), "{ty:?}");
    }
}

#[test]
fn a_crossing_sums_its_parameters_and_its_result() {
    let triple = SeamType::Struct(vec![
        field("x", SeamType::I64),
        field("y", SeamType::I64),
        field("z", SeamType::I64),
    ]);
    let c = crossing(
        &[SeamType::I64, SeamType::Bool, triple.clone(), SeamType::Str],
        &SeamType::I64,
    )
    .unwrap();
    assert_eq!(
        c,
        Crossing {
            register_words: 3,
            slice_bytes: flat_bytes(&triple).unwrap(),
            sized: 1
        }
    );
}
