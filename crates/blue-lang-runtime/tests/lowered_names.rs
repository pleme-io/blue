use blue_lang_runtime::pipeline::{check_entry, run, Checking};
use blue_lang_runtime::uses::{Entry, NoLoader};

fn shown(src: &str) -> String {
    match run(src) {
        Ok(done) => done.value.to_string(),
        Err(why) => format!("refused: {why}"),
    }
}

#[test]
fn syntax_keeps_its_meaning_beside_a_local_of_the_same_name() {
    for (src, want) in [
        ("def f(list)\n  [list, 2]\nend\n\nlength(f(5))\n", "2"),
        ("def f(get)\n  {a: 1}[:a] + get\nend\n\nf(2)\n", "3"),
        ("def f(nth)\n  [7, 8][1] + nth\nend\n\nf(2)\n", "10"),
        ("def f(mod)\n  7 % 4 + mod\nend\n\nf(2)\n", "5"),
        (
            "def f(apply, g)\n  g(*[1, 2]) + apply\nend\n\nf(4, (a, b) -> a + b)\n",
            "7",
        ),
        (
            "def f(concat)\n  \"a#{concat}b\"\nend\n\nlength(f(\"xyz\"))\n",
            "5",
        ),
        (
            "def f(join_lines)\n  \"a\\n#{join_lines}\"\nend\n\nlength(f(\"xyz\"))\n",
            "5",
        ),
        (
            "def f(x)\n  list = x\n  get = [list, list]\n  length(get) + {a: 1}[:a]\nend\n\nf(1)\n",
            "3",
        ),
        (
            "def f(list)\n  g = (x) -> [x, list]\n  length(g(1)) + list\nend\n\nf(3)\n",
            "5",
        ),
        (
            "def f(x)\n  raise(:nope, \"no\")\nrescue list\n  length([list, x])\nend\n\nf(1)\n",
            "2",
        ),
        (
            "def f(list)\n  \"#{length([list, 1])}\"\nend\n\nlength(f(3))\n",
            "1",
        ),
        (
            "def f(list)\n  length(blue::list(list, 2))\nend\n\nf(5)\n",
            "2",
        ),
    ] {
        assert_eq!(shown(src), want, "{src}");
    }
}

#[test]
fn a_local_function_is_still_called_where_no_syntax_is_written() {
    for (src, want) in [
        (
            "def f(get, x)\n  get(x, x)\nend\n\nf((a, b) -> a + b, 4)\n",
            "8",
        ),
        ("def f(mod)\n  mod(7)\nend\n\nf((a) -> a + 1)\n", "8"),
        (
            "def f(concat, x)\n  concat(\"a\", x)\nend\n\nf((_a, b) -> b, 4)\n",
            "4",
        ),
    ] {
        assert_eq!(shown(src), want, "{src}");
    }
}

#[test]
fn a_file_that_defines_get_answers_its_own_brackets() {
    let src = "def get(repo, ref)\n  \"#{repo}@#{ref}\"\nend\n\ndef head_of(repo)\n  repo[\"HEAD\"]\nend\n\nlength(head_of(\"work\"))\n";
    assert_eq!(shown(src), "9");
    let checked =
        check_entry(Entry::anonymous(src), &NoLoader, None, Checking::Program).expect("checks");
    let told: Vec<String> = checked
        .outcome
        .diagnostics
        .iter()
        .map(|d| format!("{:?}", d.code))
        .collect();
    assert!(told.is_empty(), "{told:?}");
}

#[test]
fn a_parameter_named_for_syntax_is_not_taken_for_a_function() {
    let src = "def f(list)\n  [list, 2]\nend\n\nf(5)\n";
    let checked =
        check_entry(Entry::anonymous(src), &NoLoader, None, Checking::Program).expect("checks");
    let codes: Vec<String> = checked
        .outcome
        .diagnostics
        .iter()
        .map(|d| format!("{:?}", d.code))
        .collect();
    assert!(codes.is_empty(), "{codes:?}");
}

#[test]
fn a_line_break_in_a_pattern_is_the_text_it_is() {
    let of = |x: &str| {
        shown(&format!(
            "def last(x)\n  case x\n  when [_a, \"\\n\"]\n    1\n  else\n    2\n  end\nend\n\nlast({x})\n"
        ))
    };
    assert_eq!(of("[1, \"z\"]"), "2");
    assert_eq!(of("[1, \"\\n\"]"), "1");
}
