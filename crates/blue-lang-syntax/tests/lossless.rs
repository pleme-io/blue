use std::path::PathBuf;

use blue_lang_syntax::{lex, lex_lossless, TokenKind};
use proptest::prelude::*;

fn corpus() -> Vec<(String, String)> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("spec");
    let mut out: Vec<(String, String)> = std::fs::read_dir(&root)
        .unwrap_or_else(|e| panic!("spec dir {} unreadable: {e}", root.display()))
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("b"))
        .filter_map(|p| {
            let name = p.file_name()?.to_str()?.to_string();
            Some((name, std::fs::read_to_string(&p).ok()?))
        })
        .collect();
    out.sort();
    assert!(
        !out.is_empty(),
        "spec corpus is empty: the gate would pass vacuously"
    );
    out
}

fn lossless_violation(src: &str) -> Option<String> {
    let tokens = lex_lossless(src);
    let mut at = 0;
    let mut text = String::with_capacity(src.len());
    for t in &tokens {
        if t.span.start != at {
            return Some(format!(
                "gap or overlap at {at}: next token starts at {}",
                t.span.start
            ));
        }
        let Some(piece) = src.get(t.span.start..t.span.end) else {
            return Some(format!(
                "span {}..{} is not a char range of the source",
                t.span.start, t.span.end
            ));
        };
        if t.kind == TokenKind::Whitespace
            && !piece
                .chars()
                .all(|c| matches!(c, ' ' | '\t' | '\r' | '\u{feff}'))
        {
            return Some(format!(
                "whitespace token {}..{} holds {piece:?}",
                t.span.start, t.span.end
            ));
        }
        text.push_str(piece);
        at = t.span.end;
    }
    if text != src {
        return Some("token text does not concatenate to the source".to_string());
    }
    if tokens.last().map(|t| &t.kind) != Some(&TokenKind::Eof) {
        return Some("the last token is not Eof".to_string());
    }
    let first_error = tokens.iter().find_map(|t| match &t.kind {
        TokenKind::Error(e) => Some(e.clone()),
        _ => None,
    });
    let without_whitespace: Vec<_> = tokens
        .iter()
        .filter(|t| t.kind != TokenKind::Whitespace)
        .cloned()
        .collect();
    match (lex(src), first_error) {
        (Ok(projected), None) if projected == without_whitespace => None,
        (Err(e), Some(first)) if e == first => None,
        (got, first) => Some(format!(
            "lex is not the projection: lex gave {got:?}, first error token {first:?}"
        )),
    }
}

#[test]
fn every_prefix_of_every_spec_file_is_lossless() {
    let mut checked = 0usize;
    for (name, src) in corpus() {
        for end in 0..=src.len() {
            let Some(slice) = src.get(..end) else {
                continue;
            };
            if let Some(why) = lossless_violation(slice) {
                panic!("{name}, {end}-byte prefix: {why}");
            }
            checked += 1;
        }
    }
    assert!(checked > 1000, "only {checked} prefixes checked");
}

#[test]
fn a_bad_byte_is_one_error_token_and_the_next_line_lexes() {
    let src = "a ; b\nc\n";
    let kinds: Vec<_> = lex_lossless(src)
        .into_iter()
        .map(|t| (t.kind, t.span.start, t.span.end))
        .collect();
    let error_at = kinds
        .iter()
        .position(|(k, _, _)| matches!(k, TokenKind::Error(_)))
        .expect("an error token");
    assert_eq!((kinds[error_at].1, kinds[error_at].2), (2, 5));
    assert_eq!(kinds[error_at + 1].0, TokenKind::Newline);
    assert_eq!(kinds[error_at + 2].0, TokenKind::Ident("c".to_string()));
    assert!(lex(src).unwrap_err().message.contains("unexpected `;`"));
}

#[test]
fn an_unterminated_string_ends_at_its_line() {
    let src = "x = \"open\ny = 1\n";
    let tokens = lex_lossless(src);
    let error = tokens
        .iter()
        .find(|t| matches!(t.kind, TokenKind::Error(_)))
        .expect("an error token");
    assert_eq!(&src[error.span.start..error.span.end], "\"open");
    assert!(tokens
        .iter()
        .any(|t| t.kind == TokenKind::Ident("y".to_string())));
    assert_eq!(lossless_violation(src), None);
}

#[test]
fn the_empty_source_is_one_eof() {
    let tokens = lex_lossless("");
    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0].kind, TokenKind::Eof);
}

#[test]
fn a_refused_word_list_is_one_error_token_from_its_sigil() {
    for src in [
        "%i[\0",
        "%i[a-b]",
        "%i[:a b]",
        "%i[a, b]",
        "x = %w[a, b]\ny",
        "%w[\"a\" b]",
        "%w[a # b]",
        "%w[a\u{a0}b]",
    ] {
        assert_eq!(lossless_violation(src), None, "{src:?}");
        let tokens = lex_lossless(src);
        let error = tokens
            .iter()
            .find(|t| matches!(t.kind, TokenKind::Error(_)))
            .expect("an error token");
        assert_eq!(&src[error.span.start..error.span.start + 1], "%", "{src:?}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 20_000, ..ProptestConfig::default() })]

    #[test]
    fn arbitrary_text_is_lossless(src in ".*") {
        let why = lossless_violation(&src);
        prop_assert!(why.is_none(), "{:?} on {src:?}", why);
    }

    #[test]
    fn arbitrary_word_lists_are_lossless(src in "[a-z ]{0,3}%[wi]\\[.{0,6}\\]?.{0,3}") {
        let why = lossless_violation(&src);
        prop_assert!(why.is_none(), "{:?} on {src:?}", why);
    }
}
