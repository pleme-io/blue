use blue_lang_ir::heapless::{zone, Violation};
use blue_lang_ir::lower;
use blue_lang_runtime::pipeline::{check_entry, Checking};
use blue_lang_runtime::uses::{Entry, NoLoader};

fn zone_of(src: &str) -> blue_lang_ir::heapless::Zone {
    let checked = check_entry(Entry::anonymous(src), &NoLoader, None, Checking::Program)
        .expect("the program checks");
    assert!(checked.outcome.ok());
    zone(&lower(&checked).expect("the program lowers"))
}

fn refused(src: &str, function: &str) -> Vec<Violation> {
    let z = zone_of(src);
    assert!(!z.admits(function), "{function} was admitted: {z:?}");
    z.refused
        .get(function)
        .cloned()
        .expect("a refused function keeps its violations")
}

#[test]
fn integer_arithmetic_branches_and_recursion_are_admitted() {
    let z = zone_of(
        "def gcd(a, b)\n  if b == 0\n    a\n  else\n    gcd(b, a % b)\n  end\nend\n\ndef lcm(a, b)\n  abs(a * b) - gcd(a, b) * 0 + min(a, b) * 0 + a * b / gcd(a, b) * 0 + 1\nend\n\ndef fact(n)\n  if n <= 1\n    1\n  else\n    n * fact(n - 1)\n  end\nend\n",
    );
    assert!(z.admits("%root/gcd"), "{z:?}");
    assert!(z.admits("%root/fact"), "{z:?}");
    assert!(
        !z.admits("%root/lcm"),
        "`/` answers a float, outside the zone: {z:?}"
    );
}

#[test]
fn a_record_read_only_by_field_is_admitted() {
    let z = zone_of("def f(a, b)\n  p = {x: a, y: b + 1}\n  p.x + p.y\nend\n");
    assert!(z.admits("%root/f"), "{z:?}");
}

#[test]
fn booleans_and_nil_are_scalars() {
    let z = zone_of("def f(a)\n  if a.nil?\n    false\n  else\n    not (a > 3)\n  end\nend\n");
    assert!(z.admits("%root/f"), "{z:?}");
}

#[test]
fn a_string_of_more_than_one_character_allocates_and_one_character_is_a_scalar() {
    let v = refused("def f()\n  \"st\"\nend\n", "%root/f");
    assert!(
        matches!(&v[0], Violation::Allocates { what, .. } if what == "a string"),
        "{v:?}"
    );
    let z = zone_of("def g()\n  \"s\"\nend\n");
    assert!(z.admits("%root/g"), "{z:?}");
}

#[test]
fn chars_is_a_view_of_a_string_the_function_was_given_and_of_nothing_else() {
    let z = zone_of("def h(word, i)\n  nth(i, chars(word)) == \"/\"\nend\n");
    assert!(z.admits("%root/h"), "{z:?}");
    let v = refused("def k(n)\n  length(chars(to_s(n)))\nend\n", "%root/k");
    assert!(
        v.iter().any(|v| matches!(v, Violation::Unmodeled { what, .. } if what.contains("`chars` of a string it was not given"))),
        "{v:?}"
    );
}

#[test]
fn a_list_read_in_its_own_frame_is_admitted() {
    let z = zone_of(
        "def pick(i)\n  t = [1, 1, 2, 6, 24, 120]\n  t[i] + length(t) + first(t) + last(t) + nth(2, t)\nend\n",
    );
    assert!(z.admits("%root/pick"), "{z:?}");
}

#[test]
fn a_returned_list_escapes() {
    let v = refused("def f(a)\n  [a, a]\nend\n", "%root/f");
    assert!(
        v.iter()
            .any(|x| matches!(x, Violation::Escapes { how, .. } if how == "returned")),
        "{v:?}"
    );
}

#[test]
fn a_list_passed_down_to_a_zone_function_is_admitted() {
    let z = zone_of(
        "def sum(l, i, acc)\n  if i >= length(l)\n    acc\n  else\n    sum(l, i + 1, acc + l[i])\n  end\nend\n\ndef total(a)\n  sum([a, a + 1, a + 2], 0, 0)\nend\n",
    );
    assert!(z.admits("%root/sum"), "{z:?}");
    assert!(z.admits("%root/total"), "{z:?}");
}

#[test]
fn a_list_passed_to_a_function_outside_the_zone_is_refused() {
    let v = refused(
        "def g(l)\n  to_s(l)\nend\n\ndef f(a)\n  g([a])\n  1\nend\n",
        "%root/f",
    );
    assert!(
        v.iter()
            .any(|x| matches!(x, Violation::CallsOutside { .. })),
        "{v:?}"
    );
}

#[test]
fn a_list_inside_a_list_escapes() {
    let v = refused("def f(a)\n  length([[a]])\nend\n", "%root/f");
    assert!(
        v.iter()
            .any(|x| matches!(x, Violation::Escapes { how, .. } if how == "a list item")),
        "{v:?}"
    );
}

#[test]
fn a_list_read_of_a_value_it_did_not_make_is_unmodeled() {
    let v = refused(
        "def g(a)\n  a\nend\n\ndef f(a)\n  length(g(a))\nend\n",
        "%root/f",
    );
    assert!(
        v.iter().any(
            |x| matches!(x, Violation::Unmodeled { what, .. } if what == "`length` of a list it did not make")
        ),
        "{v:?}"
    );
}

#[test]
fn a_lambda_allocates_a_closure() {
    let v = refused("def f(a)\n  g = (x) -> x + a\n  g(1)\nend\n", "%root/f");
    assert!(
        v.iter()
            .any(|x| matches!(x, Violation::Allocates { what, .. } if what == "a closure")),
        "{v:?}"
    );
    assert!(
        v.iter().any(|x| matches!(x, Violation::CallsAValue { .. })),
        "{v:?}"
    );
}

#[test]
fn a_returned_record_escapes() {
    let v = refused("def f(a)\n  {x: a}\nend\n", "%root/f");
    assert!(
        v.iter()
            .any(|x| matches!(x, Violation::Escapes { how, .. } if how == "returned")),
        "{v:?}"
    );
}

#[test]
fn a_record_passed_to_a_call_escapes() {
    let v = refused(
        "def g(r)\n  1\nend\n\ndef f(a)\n  g({x: a})\nend\n",
        "%root/f",
    );
    assert!(
        v.iter()
            .any(|x| matches!(x, Violation::Escapes { how, .. } if how == "a call argument")),
        "{v:?}"
    );
}

#[test]
fn a_record_through_a_join_escapes() {
    let v = refused(
        "def f(a)\n  r = if a > 0\n    {x: 1}\n  else\n    {x: 2}\n  end\n  r.x\nend\n",
        "%root/f",
    );
    assert!(
        v.iter()
            .any(|x| matches!(x, Violation::Escapes { how, .. } if how == "a join")),
        "{v:?}"
    );
}

#[test]
fn a_field_of_a_parameter_is_unmodeled() {
    let v = refused("def f(r)\n  r.x\nend\n", "%root/f");
    assert!(
        v.iter().any(
            |x| matches!(x, Violation::Unmodeled { what, .. } if what.contains("did not make"))
        ),
        "{v:?}"
    );
}

#[test]
fn a_host_word_is_a_seam_or_not_scalar() {
    let v = refused("def f(a)\n  write_stdout(\"x\")\nend\n", "%root/f");
    assert!(
        v.iter()
            .any(|x| matches!(x, Violation::Seam { .. } | Violation::NotScalar { .. })),
        "{v:?}"
    );
}

#[test]
fn a_non_scalar_builtin_is_refused() {
    let v = refused("def f(a)\n  to_s(a)\nend\n", "%root/f");
    assert!(
        v.iter()
            .any(|x| matches!(x, Violation::NotScalar { builtin, .. } if builtin == "to_s")),
        "{v:?}"
    );
}

#[test]
fn a_float_is_unmodeled() {
    let v = refused("def f()\n  1.5\nend\n", "%root/f");
    assert!(
        v.iter()
            .any(|x| matches!(x, Violation::Unmodeled { what, .. } if what == "a float")),
        "{v:?}"
    );
}

#[test]
fn a_raise_is_unmodeled() {
    let v = refused("def f(a)\n  raise(:bad, \"no\")\nend\n", "%root/f");
    assert!(!v.is_empty(), "{v:?}");
}

#[test]
fn calling_outside_the_zone_is_refused_transitively() {
    let src =
        "def leaf()\n  \"st\"\nend\n\ndef mid(a)\n  leaf()\nend\n\ndef top(a)\n  mid(a) \nend\n";
    let z = zone_of(src);
    for f in ["%root/leaf", "%root/mid", "%root/top"] {
        assert!(!z.admits(f), "{f} admitted: {z:?}");
    }
    assert!(
        matches!(&z.refused["%root/mid"][0], Violation::CallsOutside { callee, .. } if callee == "%root/leaf")
    );
    assert!(
        matches!(&z.refused["%root/top"][0], Violation::CallsOutside { callee, .. } if callee == "%root/mid")
    );
}

#[test]
fn a_refusal_is_scoped_to_the_function_not_the_file() {
    let z = zone_of("def bad()\n  \"st\"\nend\n\ndef good(a)\n  a + 1\nend\n");
    assert!(z.admits("%root/good"), "{z:?}");
    assert!(!z.admits("%root/bad"), "{z:?}");
}

#[test]
fn a_global_read_as_a_value_is_refused_by_the_zone() {
    let v = refused(
        "LIMIT = length([1, 2, 3, 4, 5])\n\ndef over(n)\n  n > LIMIT\nend\n",
        "%root/over",
    );
    assert!(
        v.iter().any(|v| matches!(v, Violation::Unmodeled { what, .. } if what.contains("the constant `%root/LIMIT`"))),
        "{v:?}"
    );
}

#[test]
fn a_constant_bound_once_to_a_literal_is_read_as_it_in_the_zone() {
    let z = zone_of(
        "LIMIT = 5\nON = true\n\ndef over(n)\n  if ON\n    n > LIMIT\n  else\n    false\n  end\nend\n",
    );
    assert!(z.admits("%root/over"), "{z:?}");
}

#[test]
fn a_constant_that_may_hold_another_value_when_read_stays_a_global() {
    let over = "def over(n)\n  n > LIMIT\nend\n";
    for (why, src) in [
        ("bound twice", format!("LIMIT = 5\n\n{over}\nLIMIT = 6\n")),
        (
            "set by a function",
            format!("LIMIT = 5\n\n{over}\ndef raise_it()\n  set!(LIMIT, 6)\nend\n"),
        ),
        (
            "read before it is bound",
            format!("{over}\nEARLY = over(1)\nLIMIT = 5\n"),
        ),
        ("computed", format!("LIMIT = length([1, 2])\n\n{over}")),
    ] {
        let v = refused(&src, "%root/over");
        assert!(
            v.iter().any(
                |v| matches!(v, Violation::Unmodeled { what, .. } if what.contains("%root/LIMIT"))
            ),
            "{why}: {v:?}"
        );
    }
}
