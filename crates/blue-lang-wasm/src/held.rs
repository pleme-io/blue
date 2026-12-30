use std::cell::RefCell;

use blue_lang_runtime::held::Held;
use serde_json::{json, Value as Json};

use crate::page::value_text;

thread_local! {
    static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
}

#[must_use]
pub fn open(bundle_text: &str) -> Json {
    HELD.with(|slot| *slot.borrow_mut() = None);
    match Held::open(bundle_text) {
        Ok(held) => {
            HELD.with(|slot| *slot.borrow_mut() = Some(held));
            json!({ "state": "open" })
        }
        Err(why) => json!({ "state": "refused", "error": why }),
    }
}

#[must_use]
pub fn ask(text: &str) -> Json {
    HELD.with(|slot| match slot.borrow().as_ref() {
        None => json!({ "state": "refused", "error": "no program is open" }),
        Some(held) => match held.ask(text) {
            Ok(value) => json!({ "state": "ran", "value": value_text(&value) }),
            Err(why) => json!({ "state": "failed", "error": why }),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use blue_lang_runtime::bundle::SourceBundle;

    fn bundle(entry: &str) -> String {
        SourceBundle {
            path: "edge.b".to_string(),
            entry: entry.to_string(),
            ..SourceBundle::default()
        }
        .to_json()
    }

    #[test]
    fn an_open_program_answers_each_text_with_its_own_answer() {
        assert_eq!(
            open(&bundle("def answer(text)\n  \"<#{text}>\"\nend\n"))["state"],
            "open"
        );
        assert_eq!(ask("one")["value"], "<one>");
        assert_eq!(ask("two")["value"], "<two>");
    }

    #[test]
    fn a_text_is_a_value_and_never_source() {
        open(&bundle("def answer(text)\n  text\nend\n"));
        let odd = "\"\n#{1 + 1}\nend\n(raise :x)\\";
        assert_eq!(ask(odd)["value"], odd);
    }

    #[test]
    fn a_failed_ask_leaves_the_program_open() {
        open(&bundle(
            "def answer(text)\n  if text == \"bad\"\n    raise(:nope, \"no\")\n  end\n  \"fine\"\nend\n",
        ));
        assert_eq!(ask("bad")["state"], "failed");
        assert_eq!(ask("good")["value"], "fine");
    }

    fn asked_twice(entry: &str) {
        let opened = open(&bundle(entry));
        assert_eq!(opened["state"], "open", "{opened}");
        let first = ask("first");
        assert_eq!(first["state"], "ran", "{first}");
        assert_eq!(first["value"], "nobody", "{first}");
        assert_eq!(ask("second"), first);
    }

    #[test]
    fn one_ask_leaves_nothing_for_the_next() {
        asked_twice(
            "seen = \"nobody\"\n\ndef answer(text)\n  before = seen\n  set!(seen, text)\n  before\nend\n",
        );
    }

    #[test]
    fn one_ask_leaves_nothing_in_a_cell_for_the_next() {
        asked_twice(
            "seen = cell(\"nobody\")\n\ndef answer(text)\n  before = cell_get(seen)\n  cell_put(seen, text)\n  before\nend\n",
        );
    }

    #[test]
    fn a_program_with_no_door_or_a_host_name_is_refused_and_nothing_is_open() {
        open(&bundle("def answer(text)\n  text\nend\n"));
        let no_door = open(&bundle("def main()\n  1\nend\n"));
        assert_eq!(no_door["state"], "refused", "{no_door}");
        assert_eq!(ask("x")["state"], "refused");
        let reaching = open(&bundle("def answer(text)\n  getenv(text)\nend\n"));
        assert_eq!(reaching["state"], "refused", "{reaching}");
    }
}
