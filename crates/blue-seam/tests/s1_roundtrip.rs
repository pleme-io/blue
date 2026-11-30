use blue_seam::fault::Fault;
use blue_seam::marshal::wire_to_value;
use blue_seam::ty::SeamType;
use blue_seam::{verify, SeamBudget};
use std::sync::Arc;
use tatara_lisp_eval::value::MapKey;
use tatara_lisp_eval::Value;

fn value_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Nil, Value::Nil) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Float(x), Value::Float(y)) => x.to_bits() == y.to_bits(),
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Symbol(x), Value::Symbol(y)) => x == y,
        (Value::Keyword(x), Value::Keyword(y)) => x == y,
        (Value::List(x), Value::List(y)) => {
            let xs: Vec<Value> = x.iter().cloned().collect();
            let ys: Vec<Value> = y.iter().cloned().collect();
            xs.len() == ys.len() && xs.iter().zip(ys.iter()).all(|(a, b)| value_eq(a, b))
        }
        (Value::Map(x), Value::Map(y)) => {
            let mut xs: Vec<(MapKey, Value)> =
                x.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
            let mut ys: Vec<(MapKey, Value)> =
                y.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
            xs.sort_by(|a, b| blue_seam::write::canonical_key_cmp(&a.0, &b.0));
            ys.sort_by(|a, b| blue_seam::write::canonical_key_cmp(&a.0, &b.0));
            xs.len() == ys.len()
                && xs
                    .iter()
                    .zip(ys.iter())
                    .all(|((ka, va), (kb, vb))| ka == kb && value_eq(va, vb))
        }
        _ => false,
    }
}

fn s1(name: &str, value: &Value) -> Result<(), Fault> {
    let ty = SeamType::Value;
    let mut budget = SeamBudget::new();
    let (bytes, layout) = blue_seam::to_flat(&ty, value, &mut budget)?;
    assert!(
        bytes[0] == blue_seam::ty::VERSION,
        "{name}: version byte missing"
    );
    let verified = verify(&bytes, &ty, &mut budget)?;
    assert_eq!(
        verified.layout, layout,
        "{name}: verifier layout differs from writer layout"
    );
    let read_back = blue_seam::marshal::flat_to_sexp(&bytes, &verified)?;
    assert!(
        value_eq(value, &read_back),
        "{name}: round-trip diverged:\n  in:  {value:?}\n  out: {read_back:?}"
    );
    let (bytes2, _) = blue_seam::to_flat(&ty, &read_back, &mut budget)?;
    assert_eq!(bytes, bytes2, "{name}: canonical emission not byte-stable");
    Ok(())
}

fn corpus_rows() -> Vec<(String, Value)> {
    vec![
        ("nil".into(), Value::Nil),
        ("true".into(), Value::Bool(true)),
        ("false".into(), Value::Bool(false)),
        ("int-zero".into(), Value::Int(0)),
        ("int-negative".into(), Value::Int(-1)),
        ("int-large".into(), Value::Int(1_000_000_000_000)),
        ("float-zero".into(), Value::Float(0.0)),
        ("float-half".into(), Value::Float(0.5)),
        ("float-negative".into(), Value::Float(-2.75)),
        ("string-empty".into(), Value::Str(Arc::from(""))),
        ("string-single".into(), Value::Str(Arc::from("a"))),
        (
            "string-ascii".into(),
            Value::Str(Arc::from("hello, world!")),
        ),
        (
            "string-escaped".into(),
            Value::Str(Arc::from("tab\tquote\"backslash\\")),
        ),
        ("string-latin".into(), Value::Str(Arc::from("café"))),
        ("string-cjk".into(), Value::Str(Arc::from("日本語"))),
        ("string-emoji".into(), Value::Str(Arc::from("🐸🚀"))),
        ("string-combining".into(), Value::Str(Arc::from("égal"))),
        ("string-rtl".into(), Value::Str(Arc::from("שלום"))),
        ("string-arabic".into(), Value::Str(Arc::from("العربية"))),
        ("string-mixed".into(), Value::Str(Arc::from("a🐸éش"))),
        ("keyword".into(), Value::Keyword(Arc::from("done"))),
        ("keyword-bang".into(), Value::Keyword(Arc::from("ok!"))),
        ("symbol".into(), Value::Symbol(Arc::from("sym-name"))),
        ("list-empty".into(), Value::list(Vec::<Value>::new())),
        ("list-single".into(), Value::list([Value::Int(1)])),
        (
            "list-of-empty".into(),
            Value::list([Value::list(Vec::<Value>::new())]),
        ),
        (
            "list-mixed".into(),
            Value::list([
                Value::Int(1),
                Value::Str(Arc::from("two")),
                Value::Keyword(Arc::from("three")),
                Value::Nil,
                Value::Bool(true),
            ]),
        ),
        (
            "list-nested".into(),
            Value::list([
                Value::Int(1),
                Value::list([
                    Value::Int(2),
                    Value::list([
                        Value::Int(3),
                        Value::list([Value::Int(4), Value::list([Value::Int(5)])]),
                    ]),
                ]),
            ]),
        ),
        (
            "map-empty".into(),
            Value::map(Vec::<(MapKey, Value)>::new()),
        ),
        (
            "map-single".into(),
            Value::map([(MapKey::Keyword(Arc::from("a")), Value::Int(1))]),
        ),
        (
            "map-string-key".into(),
            Value::map([(MapKey::Str(Arc::from("s")), Value::Int(1))]),
        ),
        (
            "map-mixed-keys".into(),
            Value::map([
                (MapKey::Keyword(Arc::from("a")), Value::Int(1)),
                (MapKey::Str(Arc::from("k")), Value::Int(2)),
            ]),
        ),
        (
            "map-keyword-value".into(),
            Value::map([(
                MapKey::Keyword(Arc::from("mode")),
                Value::Keyword(Arc::from("fast")),
            )]),
        ),
        (
            "map-nested".into(),
            Value::map([(
                MapKey::Keyword(Arc::from("a")),
                Value::map([(
                    MapKey::Keyword(Arc::from("b")),
                    Value::map([(
                        MapKey::Keyword(Arc::from("c")),
                        Value::map([(
                            MapKey::Keyword(Arc::from("d")),
                            Value::map([(MapKey::Keyword(Arc::from("e")), Value::Int(1))]),
                        )]),
                    )]),
                )]),
            )]),
        ),
        (
            "record-point".into(),
            Value::map([
                (
                    MapKey::Keyword(Arc::from("$record")),
                    Value::Str(Arc::from("point(x,y)")),
                ),
                (MapKey::Keyword(Arc::from("x")), Value::Int(1)),
                (MapKey::Keyword(Arc::from("y")), Value::Int(2)),
            ]),
        ),
        (
            "record-unicode".into(),
            Value::map([
                (
                    MapKey::Keyword(Arc::from("$record")),
                    Value::Str(Arc::from("point(x,y)")),
                ),
                (
                    MapKey::Keyword(Arc::from("x")),
                    Value::Str(Arc::from("café")),
                ),
                (MapKey::Keyword(Arc::from("y")), Value::Float(0.5)),
            ]),
        ),
        (
            "composite-nested".into(),
            Value::map([(
                MapKey::Keyword(Arc::from("a")),
                Value::list([
                    Value::Int(1),
                    Value::map([(
                        MapKey::Keyword(Arc::from("b")),
                        Value::list([
                            Value::Int(2),
                            Value::map([(MapKey::Keyword(Arc::from("c")), Value::Int(3))]),
                        ]),
                    )]),
                ]),
            )]),
        ),
    ]
}

#[test]
fn s1_round_trip_over_the_corpus_value_battery() {
    let failures: Vec<String> = corpus_rows()
        .iter()
        .filter_map(|(name, value)| s1(name, value).err().map(|e| format!("{name}: {e}")))
        .collect();
    assert!(failures.is_empty(), "S1 failures:\n{}", failures.join("\n"));
}

#[test]
fn s1_over_wire_json_rows() {
    let rows: Vec<(&str, &str)> = vec![
        ("nil", r#"{"$t":"nil"}"#),
        ("bool", r#"{"$t":"bool","v":true}"#),
        ("int", r#"{"$t":"int","v":-42}"#),
        ("float", r#"{"$t":"float","v":-2.75}"#),
        ("str", r#"{"$t":"str","v":"café 🐸"}"#),
        ("kw", r#"{"$t":"kw","v":"done"}"#),
        ("sym", r#"{"$t":"sym","v":"sym-name"}"#),
        (
            "list",
            r#"{"$t":"list","e":[{"$t":"int","v":1},{"$t":"list","e":[{"$t":"str","v":"two"}]}]}"#,
        ),
        (
            "map",
            r#"{"$t":"map","e":[[{"$t":"kw","v":"a"},{"$t":"int","v":1}],[{"$t":"str","v":"k"},{"$t":"kw","v":"fast"}]]}"#,
        ),
        (
            "record",
            r#"{"$t":"map","e":[[{"$t":"kw","v":"$record"},{"$t":"str","v":"point(x,y)"}],[{"$t":"kw","v":"x"},{"$t":"int","v":1}]]}"#,
        ),
    ];
    for (name, wire) in rows {
        let json: serde_json::Value = serde_json::from_str(wire).expect(name);
        let value = wire_to_value(&json).expect(name);
        s1(name, &value).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

#[test]
fn typed_struct_round_trip_is_fixed_layout() {
    let ty = SeamType::Struct(vec![
        blue_seam::ty::StructField {
            name: "x".into(),
            ty: SeamType::I64,
        },
        blue_seam::ty::StructField {
            name: "y".into(),
            ty: SeamType::F64,
        },
        blue_seam::ty::StructField {
            name: "tag".into(),
            ty: SeamType::Str,
        },
    ]);
    let mut value = std::collections::BTreeMap::new();
    value.insert("x", Value::Int(-7));
    value.insert("y", Value::Float(2.5));
    value.insert("tag", Value::Str(Arc::from("hello")));
    let v = Value::map(
        value
            .into_iter()
            .map(|(k, v)| (MapKey::Keyword(Arc::from(k)), v)),
    );
    let mut budget = SeamBudget::new();
    let (bytes, layout) = blue_seam::to_flat(&ty, &v, &mut budget).expect("emit");
    let verified = verify(&bytes, &ty, &mut budget).expect("verify");
    assert_eq!(verified.layout, layout);
    let x = blue_seam::read::struct_field(&bytes, &ty, verified.root, "x").expect("x");
    assert!(value_eq(&Value::Int(-7), &x), "x field: {x:?}");
    let tag = blue_seam::read::struct_field(&bytes, &ty, verified.root, "tag").expect("tag");
    assert!(
        value_eq(&Value::Str(Arc::from("hello")), &tag),
        "tag field: {tag:?}"
    );
    assert!(!ty.is_tier0(), "a struct with a string field is Tier 1");
}

#[test]
fn reach_analysis_picks_the_narrowest_width() {
    let big = "x".repeat(40_000);
    let ty = SeamType::Struct(vec![
        blue_seam::ty::StructField {
            name: "near".into(),
            ty: SeamType::Str,
        },
        blue_seam::ty::StructField {
            name: "big".into(),
            ty: SeamType::Str,
        },
        blue_seam::ty::StructField {
            name: "far".into(),
            ty: SeamType::Str,
        },
    ]);
    let mut value = std::collections::BTreeMap::new();
    value.insert("near", Value::Str(Arc::from("n")));
    value.insert("big", Value::Str(Arc::from(big)));
    value.insert("far", Value::Str(Arc::from("f")));
    let v = Value::map(
        value
            .into_iter()
            .map(|(k, v)| (MapKey::Keyword(Arc::from(k)), v)),
    );
    let mut budget = SeamBudget::new();
    let (bytes, layout) = blue_seam::to_flat(&ty, &v, &mut budget).expect("emit");
    verify(&bytes, &ty, &mut budget).expect("verify");
    let widths: Vec<u8> = layout.nodes.iter().map(|n| n.width).collect();
    assert_eq!(widths, vec![1, 1, 4], "reach widths");
}

#[test]
fn fuel_exhaustion_is_a_typed_refusal() {
    let ty = SeamType::Value;
    let mut deep = Value::Nil;
    for _ in 0..1000 {
        deep = Value::list([deep]);
    }
    let mut budget = SeamBudget::bounded(64, 1_000);
    let err = blue_seam::to_flat(&ty, &deep, &mut budget).expect_err("fuel");
    assert!(format!("{err}").contains("out of fuel"), "{err}");
}

#[test]
fn depth_exhaustion_is_a_typed_refusal() {
    let ty = SeamType::Value;
    let mut deep = Value::Nil;
    for _ in 0..100 {
        deep = Value::list([deep]);
    }
    let mut budget = SeamBudget::bounded(4, 1_000_000);
    let err = blue_seam::to_flat(&ty, &deep, &mut budget).expect_err("depth");
    assert!(format!("{err}").contains("too deep"), "{err}");
}
