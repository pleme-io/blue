use std::cmp::Ordering;

use tatara_lisp_eval::persist::Map;
use tatara_lisp_eval::{MapKey, Value};

#[must_use]
pub fn key_order(a: &MapKey, b: &MapKey) -> Ordering {
    a.cmp(b)
}

#[must_use]
pub fn sorted_entries(m: &Map) -> Vec<(&MapKey, &Value)> {
    m.sorted_iter().collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn keys() -> Vec<MapKey> {
        vec![
            MapKey::Keyword(Arc::from("b")),
            MapKey::Float(f64::NAN.to_bits()),
            MapKey::Symbol(Arc::from("a")),
            MapKey::Float((-0.0f64).to_bits()),
            MapKey::Int(10),
            MapKey::Str(Arc::from("a1")),
            MapKey::Float(0.0f64.to_bits()),
            MapKey::Keyword(Arc::from("a!")),
            MapKey::Int(9_007_199_254_740_993),
            MapKey::Bool(true),
            MapKey::Float(9_007_199_254_740_992.0f64.to_bits()),
            MapKey::Int(9),
            MapKey::Nil,
            MapKey::Int(0),
            MapKey::Str(Arc::from("a")),
            MapKey::Bool(false),
            MapKey::Float(f64::NEG_INFINITY.to_bits()),
            MapKey::Keyword(Arc::from("a")),
            MapKey::Int(i64::MIN),
        ]
    }

    #[test]
    fn the_key_order_is_total_and_agrees_with_equality() {
        let ks = keys();
        for a in &ks {
            for b in &ks {
                assert_eq!(key_order(a, b) == Ordering::Equal, a == b, "{a:?} {b:?}");
                assert_eq!(key_order(a, b), key_order(b, a).reverse(), "{a:?} {b:?}");
                for c in &ks {
                    if key_order(a, b).is_lt() && key_order(b, c).is_lt() {
                        assert!(key_order(a, c).is_lt(), "{a:?} {b:?} {c:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn nil_bools_numbers_strings_symbols_keywords() {
        let mut ks = keys();
        ks.sort_by(key_order);
        let shown: Vec<String> = ks.iter().map(|k| format!("{k:?}")).collect();
        assert_eq!(
            shown,
            [
                "Nil".to_string(),
                "Bool(false)".to_string(),
                "Bool(true)".to_string(),
                format!("Float({})", f64::NEG_INFINITY.to_bits()),
                "Int(-9223372036854775808)".to_string(),
                "Int(0)".to_string(),
                format!("Float({})", 0.0f64.to_bits()),
                format!("Float({})", (-0.0f64).to_bits()),
                "Int(9)".to_string(),
                "Int(10)".to_string(),
                "Int(9007199254740993)".to_string(),
                format!("Float({})", 9_007_199_254_740_992.0f64.to_bits()),
                format!("Float({})", f64::NAN.to_bits()),
                "Str(\"a\")".to_string(),
                "Str(\"a1\")".to_string(),
                "Symbol(\"a\")".to_string(),
                "Keyword(\"a\")".to_string(),
                "Keyword(\"a!\")".to_string(),
                "Keyword(\"b\")".to_string(),
            ]
        );
    }
}
