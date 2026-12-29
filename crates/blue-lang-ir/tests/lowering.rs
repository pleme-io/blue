//! The lowering's contract, over representative programs: typed defs,
//! records, unions, closures, host calls, seams — and the refusals.
//!
//! Every test drives the REAL pipeline: `check_entry` on the source, then
//! `lower` on its `Checked` output. Nothing feeds the lowering a hand-built
//! tree, so a change in the pipeline's shapes fails here rather than
//! downstream.

use blue_lang_ir::lower;
use blue_lang_ir::module::{Callee, GlobalKind, Inst, SeamKind, Terminator};
use blue_lang_ir::{Block, Module, Posture};
use blue_lang_runtime::pipeline::{check_entry, Checked, Checking};
use blue_lang_runtime::uses::{Entry, Loader};
use blue_lang_waku::Capability;

/// A loader over fixed package sources, so cross-module postures need no
/// filesystem — the same seam the runtime's own tests drive resolution
/// through.
struct Fixed(Vec<(&'static str, &'static str)>);

impl Loader for Fixed {
    fn load(&self, name: &str) -> Result<Vec<(String, String)>, String> {
        self.0
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(n, src)| vec![(format!("{n}.b"), (*src).to_string())])
            .ok_or_else(|| format!("no package named `{name}`"))
    }
}

fn checked_of(src: &str) -> Checked {
    let checked = check_entry(
        Entry::anonymous(src),
        &blue_lang_runtime::uses::NoLoader,
        None,
        Checking::Program,
    )
    .expect("the program checks");
    assert!(
        checked.outcome.ok(),
        "unexpected errors: {:?}",
        checked.outcome.errors().collect::<Vec<_>>()
    );
    checked
}

fn modules_of(src: &str) -> Vec<Module> {
    lower(&checked_of(src)).expect("the program lowers")
}

fn one(src: &str) -> Module {
    let mut modules = modules_of(src);
    assert_eq!(modules.len(), 1, "one module, got {:?}", modules.len());
    modules.pop().expect("just checked the length")
}

fn refusal_in(checked: &Checked, name: &str) -> String {
    let modules = lower(checked).expect("a refusal is a function's, never the program's");
    let fun = modules
        .iter()
        .flat_map(|m| m.functions.iter())
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("no function {name}"));
    match &fun.blocks[..] {
        [only] => match &only.term {
            Terminator::Refused { what } => what.clone(),
            other => panic!("{name} lowered: {other:?}"),
        },
        _ => panic!("{name} lowered: {fun:?}"),
    }
}

fn fn_named<'m>(module: &'m Module, name: &str) -> &'m blue_lang_ir::Function {
    module
        .functions
        .iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("no function {name} in {:?}", fn_names(module)))
}

fn fn_names(module: &Module) -> Vec<String> {
    module.functions.iter().map(|f| f.name.clone()).collect()
}

fn insts_of(fun: &blue_lang_ir::Function) -> Vec<&Inst> {
    fun.blocks.iter().flat_map(|b| b.insts.iter()).collect()
}

fn seams_of(fun: &blue_lang_ir::Function) -> Vec<&SeamKind> {
    insts_of(fun)
        .iter()
        .filter_map(|i| match i {
            Inst::SeamCall { seam, .. } => Some(seam),
            _ => None,
        })
        .collect()
}

#[test]
fn a_typed_signature_survives_lowering_exactly() {
    let module = one("def add(a: Int, b: Float) -> Float\n  a + b\nend\n");
    let add = fn_named(&module, "%root/add");
    let names: Vec<&str> = add.params.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, vec!["a", "b"]);
    assert_eq!(add.params[0].ty, blue_lang_check::Ty::Int);
    assert_eq!(add.params[1].ty, blue_lang_check::Ty::Float);
    assert_eq!(add.ret, blue_lang_check::Ty::Float);
    // The body's call keeps the declared return type on its value.
    assert!(
        insts_of(add).iter().any(
            |i| matches!(i, Inst::Call { ty, callee: Callee::Builtin(b), .. }
                if *b == "+" && *ty == blue_lang_check::Ty::Float)
        ),
        "the addition carries the declared Float: {:?}",
        insts_of(add)
    );
}

#[test]
fn an_untyped_def_lowers_with_dyn_types() {
    let module = one("def id(x)\n  x\nend\n");
    let id = fn_named(&module, "%root/id");
    assert_eq!(id.params[0].ty, blue_lang_check::Ty::Dyn);
    assert_eq!(id.ret, blue_lang_check::Ty::Dyn);
}

#[test]
fn a_record_keeps_its_field_definitions_and_types() {
    let module = one("record point(x: Int, y: Float)\n\ndef make(a)\n  point(a, 2.0).y\nend\n");
    let record = &module.records[0];
    assert_eq!(record.name, "point");
    let fields: Vec<(&str, String)> = record
        .fields
        .iter()
        .map(|f| (f.name.as_str(), f.ty.name()))
        .collect();
    assert_eq!(
        fields,
        vec![("x", "Int".to_string()), ("y", "Float".to_string())]
    );
    let make = fn_named(&module, "%root/make");
    assert!(
        insts_of(make).iter().any(
            |i| matches!(i, Inst::MakeRecord { record, ty, .. } if record == "point"
                && ty.name() == "point")
        ),
        "construction is a MakeRecord: {:?}",
        insts_of(make)
    );
    assert!(
        insts_of(make).iter().any(
            |i| matches!(i, Inst::FieldGet { field, ty, .. } if field == "y"
                && ty.name() == "Float")
        ),
        "the field read keeps the field's declared type: {:?}",
        insts_of(make)
    );
}

#[test]
fn a_union_case_lowers_to_one_tag_switch() {
    let module = one([
        "union shape = circle(r: Int) | rect(w: Int, h: Int)",
        "def area(s)",
        "  case s",
        "  when circle(r)",
        "    3 * r * r",
        "  when rect(w, h)",
        "    w * h",
        "  end",
        "end",
    ]
    .join("\n")
    .as_str());
    let union = &module.unions[0];
    assert_eq!(union.name, "shape");
    let arms: Vec<(String, usize)> = union
        .arms
        .iter()
        .map(|a| (a.record.clone(), a.fields.len()))
        .collect();
    assert_eq!(arms, vec![("circle".into(), 1), ("rect".into(), 2)]);

    let area = fn_named(&module, "%root/area");
    let switches: Vec<&Terminator> = area
        .blocks
        .iter()
        .map(|b| &b.term)
        .filter(|t| matches!(t, Terminator::SwitchTag { .. }))
        .collect();
    assert_eq!(switches.len(), 1, "one switch, not a predicate chain");
    let Terminator::SwitchTag {
        arms, otherwise, ..
    } = switches[0]
    else {
        unreachable!("just matched");
    };
    let tags: Vec<&str> = arms.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(tags, vec!["circle", "rect"]);
    // The tree carries the case's implicit fallthrough as an explicit
    // `(else ())`, so the switch has an else arm that yields nil — the
    // tree's truth, not the surface's omission.
    assert!(otherwise.is_some(), "the implicit else is in the tree");
    // The destructuring arms read the payload through field gets.
    assert!(
        insts_of(area)
            .iter()
            .any(|i| matches!(i, Inst::FieldGet { field, .. } if field == "r")),
        "circle's payload binds r: {:?}",
        insts_of(area)
    );
}

#[test]
fn a_predicate_test_lowers_to_tag_is() {
    let module = one([
        "record point(x, y)",
        "def first_x(p)",
        "  if point?(p)",
        "    p.x",
        "  else",
        "    0",
        "  end",
        "end",
    ]
    .join("\n")
    .as_str());
    let fun = fn_named(&module, "%root/first_x");
    assert!(
        insts_of(fun)
            .iter()
            .any(|i| matches!(i, Inst::TagIs { predicate, .. } if predicate == "point?")),
        "point? is a TagIs: {:?}",
        insts_of(fun)
    );
    assert!(fun.blocks.len() >= 3, "if makes three blocks");
}

#[test]
fn a_closure_captures_its_environment() {
    let module = one([
        "def go(n)",
        "  f = fn(x) x + n end",
        "  map(f, [1, 2])",
        "end",
    ]
    .join("\n")
    .as_str());
    let go = fn_named(&module, "%root/go");
    assert!(
        insts_of(go)
            .iter()
            .any(|i| matches!(i, Inst::MakeClosure { fun, captures, .. }
                if captures.len() == 1 && captures[0].0 == "n" && fun.contains("lambda"))),
        "the lambda closes over n: {:?}",
        insts_of(go)
    );
    let lambda = module
        .functions
        .iter()
        .find(|f| f.name.contains("lambda"))
        .expect("the lambda is a function of the module");
    assert_eq!(lambda.captures, vec!["n".to_string()]);
    let param_names: Vec<&str> = lambda.params.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(
        param_names,
        vec!["n", "x"],
        "captures come first, in MakeClosure order"
    );
}

#[test]
fn a_host_call_is_a_seam_carrying_its_capability() {
    let module = one("def read(p)\n  write_stdout(read_file(p))\nend\n");
    let read = fn_named(&module, "%root/read");
    let seams = seams_of(read);
    assert_eq!(seams.len(), 1, "one seam: {seams:?}");
    assert_eq!(
        seams[0],
        &SeamKind::Host {
            capability: Capability::FileSystem
        }
    );
    assert_eq!(
        module.capabilities,
        vec![Capability::FileSystem].into_iter().collect(),
        "the module's capability set is witnessed by the seam itself"
    );
}

#[test]
fn a_bare_host_word_is_a_nullary_seam() {
    let module = one("def stamp()\n  now_ms\nend\n");
    let stamp = fn_named(&module, "%root/stamp");
    assert!(
        seams_of(stamp).iter().any(|s| **s
            == SeamKind::Host {
                capability: Capability::Clock
            }),
        "now_ms crosses to the host: {:?}",
        insts_of(stamp)
    );
}

#[test]
fn a_pure_program_has_no_seams_and_no_capabilities() {
    let module = one("def add(a, b)\n  a + b\nend\n\nadd(1, 2)\n");
    assert!(module.capabilities.is_empty());
    for fun in &module.functions {
        assert!(seams_of(fun).is_empty(), "{} has seams", fun.name);
    }
}

#[test]
fn a_check_seam_becomes_a_typed_seam_call() {
    let src = [
        "def source(u)",
        "  u",
        "end",
        "def sink(a: Int) -> Int",
        "  a + 1",
        "end",
        "def typed_caller(u: Int) -> Int",
        "  sink(source(u))",
        "end",
    ]
    .join("\n");
    // Independent evidence first: the CHECK stage recorded the seam. The IR
    // test derives from that, not from itself.
    let checked = checked_of(&src);
    assert_eq!(checked.outcome.seams.len(), 1);
    assert_eq!(checked.outcome.seams[0].expected, blue_lang_check::Ty::Int);

    let module = one(&src);
    let caller = fn_named(&module, "%root/typed_caller");
    let seams = seams_of(caller);
    assert_eq!(seams.len(), 1, "{seams:?}");
    assert_eq!(
        seams[0],
        &SeamKind::Checked {
            expected: blue_lang_check::Ty::Int,
            at: checked.outcome.seams[0].at.clone(),
        }
    );
}

#[test]
fn a_cross_module_call_is_a_posture_seam() {
    let entry = "use(\"geom\", [:twice])\n\ndef go(n)\n  twice(n)\nend\n";
    let geom = "def twice(a: Int) -> Int\n  a + a\nend\n";
    let checked = check_entry(
        Entry {
            path: None,
            text: entry,
        },
        &Fixed(vec![("geom", geom)]),
        None,
        Checking::Program,
    )
    .expect("checks");
    assert!(checked.outcome.ok());
    let modules = lower(&checked).expect("lowers");
    assert_eq!(modules.len(), 2, "entry and geom");
    let root = modules.iter().find(|m| m.name == "%root").unwrap();
    let geom_m = modules.iter().find(|m| m.name == "geom").unwrap();
    assert_eq!(root.posture, Posture::Dynamic);
    assert_eq!(geom_m.posture, Posture::Checked);

    let go = fn_named(root, "%root/go");
    let seams = seams_of(go);
    assert_eq!(seams.len(), 1, "{seams:?}");
    assert_eq!(
        seams[0],
        &SeamKind::Posture {
            from: Posture::Dynamic,
            to: Posture::Checked,
        }
    );
    let twice = fn_named(geom_m, "geom/twice");
    assert_eq!(twice.params[0].ty, blue_lang_check::Ty::Int);
}

#[test]
fn a_same_posture_call_is_not_a_seam() {
    // The same shape as the posture test, but the callee is UNTYPED: both
    // modules sit at dynamic, and the call crosses nothing. A lowering that
    // stamped a seam on every foreign call fails here.
    let entry = "use(\"geom\", [:twice])\n\ndef go(n)\n  twice(n)\nend\n";
    let geom = "def twice(a)\n  a + a\nend\n";
    let checked = check_entry(
        Entry {
            path: None,
            text: entry,
        },
        &Fixed(vec![("geom", geom)]),
        None,
        Checking::Program,
    )
    .expect("checks");
    let modules = lower(&checked).expect("lowers");
    let root = modules.iter().find(|m| m.name == "%root").unwrap();
    let go = fn_named(root, "%root/go");
    assert!(
        seams_of(go).is_empty(),
        "same posture, no seam: {:?}",
        insts_of(go)
    );
    assert!(
        insts_of(go)
            .iter()
            .any(|i| matches!(i, Inst::Call { callee: Callee::Fun(f), .. } if f == "geom/twice")),
        "the call is plain: {:?}",
        insts_of(go)
    );
}

#[test]
fn assignment_through_a_branch_joins_on_a_block_parameter() {
    let module = one([
        "def pick(c)",
        "  n = 1",
        "  if c",
        "    n = 2",
        "  else",
        "    n = 3",
        "  end",
        "  n",
        "end",
    ]
    .join("\n")
    .as_str());
    let pick = fn_named(&module, "%root/pick");
    let joins: Vec<&blue_lang_ir::Param> = pick
        .blocks
        .iter()
        .flat_map(|b| b.params.iter())
        .filter(|p| p.name == "%n")
        .collect();
    assert_eq!(
        joins.len(),
        1,
        "exactly one join carries n: {:?}",
        pick.blocks
            .iter()
            .map(|b| b.params.iter().map(|p| p.name.clone()).collect::<Vec<_>>())
            .collect::<Vec<_>>()
    );
    // The returned value flows through a block parameter, so no value is
    // ever overwritten: the ret's value is a join parameter of the merge.
    let Terminator::Ret { value } = &pick.blocks.last().expect("blocks").term else {
        panic!("the function returns");
    };
    let merge_has_value = pick.blocks.iter().any(|b| b.param_values.contains(value));
    assert!(
        merge_has_value,
        "the returned value is a block parameter (SSA join), not a register"
    );
}

#[test]
fn a_module_declares_its_posture() {
    let dynamic = one("def id(x)\n  x\nend\n");
    assert_eq!(dynamic.posture, Posture::Dynamic);
    let checked_module = one("def id(x: Int) -> Int\n  x\nend\n");
    assert_eq!(checked_module.posture, Posture::Checked);
}

#[test]
fn top_level_statements_lower_into_one_toplevel_function() {
    let module = one("def main()\n  1\nend\n\nwrite_stdout(\"hi\")\n");
    let toplevel = fn_named(&module, "%toplevel");
    assert!(
        insts_of(toplevel).iter().any(
            |i| matches!(i, Inst::Call { callee: Callee::Builtin(b), .. } if b == "write_stdout")
        ),
        "{:?}",
        insts_of(toplevel)
    );
    assert!(fn_named(&module, "%root/main").blocks.len() >= 1);
}

#[test]
fn every_defined_value_has_a_type() {
    // Type preservation is total: no value exists in the types table as an
    // accident of the walk — every instruction's target is recorded.
    let module = one([
        "record point(x: Int, y: Int)",
        "def go(a, b)",
        "  p = point(a, b)",
        "  if a > b",
        "    p.x",
        "  else",
        "    p.y",
        "  end",
        "end",
    ]
    .join("\n")
    .as_str());
    for fun in &module.functions {
        for block in &fun.blocks {
            for inst in &block.insts {
                let to = match inst {
                    Inst::Const { to, .. }
                    | Inst::List { to, .. }
                    | Inst::Map { to, .. }
                    | Inst::Call { to, .. }
                    | Inst::SeamCall { to, .. }
                    | Inst::MakeRecord { to, .. }
                    | Inst::FieldGet { to, .. }
                    | Inst::TagIs { to, .. }
                    | Inst::MakeClosure { to, .. }
                    | Inst::Global { to, .. } => *to,
                };
                assert!(
                    fun.types.contains_key(&to),
                    "{} defines v{to} with no type",
                    fun.name
                );
            }
            for v in &block.param_values {
                assert!(fun.types.contains_key(v), "param value v{v} with no type");
            }
        }
    }
}

#[test]
fn a_builtin_word_taken_as_a_value_reads_the_global() {
    let module = one("def strs(xs)\n  map(to_s, xs)\nend\n");
    let strs = fn_named(&module, "%root/strs");
    assert!(
        insts_of(strs).iter().any(
            |i| matches!(i, Inst::Global { name, kind: GlobalKind::Word, .. } if name == "to_s")
        ),
        "{:?}",
        insts_of(strs)
    );
    assert!(module.capabilities.is_empty(), "{:?}", module.capabilities);
}

#[test]
fn a_module_constant_reads_the_global() {
    let module = one("LIMIT = length([1, 2, 3, 4, 5])\n\ndef over(n)\n  n > LIMIT\nend\n");
    let over = fn_named(&module, "%root/over");
    assert!(
        insts_of(over).iter().any(|i| matches!(i, Inst::Global { name, kind: GlobalKind::Constant, .. } if name == "%root/LIMIT")),
        "{:?}",
        insts_of(over)
    );
}

#[test]
fn a_host_word_taken_as_a_value_keeps_its_capability() {
    let module = one("def slurp(ps)\n  map(read_file, ps)\nend\n");
    let slurp = fn_named(&module, "%root/slurp");
    assert!(
        insts_of(slurp).iter().any(|i| matches!(i, Inst::Global { name, kind: GlobalKind::Word, .. } if name == "read_file")),
        "read_file is passed, not called: {:?}",
        insts_of(slurp)
    );
    assert!(seams_of(slurp).is_empty(), "{:?}", seams_of(slurp));
    assert_eq!(
        module.capabilities,
        vec![Capability::FileSystem].into_iter().collect(),
        "a host word passed as a value still crosses the host seam"
    );
}

#[test]
fn a_nullary_builtin_written_bare_is_still_a_call() {
    let module = one("def args()\n  argv\nend\n");
    let args = fn_named(&module, "%root/args");
    assert!(
        !insts_of(args)
            .iter()
            .any(|i| matches!(i, Inst::Global { .. })),
        "{:?}",
        insts_of(args)
    );
}

#[test]
fn a_set_of_a_global_is_refused_rather_than_shadowed() {
    let checked = checked_of("LIMIT = 5\n\ndef raise_it()\n  set!(LIMIT, 6)\n  LIMIT\nend\n");
    let what = refusal_in(&checked, "%root/raise_it");
    assert!(what.contains("a set! of the global"), "{what}");
}

// -- refusals: typed, named, located ---------------------------------------

fn catches(fun: &blue_lang_ir::Function) -> Vec<(usize, Option<u32>)> {
    fun.blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (i, b.catch))
        .collect()
}

#[test]
fn a_rescue_protects_its_body_and_binds_the_caught_error() {
    let module = one("def safe(n)\n  begin\n    10 / n\n  rescue e\n    e.message\n  end\nend\n");
    let safe = fn_named(&module, "%root/safe");
    let protected: Vec<&Block> = safe.blocks.iter().filter(|b| b.catch.is_some()).collect();
    assert!(!protected.is_empty(), "{:?}", catches(safe));
    let handler = protected[0].catch.expect("protected") as usize;
    assert!(
        protected.iter().all(|b| b.catch == Some(handler as u32)),
        "{:?}",
        catches(safe)
    );
    assert!(
        protected.iter().any(|b| b
            .insts
            .iter()
            .any(|i| matches!(i, Inst::Call { callee: Callee::Builtin(w), .. } if w == "/"))),
        "the division is inside the protected region"
    );
    let h = &safe.blocks[handler];
    assert_eq!(h.param_values.len(), 1, "{h:?}");
    assert_eq!(h.catch, None, "the handler is outside its own region");
    assert!(
        h.insts.iter().any(
            |i| matches!(i, Inst::Call { callee: Callee::Builtin(w), args, .. }
            if w == "blue-caught" && args == &h.param_values)
        ),
        "e is blue-caught of the caught value: {:?}",
        h.insts
    );
    assert_eq!(safe.blocks[0].catch, None);
}

#[test]
fn a_rescue_expression_with_no_binder_does_not_convert_the_error() {
    let module = one("def inc(n)\n  n rescue 0\nend\n");
    let inc = fn_named(&module, "%root/inc");
    let handler = inc
        .blocks
        .iter()
        .find_map(|b| b.catch)
        .expect("a protected block") as usize;
    assert!(
        !inc.blocks[handler].insts.iter().any(
            |i| matches!(i, Inst::Call { callee: Callee::Builtin(w), .. } if w == "blue-caught")
        ),
        "{:?}",
        inc.blocks[handler].insts
    );
}

#[test]
fn a_nested_rescue_hands_an_error_in_its_handler_to_the_outer_one() {
    let module = one("def twice(n)\n  begin\n    begin\n      10 / n\n    rescue e\n      20 / n\n    end\n  rescue f\n    0\n  end\nend\n");
    let twice = fn_named(&module, "%root/twice");
    let handlers: std::collections::BTreeSet<u32> =
        twice.blocks.iter().filter_map(|b| b.catch).collect();
    assert_eq!(handlers.len(), 2, "{:?}", catches(twice));
    let inner = twice
        .blocks
        .iter()
        .filter_map(|b| b.catch)
        .find(|h| twice.blocks[*h as usize].catch.is_some())
        .expect("the inner handler is protected by the outer one");
    let outer = twice.blocks[inner as usize].catch.expect("checked");
    assert_ne!(inner, outer);
    assert_eq!(twice.blocks[outer as usize].catch, None);
}

#[test]
fn a_rescue_body_that_assigns_an_outer_name_is_refused() {
    let checked = checked_of("def g()\n  y = 1\n  begin\n    y = 5\n    raise(:a, \"b\")\n  rescue _e\n    0\n  end\n  y\nend\n");
    let what = refusal_in(&checked, "%root/g");
    assert!(what.contains("a try body that assigns `y`"), "{what}");
}

#[test]
fn a_handler_that_sets_an_outer_name_is_refused() {
    let checked = checked_of("def g()\n  y = 1\n  begin\n    raise(:a, \"b\")\n  rescue _e\n    set!(y, 5)\n  end\n  y\nend\n");
    let what = refusal_in(&checked, "%root/g");
    assert!(what.contains("a handler that set!s `y`"), "{what}");
}

#[test]
fn eval_is_refused_by_name() {
    let src = "def run_it(s)\n  s\nend\n";
    let checked = checked_of(&format!("{src}\ndef later(x)\n  eval(x)\nend\n"));
    let what = refusal_in(&checked, "%root/later");
    assert!(what.contains("`eval`"), "{what}");
}

#[test]
fn a_refused_function_leaves_every_other_function_lowered() {
    let checked = checked_of(
        "def run_it(s)\n  s + 1\nend\n\ndef later(x)\n  eval(x)\nend\n\ndef main()\n  later(run_it(1))\nend\n",
    );
    let modules = lower(&checked).expect("the program lowers");
    let refused: Vec<&str> = modules
        .iter()
        .flat_map(|m| m.functions.iter())
        .filter(|f| {
            f.blocks
                .iter()
                .any(|b| matches!(b.term, Terminator::Refused { .. }))
        })
        .map(|f| f.name.as_str())
        .collect();
    assert_eq!(refused, ["%root/later"]);
    assert!(blue_lang_ir::verify(&modules).is_ok());
}

#[test]
fn a_raise_carries_every_argument_it_was_written_with() {
    let module = one("def check(n)\n  raise(:too_big, \"past\", {data: n})\nend\n");
    let check = fn_named(&module, "%root/check");
    let raised: Vec<usize> = check
        .blocks
        .iter()
        .filter_map(|b| match &b.term {
            Terminator::Raise { args, .. } => Some(args.len()),
            _ => None,
        })
        .collect();
    assert_eq!(raised, vec![3]);
}

#[test]
fn a_map_with_a_string_key_is_a_call_and_only_keyword_keys_make_a_map() {
    let module = one("def keyed(n)\n  [{a: n}, {\"a\" => n}]\nend\n");
    let keyed = fn_named(&module, "%root/keyed");
    let maps = insts_of(keyed)
        .iter()
        .filter(|i| matches!(i, Inst::Map { .. }))
        .count();
    let calls = insts_of(keyed)
        .iter()
        .filter(|i| {
            matches!(i, Inst::Call { callee: Callee::Builtin(b), .. }
                if b == blue_lang_syntax::LOWERED_MAP)
        })
        .count();
    assert_eq!((maps, calls), (1, 1), "{:?}", insts_of(keyed));
}

#[test]
fn every_value_carries_the_span_of_the_form_it_came_from() {
    let src = "def ratio(x)\n  10 / x\nend\n";
    let module = one(src);
    let ratio = fn_named(&module, "%root/ratio");
    let division = insts_of(ratio)
        .into_iter()
        .find_map(|i| match i {
            Inst::Call {
                to,
                callee: Callee::Builtin(b),
                ..
            } if b == "/" => Some(*to),
            _ => None,
        })
        .expect("the division is a call");
    let span = ratio.spans[&division];
    assert_ne!(span, tatara_lisp::Span::synthetic());
    assert!(span.start < span.end, "{span:?}");
}

#[test]
fn a_bare_name_of_a_function_with_parameters_is_its_value_not_a_call() {
    let module = one("def inc(x)\n  x + 1\nend\n\ndef all(xs)\n  map(inc, xs)\nend\n");
    let all = fn_named(&module, "%root/all");
    let insts = insts_of(all);
    assert!(
        !insts.iter().any(
            |i| matches!(i, Inst::Call { callee: Callee::Fun(f), args, .. }
            if f.ends_with("inc") && args.is_empty())
        ),
        "{insts:?}"
    );
    assert!(
        insts
            .iter()
            .any(|i| matches!(i, Inst::MakeClosure { fun, captures, .. }
            if fun.ends_with("inc") && captures.is_empty())),
        "{insts:?}"
    );
}

#[test]
fn a_tag_test_and_a_case_carry_the_runtime_word_they_call() {
    let module = one(
        "union shape = circle(r: Int) | rect(w: Int, h: Int)\n\ndef area(s)\n  case s\n  when circle(r)\n    3 * r * r\n  when rect(w, h)\n    w * h\n  end\nend\n\ndef round?(s)\n  circle?(s)\nend\n",
    );
    let area = fn_named(&module, "%root/area");
    let tests: Vec<&String> = area
        .blocks
        .iter()
        .filter_map(|b| match &b.term {
            Terminator::SwitchTag { tests, .. } => Some(tests),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(tests, vec!["%root/circle?", "%root/rect?"]);
    let round = fn_named(&module, "%root/round?");
    assert!(
        insts_of(round)
            .iter()
            .any(|i| matches!(i, Inst::TagIs { word, .. } if word == "%root/circle?")),
        "{:?}",
        insts_of(round)
    );
}

#[test]
fn a_rest_parameter_is_marked_on_the_function() {
    let module = one("def pack(a, *rest)\n  [a, rest]\nend\n\ndef pair(a, b)\n  [a, b]\nend\n");
    assert!(fn_named(&module, "%root/pack").rest);
    assert!(!fn_named(&module, "%root/pair").rest);
}

fn calls_in_block(f: &blue_lang_ir::Function, block: usize, name: &str) -> usize {
    f.blocks[block]
        .insts
        .iter()
        .filter(|i| matches!(i, Inst::Call { callee: Callee::Builtin(b), .. } if b == name))
        .count()
}

fn block_calling(f: &blue_lang_ir::Function, name: &str) -> usize {
    (0..f.blocks.len())
        .find(|b| calls_in_block(f, *b, name) > 0)
        .expect("some block calls it")
}

#[test]
fn an_or_evaluates_its_second_operand_only_where_the_first_is_falsy() {
    let m = one("def f(parts)\n  length(parts) == 1 or first(rest(parts)) == \"z\"\nend\n");
    let f = fn_named(&m, "%root/f");
    assert_eq!(calls_in_block(f, 0, "rest"), 0, "{f:?}");
    let Terminator::Branch {
        otherwise, then, ..
    } = &f.blocks[0].term
    else {
        panic!("the entry branches on the first operand: {f:?}");
    };
    assert_eq!(block_calling(f, "rest"), otherwise.0 as usize, "{f:?}");
    assert_eq!(calls_in_block(f, then.0 as usize, "rest"), 0, "{f:?}");
}

#[test]
fn an_and_evaluates_its_second_operand_only_where_the_first_is_truthy() {
    let m = one("def g(xs)\n  length(xs) > 0 and first(xs) > 2\nend\n");
    let f = fn_named(&m, "%root/g");
    assert_eq!(calls_in_block(f, 0, "first"), 0, "{f:?}");
    let Terminator::Branch {
        then, otherwise, ..
    } = &f.blocks[0].term
    else {
        panic!("the entry branches on the first operand: {f:?}");
    };
    assert_eq!(block_calling(f, "first"), then.0 as usize, "{f:?}");
    assert_eq!(calls_in_block(f, otherwise.0 as usize, "first"), 0, "{f:?}");
}

#[test]
fn an_operand_that_assigns_is_refused_rather_than_lowered_on_one_path() {
    let checked = checked_of("def h(x)\n  x > 0 and set!(x, x + 1)\n  x\nend\n");
    let what = refusal_in(&checked, "%root/h");
    assert!(what.contains("operand that assigns `x`"), "{what}");
}
