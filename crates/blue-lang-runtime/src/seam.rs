use std::sync::Arc;

use blue_seam::schema::{self, Catalogue, Standing};
use blue_seam::ty::SeamType;
use blue_seam::SeamBudget;
use tatara_lisp_eval::ffi::Arity;
use tatara_lisp_eval::{EvalError, Interpreter, MapKey, Value};

fn catalogue_of(
    word: &'static str,
    args: &[Value],
    at: usize,
    span: tatara_lisp::Span,
) -> Result<Catalogue, EvalError> {
    match args.get(at) {
        None => Ok(schema::SHIPPING),
        Some(Value::Str(name)) => schema::catalogue(name).ok_or_else(|| {
            let known: Vec<&str> = schema::CATALOGUES.iter().map(|c| c.name).collect();
            EvalError::native_fn(
                word,
                format!(
                    "no seam catalogue is named `{name}`; the catalogues are {}",
                    known.join(", ")
                ),
                span,
            )
        }),
        Some(_) => Err(EvalError::native_fn(
            word,
            "a seam catalogue is named by a string",
            span,
        )),
    }
}

fn bytes_of(word: &'static str, v: &Value, span: tatara_lisp::Span) -> Result<Vec<u8>, EvalError> {
    let Value::Str(text) = v else {
        return Err(EvalError::native_fn(
            word,
            "a seam buffer is hex text",
            span,
        ));
    };
    blue_seam::hex_decode(text)
        .ok_or_else(|| EvalError::native_fn(word, "the buffer is not hex", span))
}

fn kw(s: &str) -> Value {
    Value::Keyword(Arc::from(s))
}

fn text(s: &str) -> Value {
    Value::Str(Arc::from(s))
}

fn record(fields: Vec<(&str, Value)>) -> Value {
    Value::map(
        fields
            .into_iter()
            .map(|(k, v)| (MapKey::Keyword(Arc::from(k)), v))
            .collect::<Vec<_>>(),
    )
}

fn catalogue_value(c: &Catalogue) -> Value {
    let versions = c
        .schemas
        .iter()
        .map(|s| {
            let tags = s
                .tags
                .iter()
                .map(|t| {
                    record(vec![
                        ("code", Value::Int(i64::from(t.code))),
                        ("name", text(t.name)),
                        ("layout", kw(t.layout.name())),
                        ("standing", kw(t.standing.name())),
                        (
                            "replacement",
                            t.standing.replacement().map_or(Value::Nil, text),
                        ),
                        ("emitted", Value::Bool(t.standing == Standing::Live)),
                    ])
                })
                .collect::<Vec<Value>>();
            record(vec![
                ("version", Value::Int(i64::from(s.version))),
                ("note", text(s.note)),
                ("tags", Value::list(tags)),
            ])
        })
        .collect::<Vec<Value>>();
    record(vec![
        ("name", text(c.name)),
        ("emits", Value::Int(i64::from(c.emits))),
        ("versions", Value::list(versions)),
        (
            "faults",
            Value::list(
                c.faults()
                    .iter()
                    .map(|f| text(&f.to_string()))
                    .collect::<Vec<Value>>(),
            ),
        ),
    ])
}

pub fn install_seam_stdlib<H: 'static>(interp: &mut Interpreter<H>) {
    interp.register_fn(
        "seam_emit",
        Arity::Range(1, 2),
        |args: &[Value], _h: &mut H, span| {
            let catalogue = catalogue_of("seam_emit", args, 1, span)?;
            let mut budget = SeamBudget::new();
            let (bytes, _) = blue_seam::to_flat_in(
                &SeamType::Value,
                &args[0],
                &mut budget,
                catalogue.emitting(),
            )
            .map_err(|e| EvalError::native_fn("seam_emit", e.to_string(), span))?;
            Ok(Value::Str(Arc::from(blue_seam::hex_encode(&bytes))))
        },
    );
    interp.register_fn(
        "seam_take",
        Arity::Range(1, 2),
        |args: &[Value], _h: &mut H, span| {
            let catalogue = catalogue_of("seam_take", args, 1, span)?;
            let bytes = bytes_of("seam_take", &args[0], span)?;
            let mut budget = SeamBudget::new();
            let verified = blue_seam::verify_in(&bytes, &SeamType::Value, &mut budget, &catalogue)
                .map_err(|e| EvalError::native_fn("seam_take", e.to_string(), span))?;
            blue_seam::read::to_value_in(&bytes, &SeamType::Value, &verified, &catalogue)
                .map_err(|e| EvalError::native_fn("seam_take", e.to_string(), span))
        },
    );
    interp.register_fn(
        "seam_tags",
        Arity::Range(1, 2),
        |args: &[Value], _h: &mut H, span| {
            let catalogue = catalogue_of("seam_tags", args, 1, span)?;
            let bytes = bytes_of("seam_tags", &args[0], span)?;
            let mut budget = SeamBudget::new();
            let verified = blue_seam::verify_in(&bytes, &SeamType::Value, &mut budget, &catalogue)
                .map_err(|e| EvalError::native_fn("seam_tags", e.to_string(), span))?;
            let mut codes: Vec<u8> = verified
                .layout
                .nodes
                .iter()
                .map(|n| bytes[n.slot_pos as usize])
                .collect();
            codes.sort_unstable();
            codes.dedup();
            Ok(Value::list(
                codes
                    .into_iter()
                    .map(|c| Value::Int(i64::from(c)))
                    .collect::<Vec<Value>>(),
            ))
        },
    );
    interp.register_fn(
        "seam_schema",
        Arity::Range(0, 1),
        |args: &[Value], _h: &mut H, span| {
            let catalogue = catalogue_of("seam_schema", args, 0, span)?;
            Ok(catalogue_value(&catalogue))
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(src: &str) -> Value {
        crate::run(src)
            .unwrap_or_else(|e| panic!("{src:?}: {e}"))
            .value
    }

    fn holds(src: &str) -> bool {
        matches!(run(src), Value::Bool(true))
    }

    fn fails(src: &str) -> String {
        crate::run(src)
            .map(|r| r.value)
            .expect_err("must raise")
            .to_string()
    }

    #[test]
    fn a_version_one_buffer_reads_the_same_under_a_consumer_that_also_knows_version_two() {
        assert!(holds(
            r#"seam_take(seam_emit([1, "a", {k: 2.5}]), "overlap-fixture") == [1, "a", {k: 2.5}]"#
        ));
    }

    #[test]
    fn a_version_two_buffer_carries_the_replacement_tag_and_a_version_one_consumer_refuses_it() {
        assert!(holds(
            r#"seam_take(seam_emit([1, nil], "overlap-fixture"), "overlap-fixture") == [1, nil]"#
        ));
        assert!(holds(
            r#"seam_tags(seam_emit([1, nil], "overlap-fixture"), "overlap-fixture") == [0, 8, 10]"#
        ));
        assert!(holds("seam_tags(seam_emit([1, nil])) == [0, 2, 8]"));
        assert!(fails(r#"seam_take(seam_emit(7, "overlap-fixture"))"#).contains("bad_version: 2"));
    }

    #[test]
    fn a_tag_added_in_version_two_is_refused_by_tag_in_a_version_one_buffer() {
        let mut budget = SeamBudget::new();
        let (mut bytes, _) = blue_seam::to_flat_in(
            &SeamType::Value,
            &Value::Int(7),
            &mut budget,
            schema::OVERLAP_FIXTURE.emitting(),
        )
        .unwrap();
        bytes[0] = 1;
        let msg = fails(&format!(
            r#"seam_take("{}", "overlap-fixture")"#,
            blue_seam::hex_encode(&bytes)
        ));
        assert!(msg.contains("bad_tag") && msg.contains("10"), "{msg}");
    }

    #[test]
    fn the_schema_is_data_and_an_unknown_catalogue_is_refused_by_name() {
        assert!(holds(r#"get(seam_schema(), :name) == "shipping""#));
        assert!(holds(r#"get(seam_schema("overlap-fixture"), :emits) == 2"#));
        assert!(holds("get(seam_schema(), :faults) == []"));
        assert!(holds(
            r#"length(get(nth(1, get(seam_schema("overlap-fixture"), :versions)), :tags)) == 11"#
        ));
        assert!(fails(r#"seam_schema("v9")"#).contains("no seam catalogue is named `v9`"));
    }
}
