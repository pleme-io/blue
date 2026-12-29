use blue_lang_codegen::plan::{Exit, Op, Plan, Target};
use blue_lang_ir::lower;
use blue_lang_runtime::pipeline::{check_entry, Checking};
use blue_lang_runtime::uses::{Entry, NoLoader};

fn modules_of(src: &str) -> Vec<blue_lang_ir::Module> {
    let checked = check_entry(Entry::anonymous(src), &NoLoader, None, Checking::Program)
        .expect("the program checks");
    assert!(checked.outcome.ok());
    lower(&checked).expect("the program lowers")
}

const SHAPES: &str = "union shape = circle(r: Int) | rect(w: Int, h: Int) | tri(b: Int, h: Int)\n\ndef area(s)\n  case s\n  when circle(r)\n    3 * r * r\n  when rect(w, h)\n    w * h\n  else\n    0\n  end\nend\n";

fn word<'p>(plan: &'p Plan, op: &Op) -> Option<&'p str> {
    match op {
        Op::Apply { site, .. } => match plan.sites[*site].target {
            Target::Word(w) => Some(plan.words[w].as_str()),
            Target::First => None,
        },
        _ => None,
    }
}

#[test]
fn a_case_plans_one_test_per_arm_in_order_and_ends_at_its_else() {
    let modules = modules_of(SHAPES);
    let plan = Plan::of(&modules, "%root/area").expect("area plans");
    let mut tests = Vec::new();
    let mut at = None;
    for (bi, b) in plan.blocks.iter().enumerate() {
        let tested: Vec<&str> = b
            .ops
            .iter()
            .filter_map(|o| word(&plan, o))
            .filter(|w| w.ends_with('?'))
            .collect();
        if tested.len() == 1 {
            if let Exit::If {
                then, otherwise, ..
            } = &b.exit
            {
                tests.push((bi, tested[0].to_string(), then.block, otherwise.block));
                at.get_or_insert(bi);
            }
        }
    }
    let names: Vec<&str> = tests.iter().map(|t| t.1.as_str()).collect();
    assert_eq!(names, ["%root/circle?", "%root/rect?"], "{plan:#?}");
    assert_eq!(
        tests[0].3, tests[1].0,
        "a failed first test falls to the second"
    );
    assert_ne!(tests[0].2, tests[1].2, "each arm has its own block");
    let last_else = tests[1].3;
    assert!(
        !tests.iter().any(|t| t.0 == last_else),
        "the last failed test lands on the else, not another test"
    );
    for b in &plan.blocks {
        let edges: Vec<usize> = match &b.exit {
            Exit::Ret(_) => Vec::new(),
            Exit::Goto(e) => vec![e.block],
            Exit::If {
                then, otherwise, ..
            } => vec![then.block, otherwise.block],
        };
        assert!(edges.iter().all(|e| *e < plan.blocks.len()), "{plan:#?}");
    }
}

#[test]
fn every_slot_an_op_reads_is_one_some_op_or_parameter_writes() {
    let modules = modules_of(SHAPES);
    let plan = Plan::of(&modules, "%root/area").expect("area plans");
    let mut written: std::collections::BTreeSet<usize> = plan.params.iter().copied().collect();
    for b in &plan.blocks {
        for op in &b.ops {
            match op {
                Op::Const { to, .. }
                | Op::Apply { to, .. }
                | Op::Truthy { to, .. }
                | Op::Word { to, .. } => {
                    written.insert(*to);
                }
            }
        }
        for e in match &b.exit {
            Exit::Goto(e) => vec![e],
            Exit::If {
                then, otherwise, ..
            } => vec![then, otherwise],
            Exit::Ret(_) => vec![],
        } {
            written.extend(e.moves.iter().map(|m| m.0));
        }
    }
    for b in &plan.blocks {
        for op in &b.ops {
            let read: Vec<usize> = match op {
                Op::Const { .. } | Op::Word { .. } => Vec::new(),
                Op::Apply { args, .. } => args.clone(),
                Op::Truthy { of, .. } => vec![*of],
            };
            for r in read {
                assert!(
                    written.contains(&r),
                    "slot {r} is read and never written: {plan:#?}"
                );
            }
        }
    }
    assert!(plan.slots >= written.len());
}

#[test]
fn a_rest_parameter_and_a_closure_are_declined_with_their_reason() {
    let modules =
        modules_of("def pack(a, *rest)\n  [a, rest]\nend\n\ndef adder(n)\n  (x) -> x + n\nend\n");
    let rest = Plan::of(&modules, "%root/pack").expect_err("a rest parameter declines");
    assert!(rest.0.contains("collects a rest parameter"), "{}", rest.0);
    let closure = Plan::of(&modules, "%root/adder").expect_err("a closure declines");
    assert!(closure.0.contains("makes a closure"), "{}", closure.0);
}

#[test]
fn a_builtin_passed_as_a_value_and_a_module_constant_plan_as_word_reads() {
    let modules = modules_of(
        "LIMIT = length([1, 2, 3, 4, 5])\n\ndef strs(xs)\n  map(to_s, take(LIMIT, xs))\nend\n",
    );
    let plan = Plan::of(&modules, "%root/strs").expect("strs plans");
    let read: Vec<&str> = plan
        .blocks
        .iter()
        .flat_map(|b| &b.ops)
        .filter_map(|o| match o {
            Op::Word { word, .. } => Some(plan.words[*word].as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(read, ["to_s", "%root/LIMIT"], "{plan:#?}");
}

#[test]
fn a_rescue_plans_its_protected_blocks_to_land_in_the_handler_parameter() {
    let modules = modules_of("def safe(n)\n  begin\n    10 / n\n  rescue e\n    0\n  end\nend\n");
    let plan = Plan::of(&modules, "%root/safe").expect("safe plans");
    let landings: Vec<(usize, usize)> = plan.blocks.iter().filter_map(|b| b.catch).collect();
    assert!(!landings.is_empty(), "{plan:#?}");
    let (handler, slot) = landings[0];
    assert!(landings.iter().all(|l| *l == (handler, slot)), "{plan:#?}");
    assert_eq!(plan.blocks[handler].catch, None, "{plan:#?}");
    assert_eq!(plan.blocks[0].catch, None, "{plan:#?}");
    let applies_in_protected = plan
        .blocks
        .iter()
        .filter(|b| b.catch.is_some())
        .flat_map(|b| &b.ops)
        .any(|o| matches!(o, Op::Apply { .. }));
    assert!(applies_in_protected, "the division is protected: {plan:#?}");
    let reads_slot = plan.blocks[handler].ops.iter().any(|o| match o {
        Op::Apply { args, .. } => args.contains(&slot),
        _ => false,
    });
    assert!(
        reads_slot,
        "the handler converts the caught value: {plan:#?}"
    );
}

#[test]
fn a_function_that_reaches_a_withheld_capability_is_never_planned() {
    use blue_lang_waku::Capability;
    use std::collections::BTreeSet;
    let modules = modules_of(
        "def home()\n  getenv(\"HOME\")\nend\n\ndef stamp()\n  t = now()\n  [t, getenv(\"TZ\")]\nend\n\ndef reader()\n  map(getenv, [\"A\"])\nend\n\ndef pure(n)\n  n + 1\nend\n",
    );
    let none = BTreeSet::new();
    let environment = BTreeSet::from([Capability::Environment]);
    for f in ["%root/home", "%root/stamp", "%root/reader", "%root/pure"] {
        Plan::held(&modules, f, &none).unwrap_or_else(|r| panic!("{f}: {}", r.0));
    }
    for (f, word) in [
        ("%root/home", "getenv"),
        ("%root/stamp", "getenv"),
        ("%root/reader", "getenv"),
    ] {
        let refusal = Plan::held(&modules, f, &environment)
            .expect_err("a withheld capability is refused")
            .0;
        assert!(
            refusal.contains(&format!(
                "reaches `{word}`, under environment, which this run withholds"
            )),
            "{f}: {refusal}"
        );
    }
    Plan::held(&modules, "%root/pure", &environment).expect("a pure function plans");
    Plan::held(
        &modules,
        "%root/stamp",
        &BTreeSet::from([Capability::Network]),
    )
    .expect("a capability the function never reaches withholds nothing from it");
}
