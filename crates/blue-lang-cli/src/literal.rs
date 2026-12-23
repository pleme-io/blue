use blue_lang_syntax::{Atom, Sexp};
use serde_json::{Map, Value as Json};

pub fn read(src: &str) -> Result<Json, String> {
    let forms = blue_lang_syntax::parse_program(src).map_err(|e| e.to_string())?;
    match forms.as_slice() {
        [one] => json(one),
        _ => Err(format!("a blue literal is one form, got {}", forms.len())),
    }
}

pub fn json(form: &Sexp) -> Result<Json, String> {
    match form {
        Sexp::Nil => Ok(Json::Null),
        Sexp::Atom(Atom::Str(s) | Atom::Keyword(s)) => Ok(Json::String(s.clone())),
        Sexp::Atom(Atom::Int(n)) => Ok(Json::from(*n)),
        Sexp::Atom(Atom::Float(f)) => Ok(Json::from(*f)),
        Sexp::Atom(Atom::Bool(b)) => Ok(Json::Bool(*b)),
        Sexp::List(items) => match items.split_first() {
            Some((Sexp::Atom(Atom::Symbol(head)), rest)) if head == "list" => rest
                .iter()
                .map(json)
                .collect::<Result<_, _>>()
                .map(Json::Array),
            Some((Sexp::Atom(Atom::Symbol(head)), [lines])) if head == "join_lines" => {
                match json(lines)? {
                    Json::Array(xs) => xs
                        .iter()
                        .map(|x| {
                            x.as_str()
                                .map(ToOwned::to_owned)
                                .ok_or("join_lines takes strings")
                        })
                        .collect::<Result<Vec<_>, _>>()
                        .map(|xs| Json::String(xs.join("\n")))
                        .map_err(ToOwned::to_owned),
                    _ => Err("join_lines takes a list of strings".into()),
                }
            }
            Some((Sexp::Atom(Atom::Symbol(head)), rest))
                if head == blue_lang_syntax::LOWERED_MAP =>
            {
                let mut map = Map::new();
                for pair in rest.chunks(2) {
                    match pair {
                        [Sexp::Atom(Atom::Keyword(k) | Atom::Str(k)), v] => {
                            map.insert(k.clone(), json(v)?);
                        }
                        other => {
                            return Err(format!("a map key is a name or a string, got {other:?}"))
                        }
                    }
                }
                Ok(Json::Object(map))
            }
            _ => Err(format!("not a literal: {form:?}")),
        },
        other => Err(format!("not a literal: {other:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_literal_shape_reads_as_its_json() {
        let j =
            read(r#"{a: [1, "x", true, nil, :k, 2.5], b: {c: false}, d: %w[p q], e: []}"#).unwrap();
        assert_eq!(
            j,
            serde_json::json!({"a": [1, "x", true, null, "k", 2.5], "b": {"c": false}, "d": ["p", "q"], "e": []})
        );
    }

    #[test]
    fn a_computed_form_is_refused() {
        assert!(read("{a: add(1, 2)}").is_err());
        assert!(read("1\n2").is_err());
        assert!(read("join_lines([1])").is_err());
    }

    #[test]
    fn join_lines_is_its_joined_text() {
        assert_eq!(
            read(r#"join_lines(["a", "", "b"])"#).unwrap(),
            serde_json::json!("a\n\nb")
        );
    }
}
