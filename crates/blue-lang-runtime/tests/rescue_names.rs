use blue_lang_runtime::pipeline::run;

fn shown(src: &str) -> String {
    match run(src) {
        Ok(done) => done.value.to_string(),
        Err(why) => why.to_string(),
    }
}

#[test]
fn a_name_assigned_in_a_rescue_of_every_error_is_bound_there() {
    for src in [
        "def f(x)\n  raise(:nope, \"no\")\nrescue _\n  y = x + 1\n  y + 1\nend\n\nf(40)\n",
        "def f(x)\n  raise(:nope, \"no\")\nrescue e\n  y = x + 1\n  z = [e, y]\n  length(z) + y - 1\nend\n\nf(40)\n",
        "def f(x)\n  raise(:nope, \"no\")\nrescue :nope as _e\n  y = x + 1\n  y + 1\nend\n\nf(40)\n",
    ] {
        assert_eq!(shown(src), "42", "{src}");
    }
}

#[test]
fn a_name_assigned_in_a_rescue_is_not_bound_after_it() {
    let src = "def f(x)\n  a = begin\n    raise(:nope, \"no\")\n  rescue _\n    y = x + 1\n    y\n  end\n  a + y\nend\n\nf(40)\n";
    assert!(shown(src).contains("unbound name `y`"), "{}", shown(src));
}
