#[must_use]
pub fn listed<S: AsRef<str>>(words: &[S], conjunction: &str) -> String {
    match words.split_last() {
        None => String::new(),
        Some((last, [])) => last.as_ref().to_string(),
        Some((last, rest)) => format!(
            "{} {conjunction} {}",
            rest.iter()
                .map(AsRef::as_ref)
                .collect::<Vec<_>>()
                .join(", "),
            last.as_ref()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::listed;

    #[test]
    fn a_list_reads_as_a_sentence_says_it() {
        assert_eq!(listed::<&str>(&[], "or"), "");
        assert_eq!(listed(&["clock"], "or"), "clock");
        assert_eq!(listed(&["clock", "entropy"], "or"), "clock or entropy");
        assert_eq!(
            listed(
                &["clock".to_string(), "entropy".into(), "network".into()],
                "and"
            ),
            "clock, entropy and network"
        );
    }
}
