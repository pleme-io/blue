use std::sync::OnceLock;

pub type Row = (&'static str, &'static str, bool);

pub const FILE: &str = "zenbu/word-shapes.tsv";

static SOURCE: OnceLock<fn() -> Option<String>> = OnceLock::new();
static ROWS: OnceLock<Vec<Row>> = OnceLock::new();

pub fn provide(source: fn() -> Option<String>) {
    let _ = SOURCE.set(source);
    blue_lang_check::names::provide_twins(twinned);
}

#[must_use]
pub fn twinned(name: &str) -> bool {
    rows()
        .iter()
        .any(|row| row.1.rsplit_once("::").is_some_and(|(_, w)| w == name))
}

#[must_use]
pub fn rows() -> &'static [Row] {
    ROWS.get_or_init(|| {
        from_roots()
            .or_else(|| SOURCE.get().and_then(|source| source()))
            .or_else(from_checkout)
            .map(|text| parse(Box::leak(text.into_boxed_str())))
            .unwrap_or_default()
    })
}

fn from_checkout() -> Option<String> {
    if !cfg!(debug_assertions) {
        return None;
    }
    std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../bidamas")
            .join(FILE),
    )
    .ok()
}

fn from_roots() -> Option<String> {
    ["BLUE_PATH", "BLUE_DIST"]
        .into_iter()
        .filter_map(std::env::var_os)
        .flat_map(|v| std::env::split_paths(&v).collect::<Vec<_>>())
        .filter(|root| !root.as_os_str().is_empty())
        .find_map(|root| std::fs::read_to_string(root.join(FILE)).ok())
}

#[must_use]
pub fn parse(text: &'static str) -> Vec<Row> {
    let mut rows: Vec<Row> = text
        .lines()
        .filter_map(|line| {
            let mut cells = line.split('\t');
            let hash = cells.next()?;
            let word = cells.next()?;
            let foundation = cells.next()? == "true";
            (hash.len() == 16 && word.contains("::")).then_some((hash, word, foundation))
        })
        .collect();
    rows.sort_by_key(|row| row.0);
    rows
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    NoWord,
    OwnWord,
    CopyOf {
        word: &'static str,
        foundation: bool,
    },
}

#[must_use]
pub fn standing(hash: &crate::def_hash::DefHash, key: &str) -> Standing {
    standing_in(rows(), hash, key)
}

#[must_use]
pub fn standing_in(table: &[Row], hash: &crate::def_hash::DefHash, key: &str) -> Standing {
    let hex = hash.hex();
    let Ok(at) = table.binary_search_by(|row| row.0.cmp(&hex[..16])) else {
        return Standing::NoWord;
    };
    let (_, word, foundation) = table[at];
    let same_scope = match (word.rsplit_once("::"), key.rsplit_once('/')) {
        (Some((home, _)), Some((own, _))) => {
            blue_lang_syntax::spell_level(own) == blue_lang_syntax::spell_level(home)
        }
        _ => false,
    };
    if same_scope {
        Standing::OwnWord
    } else {
        Standing::CopyOf { word, foundation }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::def_hash::DefHash;

    const TABLE: &str = "\
ff00000000000000\tretsu::running_sum\ttrue
0001c77f09f3fa1f\tdeeta::flow_items\ttrue
000e55e409714283\tongaku::relative_minor\tfalse
002acb972ebf751e\tkakehashi/tehai::per_core\tfalse
short\tkazu::sum\ttrue
00aaaaaaaaaaaaaa\tnot_a_word\ttrue
";

    fn hash_of(hex: &str) -> DefHash {
        let mut bytes = [0u8; 32];
        for (i, b) in bytes.iter_mut().enumerate().take(8) {
            *b = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).expect("hex");
        }
        DefHash(bytes)
    }

    #[test]
    fn a_table_parses_sorted_and_drops_what_is_not_a_row() {
        let table = parse(TABLE);
        assert_eq!(table.len(), 4);
        assert!(table.windows(2).all(|w| w[0].0 < w[1].0));
        assert_eq!(table[0], ("0001c77f09f3fa1f", "deeta::flow_items", true));
        assert_eq!(table[3], ("ff00000000000000", "retsu::running_sum", true));
        assert!(parse("").is_empty());
    }

    #[test]
    fn a_shape_reads_as_absent_own_or_a_copy() {
        let table = parse(TABLE);
        let (hex, word, foundation) = table[0];
        let (home, _) = word.split_once("::").expect("a word");
        let hash = hash_of(hex);
        assert_eq!(
            standing_in(&table, &hash, &format!("{home}/anything")),
            Standing::OwnWord
        );
        assert_eq!(
            standing_in(&table, &hash, "%root/tally"),
            Standing::CopyOf { word, foundation }
        );
        assert_eq!(
            standing_in(&table, &DefHash([255; 32]), "%root/tally"),
            Standing::NoWord
        );
        assert_eq!(standing_in(&[], &hash, "%root/tally"), Standing::NoWord);
    }

    #[test]
    fn a_level_word_is_its_own_level_s() {
        let table = parse(TABLE);
        let (hex, word, foundation) = *table
            .iter()
            .find(|(_, w, _)| w.split_once("::").is_some_and(|(h, _)| h.contains('/')))
            .expect("a level word in the table");
        let (home, name) = word.rsplit_once("::").expect("a word");
        let hash = hash_of(hex);
        assert_eq!(
            standing_in(&table, &hash, &format!("{home}/{name}")),
            Standing::OwnWord
        );
        assert_eq!(
            standing_in(&table, &hash, &format!("{}/{name}", home.replace('/', "-"))),
            Standing::CopyOf { word, foundation }
        );
    }
}
