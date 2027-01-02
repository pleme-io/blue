//! The blue pipeline: **parse → check → erase → run**, in that order, once.
//!
//! The order is the whole reason this module exists. Each stage is available
//! separately for tools that want one, but the *default* path is a single
//! function, because two of the four orderings are silently wrong:
//!
//! - **Erase before check** discards every annotation, so a program with type
//!   errors passes. The checker sees `(define …)` and has nothing to check.
//! - **Run before check** reports a type error after the side effects.
//!
//! Neither fails loudly. Both produce a green run on a program that should
//! have been rejected. Leaving the order to each caller means every caller
//! is one reordering away from turning the type checker off — so the order
//! lives here, and callers ask for a *result*, not a sequence of steps.

use tatara_lisp::Sexp;
use tatara_lisp_eval::Value;

use blue_lang_check::{NameTable, Namespace};

use crate::erase::erase_types;
use crate::inputs::Inputs;
use crate::uses::Entry;

/// Why a run stopped short.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("parse error: {0}")]
    Parse(String),
    /// The check stage rejected the program — a type error, an unbound name,
    /// or any other error-severity rule in `blue_lang_check::RULES`. Carries
    /// every error, not just the first: a caller fixing one wants to see the
    /// rest. (The variant keeps its first name because it is public API on a
    /// released crate.)
    ///
    /// Each one is already rendered `file:line:col: message` against the file
    /// the offending form came from — which, in a program with imports, is
    /// frequently not the file the user named. The rendering happens here
    /// rather than at the consumer because here is where the file table exists;
    /// see `uses::ResolvedProgram::locate`.
    #[error("{} error(s) in the check stage:\n{}", .0.len(), .0.join("\n"))]
    Types(Vec<String>),
    /// **No longer reachable, and that is the point.** This reported "blue
    /// emitted a tree the reader could not read back" — a failure only a
    /// print-then-reparse hop could have. [`crate::lower_to_spanned`] deleted
    /// the hop, so there is nothing left to fail: the tree the evaluator gets
    /// IS the tree erasure produced, not a re-reading of its text.
    ///
    /// Kept rather than removed because it is public API on a released crate
    /// and a consumer may still match on it, per ★★ MODULARIZE, DON'T DELETE.
    /// It is retired, not orphaned — if a future stage ever serialises again
    /// it has a typed home. **Nothing constructs it today**; do not read its
    /// presence as evidence the pipeline can still fail this way.
    #[error("the emitted tatara-lisp could not be read back: {0}")]
    Lower(String),
    /// The program ran and raised.
    ///
    /// Rendered `file:line:col: message`, then the blue call stack the error
    /// unwound through, innermost first (`crate::observe::Fault`). The
    /// position is resolved against the file of the innermost frame's
    /// definition, so a raise inside a callee from another file names the
    /// callee's file and line; before the stack existed that case could only
    /// name the caller's file, with no position.
    #[error("runtime error: {0}")]
    Eval(Box<crate::observe::Fault>),
    /// A `use("name")` could not be resolved.
    ///
    /// Its own variant rather than folded into `Parse`, because the reader's
    /// next action is different: a parse error is in the source in front of
    /// them, an import error is in their packaging — a missing bidama, a
    /// BLUE_PATH that does not contain it, or no loader at all.
    #[error("import error: {0}")]
    Import(String),
}

impl RunError {
    /// The exit status a program that stopped here returns:
    /// [`crate::BREACH_EXIT`] for a capability breach, 1 for anything else.
    #[must_use]
    pub fn exit_status(&self) -> u8 {
        match self {
            RunError::Eval(fault) if fault.breach => crate::BREACH_EXIT,
            _ => 1,
        }
    }
}

/// What a run produced, plus what the checker did on the way.
#[derive(Debug)]
pub struct Run {
    pub value: Value,
    /// Nodes the type walk visited. Zero for a fully untyped program — this
    /// is what makes "no annotations, no analysis" a *measurement* rather
    /// than a claim.
    pub visited: usize,
    /// Declarations that carried an annotation.
    pub typed_decls: usize,
    /// Boundaries where typed code meets untyped code.
    pub seams: usize,
}

/// Parse blue source to tatara-lisp forms.
pub fn parse(src: &str) -> Result<Vec<Sexp>, RunError> {
    parse_with_depth(src, blue_lang_syntax::MAX_EXPR_DEPTH)
}

/// [`parse`] with the parser's nesting bound supplied by the caller.
///
/// The bound exists so a stack overflow — which `catch_unwind` cannot catch —
/// arrives as a typed `Err` instead. It is a *limit*, not a dialect: raising
/// it changes no program's meaning, which is exactly why it is safe to expose
/// as configuration (`blue-lang-cli`'s `config` module holds the rule).
pub fn parse_with_depth(src: &str, max_depth: usize) -> Result<Vec<Sexp>, RunError> {
    blue_lang_syntax::parse_program_with_depth(src, max_depth)
        .map_err(|e| RunError::Parse(e.to_string()))
}

/// [`parse_with_depth`] keeping **every node's** source span.
///
/// The door for anything that will report a position to a human. It exists here,
/// beside the spanless one, so a caller that wants spans still parses under the
/// CONFIGURED nesting bound — a separate `blue_lang_syntax` call would be the
/// second door `parse_with_depth`'s own docs exist to prevent, with
/// `max_expr_depth` true of some subcommands and not others.
pub fn parse_tree_with_depth(
    src: &str,
    max_depth: usize,
) -> Result<Vec<blue_lang_syntax::Spanned>, RunError> {
    blue_lang_syntax::parse_program_tree_with_depth(src, max_depth)
        .map_err(|e| RunError::Parse(e.to_string()))
}

/// [`parse`] keeping **every node's** source span.
///
/// The spanned twin of [`parse`], at the same default bound — the door for
/// anything downstream of a parse that will report a position, which since
/// `use` learned to carry file identity is every path through
/// [`run_in_surface`].
pub fn parse_tree(src: &str) -> Result<Vec<blue_lang_syntax::Spanned>, RunError> {
    parse_tree_with_depth(src, blue_lang_syntax::MAX_EXPR_DEPTH)
}

/// Run blue source with no build inputs.
pub fn run(src: &str) -> Result<Run, RunError> {
    run_with_inputs(src, Inputs::new())
}

/// Run blue source, giving the macro phase access to verified build inputs.
///
/// `inputs` is already verified — [`Inputs`] cannot hold bytes that do not match
/// their declared hash — so nothing here re-checks. The capability a macro gains
/// is exactly "these hashed bytes", never a path.
pub fn run_with_inputs(src: &str, inputs: Inputs) -> Result<Run, RunError> {
    run_with_loader(src, inputs, &crate::uses::NoLoader)
}

/// Run blue source with a loader, so `use("name")` can resolve.
///
/// Split from [`run_with_inputs`] rather than folded into it because loading a
/// package reads a filesystem, and this crate has a `wasm32-unknown-unknown`
/// consumer with zero host imports. The capability is injected by callers that
/// have it — `blue_lang_pkg::LoadPath` is the real one — and absent by default,
/// where a `use` is a typed error naming the package.
pub fn run_with_loader(
    src: &str,
    inputs: Inputs,
    loader: &dyn crate::uses::Loader,
) -> Result<Run, RunError> {
    run_in_surface(Entry::anonymous(src), inputs, loader, None)
}

/// Run blue source written in a `yakugo` surface.
///
/// The pack applies at PARSE time and nowhere else — by the time the checker
/// sees the program it is canonical, so every stage below is identical whatever
/// surface the author wrote in. That is what makes a surface a surface: it
/// changes how a program is spelled and nothing about how it runs.
///
/// `entry` carries the source AND the file it was read from, because a type
/// error has to be reported somewhere: a caller with a path should pass it, and
/// one without ([`Entry::anonymous`]) gets diagnostics that say so rather than
/// diagnostics that guess. Imported packages name themselves through the
/// loader either way.
///
/// # Errors
///
/// As [`run_with_loader`].
pub fn run_in_surface(
    entry: Entry<'_>,
    inputs: Inputs,
    loader: &dyn crate::uses::Loader,
    surface: Option<&blue_lang_syntax::yakugo::Yakugo>,
) -> Result<Run, RunError> {
    run_framed(entry, inputs, loader, surface, None)
}

/// [`run_in_surface`] held to `hold` when one is given: a host name it
/// withholds, written in the entry file, refuses the program before it runs,
/// and one reached through a bidama or a spawned process is a breach where it
/// is called; a provided capability's names reach its provider. `None` runs
/// with every capability.
///
/// # Errors
///
/// As [`run_with_loader`], and [`RunError::Types`] naming each host name the
/// entry file writes that `hold` withholds.
pub fn run_framed(
    entry: Entry<'_>,
    inputs: Inputs,
    loader: &dyn crate::uses::Loader,
    surface: Option<&blue_lang_syntax::yakugo::Yakugo>,
    hold: Option<&crate::Hold>,
) -> Result<Run, RunError> {
    run_framed_accounted(
        entry,
        inputs,
        loader,
        surface,
        hold,
        &crate::Account::default(),
    )
}

/// [`run_framed`] giving `account` of itself: the host calls the run and its
/// processes make, and the identities of what it runs (`crate::Account`).
///
/// # Errors
///
/// As [`run_framed`].
pub fn run_framed_accounted(
    entry: Entry<'_>,
    inputs: Inputs,
    loader: &dyn crate::uses::Loader,
    surface: Option<&blue_lang_syntax::yakugo::Yakugo>,
    hold: Option<&crate::Hold>,
    account: &crate::Account,
) -> Result<Run, RunError> {
    run_framed_on(
        entry,
        inputs,
        loader,
        surface,
        hold,
        account,
        Executor::Walker,
    )
}

/// What evaluates a checked, erased program: the tree-walker, or the
/// bytecode VM (`tatara_lisp_eval::Interpreter::eval_program_vm`), which
/// compiles the whole program, its `main` call included, to one chunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Executor {
    #[default]
    Walker,
    Vm,
    Auto,
}

/// [`run_framed_accounted`] on the chosen [`Executor`]. Every stage before
/// evaluation, and the frame, are the same for both.
///
/// # Errors
///
/// As [`run_framed_accounted`]; on the VM a runtime error carries its
/// message, without the walker's place and stack.
pub fn run_framed_on(
    entry: Entry<'_>,
    inputs: Inputs,
    loader: &dyn crate::uses::Loader,
    surface: Option<&blue_lang_syntax::yakugo::Yakugo>,
    hold: Option<&crate::Hold>,
    account: &crate::Account,
    executor: Executor,
) -> Result<Run, RunError> {
    run_framed_planned(
        entry, inputs, loader, surface, hold, account, executor, None,
    )
}

/// What a planner hands back: the observer that answers the program's calls,
/// and the reason the door receipt gives for it.
pub type Planned = (std::sync::Arc<dyn crate::observe::CallObserver>, String);

/// The observer a planner offers [`run_framed_planned`]: given the program
/// and the definitions [`crate::door::overlapping`] found (possibly none), the
/// observer that answers its calls, or `None` to let the door choose.
pub type MemoPlanner<'p> = &'p dyn Fn(&Watched<'_>, &[(usize, String)]) -> Option<Planned>;

/// [`run_framed_on`] with a planner. On [`Executor::Auto`], the planner sees
/// every program with the definitions that call themselves at two or more
/// places; a program it offers an observer for runs on the walker under that
/// observer, and any other takes the door [`crate::door::choose`] picks.
///
/// # Errors
///
/// As [`run_framed_on`].
#[allow(clippy::too_many_arguments)]
pub fn run_framed_planned(
    entry: Entry<'_>,
    inputs: Inputs,
    loader: &dyn crate::uses::Loader,
    surface: Option<&blue_lang_syntax::yakugo::Yakugo>,
    hold: Option<&crate::Hold>,
    account: &crate::Account,
    executor: Executor,
    memo: Option<MemoPlanner<'_>>,
) -> Result<Run, RunError> {
    // The interpreter is built BEFORE the check stage, because it is the check
    // stage's name oracle: every builtin, macro and special form a program may
    // name is read off the interpreter that will run it, never off a list.
    // Building it is not a stage; nothing is evaluated until `eval_prepared`.
    let inputs_again = inputs.clone();
    let named = account.sink.clone();
    let witness = (executor == Executor::Auto).then(|| account.sink.clone().unwrap_or_default());
    if let Some(sink) = &account.sink {
        sink.pass();
    }
    let witnessing;
    let account = match &witness {
        Some(sink) => {
            witnessing = crate::Account {
                sink: Some(std::sync::Arc::clone(sink)),
                ..account.clone()
            };
            &witnessing
        }
        None => account,
    };
    let (mut interp, mut prepared) = prepared_on(entry, inputs, loader, surface, hold)?;
    hold_to_frame(&mut interp, &mut prepared, hold, account)?;
    if let (Executor::Auto, Some(planner)) = (executor, memo) {
        let repeating = crate::door::overlapping(&prepared.erased);
        {
            let definitions = std::sync::Arc::new(crate::observe::Definitions::of(
                &prepared.program,
                &prepared.erased,
            ));
            let offered = planner(
                &Watched {
                    definitions: &definitions,
                    program: &prepared.program,
                    lowered: &prepared.lowered,
                    erased: &prepared.erased,
                    identity: prepared.identity,
                },
                &repeating,
            );
            if let Some((observer, reason)) = offered {
                if let Ok(mut slot) = account.door.lock() {
                    *slot = Some(crate::door::Door::chosen(crate::door::Ran::Walker, reason));
                }
                interp.set_call_observer(Some(observer));
                let value =
                    evaluate_held(&mut interp, &mut prepared, hold, account, Executor::Walker);
                interp.set_call_observer(None);
                let run = value.map(|value| Run {
                    value,
                    visited: prepared.visited,
                    typed_decls: prepared.typed_decls,
                    seams: prepared.seams,
                });
                left(prepared);
                return run;
            }
        }
    }
    let door = match executor {
        Executor::Auto => crate::door::choose_kept(
            &prepared.erased,
            &|n| interp.lookup_global(n).is_some(),
            prepared.identity.as_ref(),
        ),
        Executor::Vm => crate::door::Door::chosen(crate::door::Ran::Vm, "the run named the vm"),
        Executor::Walker => {
            crate::door::Door::chosen(crate::door::Ran::Walker, "the run named the walker")
        }
    };
    let chosen = executor;
    let executor = match door.ran {
        crate::door::Ran::Vm => Executor::Vm,
        crate::door::Ran::Walker => Executor::Walker,
    };
    if let Ok(mut slot) = account.door.lock() {
        *slot = Some(door);
    }
    let recording = witness.as_ref().filter(|_| executor == Executor::Vm);
    if let Some(sink) = recording {
        sink.record();
        crate::door::gate(sink, &mut interp);
    } else if let Some(sink) = &named {
        crate::door::gate(sink, &mut interp);
    }
    let value = match (
        evaluate_held(&mut interp, &mut prepared, hold, account, executor),
        recording,
    ) {
        (Err(RunError::Eval(vm)), Some(sink)) if chosen == Executor::Auto => {
            sink.replay();
            let (mut again, mut replayed) =
                prepared_on(entry, inputs_again, loader, surface, hold)?;
            hold_to_frame(&mut again, &mut replayed, hold, account)?;
            crate::door::gate(sink, &mut again);
            let walker = evaluate_held(&mut again, &mut replayed, hold, account, Executor::Walker);
            let (outcome, why) = crate::door::witnessed(&vm.message, walker, sink);
            if let Ok(mut slot) = account.door.lock() {
                *slot = Some(crate::door::Door::chosen(crate::door::Ran::Walker, why));
            }
            outcome?
        }
        (outcome, _) => outcome?,
    };
    let run = Run {
        value,
        visited: prepared.visited,
        typed_decls: prepared.typed_decls,
        seams: prepared.seams,
    };
    left(prepared);
    Ok(run)
}

fn left(prepared: Prepared) {
    if LEAVES.with(std::cell::Cell::get) {
        std::mem::forget(prepared);
    }
}

thread_local! {
    static LEAVES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether a run on this thread leaves its program's trees unfreed when it
/// ends: for a host that exits after one run, where freeing them is work the
/// exit does anyway. Off unless a host turns it on.
pub fn leave_trees(on: bool) {
    LEAVES.with(|l| l.set(on));
}

/// A prepared program's top-level forms, then its `main`, held to
/// `max_alloc_bytes` ([`crate::memory`]), met with `hold`'s.
fn evaluate_held(
    interp: &mut tatara_lisp_eval::Interpreter<()>,
    prepared: &mut Prepared,
    hold: Option<&crate::Hold>,
    account: &crate::Account,
    executor: Executor,
) -> Result<Value, RunError> {
    let bound = crate::execution_bounds_under(hold).max_alloc_bytes;
    let (outcome, over) = crate::memory::held_on(interp, bound, |interp| match executor {
        Executor::Walker => {
            let value = crate::timings::stage(crate::timings::Stage::Eval, || {
                eval_prepared(interp, prepared, &mut ())
            })?;
            Ok(crate::timings::stage(crate::timings::Stage::Main, || {
                call_main(interp, prepared, &mut ())
            })?
            .unwrap_or(value))
        }
        Executor::Vm | Executor::Auto => eval_on_vm(interp, prepared, &mut ()),
    });
    crate::timings::steps(interp.steps_spent());
    if let Some(steps) = &account.steps {
        steps.store(
            u64::try_from(interp.steps_spent()).unwrap_or(u64::MAX),
            std::sync::atomic::Ordering::Relaxed,
        );
    }
    refused_past(outcome, over)
}

/// `outcome`, or the memory refusal when the evaluation passed `over` and
/// still returned.
fn refused_past<T>(outcome: Result<T, RunError>, over: Option<u64>) -> Result<T, RunError> {
    match (outcome, over) {
        (Ok(_), Some(bound)) => Err(RunError::Eval(Box::new(crate::observe::Fault::unplaced(
            &crate::memory::refusal(bound),
            &[],
        )))),
        (outcome, _) => outcome,
    }
}

/// Bind `hold` into `interp` and its processes, with each scoped provider's
/// packages moved onto it (`Hold::rebind_scoped`); a withheld name the entry
/// file writes refuses the program before it runs. With an `account` that
/// identifies, the program's identities are deferred to it and the node is
/// attached again knowing them; without a hold or one, nothing changes.
fn hold_to_frame(
    interp: &mut tatara_lisp_eval::Interpreter<()>,
    prepared: &mut Prepared,
    hold: Option<&crate::Hold>,
    account: &crate::Account,
) -> Result<(), RunError> {
    if account.defer_identities(
        &prepared.program,
        std::sync::Arc::clone(&prepared.lowered),
        main_key(prepared),
    ) {
        let places = places_of(&prepared.program, &prepared.erased);
        account.places.defer(move || places);
    }
    let Some(hold) = hold else {
        if account.identify.is_some() || account.sink.is_some() {
            crate::attach_node_accounted(interp, None, account);
        }
        return Ok(());
    };
    let withheld = hold.rebind_scoped(&prepared.program, &mut prepared.erased);
    let escapes = entry_escapes(&prepared.program, &withheld, &|cap| hold.grant_advice(cap));
    if !escapes.is_empty() {
        return Err(RunError::Types(escapes));
    }
    hold.bind(interp, "this run's frame", &account.host_io);
    crate::attach_node_accounted(interp, Some(hold), account);
    Ok(())
}

/// Each key a top-level `define` of `program` binds (`erased`, one form per
/// top-level form), with the file it came from: what a crash trace turns a
/// breaching call's span into a file, line and column against. Each file's
/// text is shared by every key it defines.
fn places_of(
    program: &crate::uses::ResolvedProgram,
    erased: &[tatara_lisp::Spanned],
) -> std::collections::BTreeMap<String, blue_lang_proc::Source> {
    let files: Vec<blue_lang_proc::Source> = program
        .files()
        .iter()
        .map(|f| blue_lang_proc::Source {
            file: f
                .path
                .as_ref()
                .map_or_else(|| "<anonymous>".to_string(), |p| p.display().to_string()),
            text: std::sync::Arc::from(f.text.as_str()),
        })
        .collect();
    erased
        .iter()
        .enumerate()
        .filter_map(|(i, form)| {
            let key = blue_lang_proc::violation::defined_key(form)?;
            let source = files.get(program.owner_of(i)?.index())?;
            Some((key.to_string(), source.clone()))
        })
        .collect()
}

fn entry_escapes(
    program: &crate::uses::ResolvedProgram,
    refused: &[(&'static str, blue_lang_waku::Capability)],
    grant: &dyn Fn(blue_lang_waku::Capability) -> String,
) -> Vec<String> {
    use crate::uses::ResolvedProgram;
    let forms: Vec<tatara_lisp::Spanned> = program
        .forms()
        .iter()
        .enumerate()
        .filter(|(i, _)| program.owner_of(*i) == Some(ResolvedProgram::ENTRY))
        .map(|(_, f)| f.clone())
        .collect();
    let capability = |name: &str| refused.iter().find(|(n, _)| *n == name).map(|(_, c)| *c);
    blue_lang_waku::free_names(&forms, &|name| capability(name).is_none())
        .into_iter()
        .filter_map(|name| {
            let cap = capability(&name)?;
            let at = program
                .file(ResolvedProgram::ENTRY)
                .and_then(|f| f.path.clone())
                .map_or_else(|| "<entry>".to_string(), |p| p.display().to_string());
            Some(format!(
                "{at}: refused: `{name}` reaches the host ({}), which {}",
                cap.label(),
                grant(cap)
            ))
        })
        .collect()
}

/// The interpreter a program runs on, with `inputs` bound for its macros.
fn runtime(inputs: Inputs) -> tatara_lisp_eval::Interpreter<()> {
    let mut interp =
        crate::timings::stage(crate::timings::Stage::Runtime, crate::interpreter_hostless);
    crate::inputs::install_input_primitives(&mut interp, inputs);
    interp
}

/// [`runtime`], and the program prepared against that interpreter's names.
fn prepared_on(
    entry: Entry<'_>,
    inputs: Inputs,
    loader: &dyn crate::uses::Loader,
    surface: Option<&blue_lang_syntax::yakugo::Yakugo>,
    hold: Option<&crate::Hold>,
) -> Result<(tatara_lisp_eval::Interpreter<()>, Prepared), RunError> {
    let cacheable = surface.is_none() && inputs.is_empty();
    let interp = runtime(inputs);
    let builtins = crate::timings::stage(crate::timings::Stage::Names, || builtin_names(&interp));
    let folding = crate::fold::unbounded(crate::execution_bounds_under(hold));
    let prepared =
        crate::program_cache::prepared(entry, loader, &builtins, folding, cacheable, |loader| {
            prepare(entry, loader, surface, &builtins, folding)
        })?;
    Ok((interp, prepared))
}

/// A program past every stage before evaluation, kept as data: the tree
/// `def_hash` reads (`lowered`), the tree that runs (`erased`), one form per
/// top-level form of `program` in both, and the runtime key of the entry
/// file's `main`. What `blue bundle` seals into an appliance, and what
/// [`run_compiled`] evaluates with no loader and no checker.
pub struct Compiled {
    pub program: crate::uses::ResolvedProgram,
    pub lowered: Vec<tatara_lisp::Spanned>,
    pub erased: Vec<tatara_lisp::Spanned>,
    pub main: Option<String>,
}

/// Parse, resolve, check and erase `entry`, and stop before evaluation. Under
/// a `hold`, a host name the entry file writes that the hold withholds
/// refuses the program here, as [`run_framed`] refuses it before it runs.
///
/// # Errors
///
/// As [`run_framed`], with no runtime error: nothing is evaluated.
pub fn compile(
    entry: Entry<'_>,
    loader: &dyn crate::uses::Loader,
    surface: Option<&blue_lang_syntax::yakugo::Yakugo>,
    hold: Option<&crate::Hold>,
) -> Result<Compiled, RunError> {
    let (_, prepared) = prepared_on(entry, Inputs::new(), loader, surface, hold)?;
    if let Some(hold) = hold {
        let escapes = entry_escapes(&prepared.program, &hold.withheld_host_names(), &|cap| {
            format!(
                "this bundle's policy does not allow; declare allow(%i[{}]) in the project's Bluefile and run `blue lock`",
                cap.spelling()
            )
        });
        if !escapes.is_empty() {
            return Err(RunError::Types(escapes));
        }
    }
    let main = main_key(&prepared);
    let Prepared {
        program,
        lowered,
        erased,
        ..
    } = prepared;
    Ok(Compiled {
        program,
        lowered: std::sync::Arc::unwrap_or_clone(lowered),
        erased,
        main,
    })
}

/// An interpreter bound to `hold`, for forms already compiled. `who` names the
/// hold in a breach's message.
#[must_use]
pub fn runtime_held(hold: &crate::Hold, who: &'static str) -> tatara_lisp_eval::Interpreter<()> {
    let mut interp = runtime(Inputs::new());
    let account = crate::Account::default();
    hold.bind(&mut interp, who, &account.host_io);
    crate::attach_node_accounted(&mut interp, Some(hold), &account);
    interp
}

/// Evaluate compiled forms under `hold`, then call `main` when one is named.
/// The hold is not optional: a compiled program has no ambient run. `who`
/// names the hold in a breach's message. Errors carry no position: the
/// forms carry no source.
///
/// # Errors
///
/// [`RunError::Eval`] when a form or `main` raises, a breach included
/// ([`crate::observe::Fault::breach`]).
pub fn run_compiled(
    erased: &[tatara_lisp::Spanned],
    main: Option<&str>,
    hold: &crate::Hold,
    who: &'static str,
) -> Result<Value, RunError> {
    let mut interp = runtime_held(hold, who);
    let fault = |e: tatara_lisp_eval::EvalError| {
        RunError::Eval(Box::new(crate::observe::Fault::unplaced(
            &crate::memory::named(e),
            erased,
        )))
    };
    let bound = hold.execution_bounds().max_alloc_bytes;
    let (outcome, over) = crate::memory::held_on(&mut interp, bound, |interp| {
        let mut value = Value::Nil;
        for form in erased {
            value = interp.eval_top_form(form, &mut ()).map_err(fault)?;
        }
        if let Some(key) = main {
            let at = tatara_lisp::Span::synthetic();
            let call = tatara_lisp::Spanned::new(
                at,
                tatara_lisp::SpannedForm::List(vec![tatara_lisp::Spanned::new(
                    at,
                    tatara_lisp::SpannedForm::Atom(tatara_lisp::Atom::Symbol(key.to_string())),
                )]),
            );
            value = interp.eval_top_form(&call, &mut ()).map_err(fault)?;
        }
        Ok(value)
    });
    refused_past(outcome, over)
}

/// A run watched by a call observer, and the definitions the observer was
/// built over.
pub struct Observed {
    pub definitions: std::sync::Arc<crate::observe::Definitions>,
    /// The run itself: its value, or the error it stopped on.
    pub outcome: Result<Run, RunError>,
}

/// What a call observer is built from: the program past every stage before
/// evaluation, its tree before erasure (what `def_hash` reads) and after it
/// (what runs), and the definitions read off it.
pub struct Watched<'a> {
    pub definitions: &'a std::sync::Arc<crate::observe::Definitions>,
    pub program: &'a crate::uses::ResolvedProgram,
    pub lowered: &'a [tatara_lisp::Spanned],
    pub erased: &'a [tatara_lisp::Spanned],
    pub identity: Option<[u8; 32]>,
}

/// [`run_in_surface`] with a call observer installed for the evaluation.
/// `watch` builds the observer once every stage before evaluation has
/// passed; the profiler, the tracer, coverage and the call memo are all built
/// this way (`crate::observe::Recorder`, `blue-lang-mondou`'s
/// `recall::Recall`).
///
/// # Errors
///
/// A parse, import or check error, which leaves nothing to run. A runtime
/// error is the [`Observed::outcome`], so what ran before it is still read.
pub fn run_observed(
    entry: Entry<'_>,
    inputs: Inputs,
    loader: &dyn crate::uses::Loader,
    surface: Option<&blue_lang_syntax::yakugo::Yakugo>,
    watch: impl FnOnce(&Watched<'_>) -> std::sync::Arc<dyn crate::observe::CallObserver>,
) -> Result<Observed, RunError> {
    run_observed_framed(entry, inputs, loader, surface, None, watch)
}

/// [`run_observed`] held to `frame` as [`run_framed`] holds a run.
///
/// # Errors
///
/// As [`run_observed`], and as [`run_framed`] for a host name the entry file
/// writes that `frame` does not grant.
pub fn run_observed_framed(
    entry: Entry<'_>,
    inputs: Inputs,
    loader: &dyn crate::uses::Loader,
    surface: Option<&blue_lang_syntax::yakugo::Yakugo>,
    hold: Option<&crate::Hold>,
    watch: impl FnOnce(&Watched<'_>) -> std::sync::Arc<dyn crate::observe::CallObserver>,
) -> Result<Observed, RunError> {
    run_observed_accounted(
        entry,
        inputs,
        loader,
        surface,
        hold,
        &crate::Account::default(),
        watch,
    )
}

/// [`run_observed_framed`] giving `account` of itself, as
/// [`run_framed_accounted`] does.
///
/// # Errors
///
/// As [`run_observed_framed`].
pub fn run_observed_accounted(
    entry: Entry<'_>,
    inputs: Inputs,
    loader: &dyn crate::uses::Loader,
    surface: Option<&blue_lang_syntax::yakugo::Yakugo>,
    hold: Option<&crate::Hold>,
    account: &crate::Account,
    watch: impl FnOnce(&Watched<'_>) -> std::sync::Arc<dyn crate::observe::CallObserver>,
) -> Result<Observed, RunError> {
    let (mut interp, mut prepared) = prepared_on(entry, inputs, loader, surface, hold)?;
    hold_to_frame(&mut interp, &mut prepared, hold, account)?;
    let definitions = std::sync::Arc::new(crate::observe::Definitions::of(
        &prepared.program,
        &prepared.erased,
    ));
    interp.set_call_observer(Some(watch(&Watched {
        definitions: &definitions,
        program: &prepared.program,
        lowered: &prepared.lowered,
        erased: &prepared.erased,
        identity: prepared.identity,
    })));
    let outcome =
        evaluate_held(&mut interp, &mut prepared, hold, account, Executor::Walker).map(|value| {
            Run {
                value,
                visited: prepared.visited,
                typed_decls: prepared.typed_decls,
                seams: prepared.seams,
            }
        });
    interp.set_call_observer(None);
    left(prepared);
    Ok(Observed {
        definitions,
        outcome,
    })
}

/// A program past every stage before evaluation: parsed, its imports
/// resolved, type-checked and erased. What [`run_in_surface`] and
/// [`crate::hosted::load_hosted`] both evaluate, so the stage order this
/// module exists to own is written once for both.
pub(crate) struct Prepared {
    program: crate::uses::ResolvedProgram,
    lowered: std::sync::Arc<Vec<tatara_lisp::Spanned>>,
    erased: Vec<tatara_lisp::Spanned>,
    visited: usize,
    typed_decls: usize,
    seams: usize,
    levers: Levers,
    identity: Option<[u8; 32]>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Levers {
    fused: Vec<String>,
    folded: Vec<String>,
    indexed: usize,
    built: usize,
}

impl Prepared {
    pub(crate) fn identify(&mut self, key: [u8; 32]) {
        self.identity = Some(key);
    }

    pub(crate) fn parts(&self) -> Option<(serde_json::Value, [&[tatara_lisp::Spanned]; 3])> {
        let meta = serde_json::json!({
            "program": self.program.to_json()?,
            "visited": self.visited,
            "typed_decls": self.typed_decls,
            "seams": self.seams,
            "fused": self.levers.fused,
            "folded": self.levers.folded,
            "indexed": self.levers.indexed,
            "built": self.levers.built,
        });
        Some((meta, [self.program.forms(), &self.lowered, &self.erased]))
    }

    pub(crate) fn from_parts(
        v: &serde_json::Value,
        [forms, lowered, erased]: [Vec<tatara_lisp::Spanned>; 3],
    ) -> Option<Self> {
        let count = |key: &str| {
            v.get(key)
                .and_then(serde_json::Value::as_u64)
                .and_then(|n| usize::try_from(n).ok())
        };
        let names = |key: &str| {
            v.get(key)?
                .as_array()?
                .iter()
                .map(|n| n.as_str().map(str::to_string))
                .collect::<Option<Vec<String>>>()
        };
        let program = crate::uses::ResolvedProgram::from_json(v.get("program")?, forms)?;
        if erased.len() != program.forms().len() || lowered.len() != erased.len() {
            return None;
        }
        Some(Self {
            program,
            lowered: std::sync::Arc::new(lowered),
            erased,
            visited: count("visited")?,
            typed_decls: count("typed_decls")?,
            seams: count("seams")?,
            levers: Levers {
                fused: names("fused")?,
                folded: names("folded")?,
                indexed: count("indexed")?,
                built: count("built")?,
            },
            identity: None,
        })
    }

    pub(crate) fn replay_levers(&self) {
        crate::timings::fused(&self.levers.fused);
        crate::timings::folded(&self.levers.folded);
        crate::timings::indexed(self.levers.indexed);
        crate::timings::built(self.levers.built);
    }

    /// The forms the evaluator will run: every file's, resolved and erased.
    pub(crate) fn erased(&self) -> &[tatara_lisp::Spanned] {
        &self.erased
    }

    /// Every file the program was resolved from, the entry first.
    pub(crate) fn files(&self) -> &[crate::uses::SourceFile] {
        self.program.files()
    }

    /// The entry file's namespace.
    pub(crate) fn entry_namespace(&self) -> Namespace {
        let first = (0..self.program.forms().len())
            .find(|i| self.program.owner_of(*i) == Some(crate::uses::ResolvedProgram::ENTRY));
        match first {
            Some(i) => namespace_of(&self.program, i),
            None => match self
                .program
                .file(crate::uses::ResolvedProgram::ENTRY)
                .and_then(|f| f.package.clone())
            {
                Some(p) => Namespace::Bidama(p),
                None => Namespace::File(String::new()),
            },
        }
    }
}

/// Parse, resolve, check and erase, in that order.
///
/// `builtins` is the name table of the interpreter that will evaluate the
/// result ([`builtin_names`]); the check stage resolves the program's names
/// against it.
pub(crate) fn prepare(
    entry: Entry<'_>,
    loader: &dyn crate::uses::Loader,
    surface: Option<&blue_lang_syntax::yakugo::Yakugo>,
    builtins: &NameTable,
    folding: bool,
) -> Result<Prepared, RunError> {
    let mut program = parse_and_resolve(entry, loader, surface)?;

    // `test` blocks are declarations for the harness, not code to run.
    //
    // Dropped here rather than in `resolve_uses`, because `blue test` calls
    // the resolver and then NEEDS the entry file's blocks — so the two
    // callers want different things and the split has to live at this level.
    //
    // Without this, `blue run` on a file containing its own tests fails with
    // `unbound symbol: deftest`: every package in the bidama distribution
    // carries tests, so every one of them was unrunnable.
    //
    // Through `retain`, which drops each form's owner with it. A plain filter
    // over the forms alone would slide every later form onto the wrong file.
    program.retain(|f| !crate::uses::is_test_form(f));

    // CHECK, on the annotated tree — the only tree that has annotations.
    //
    // **On the REAL spanned tree, including every imported package's.** This
    // was the one caller that checked a spanless lift, because `resolve_uses`
    // flattened the entry file and its imports into one list and `Span` is a
    // byte range with no file identity — so a real span here would have
    // reported an imported package's error at that offset in the ENTRY file, a
    // precise-looking answer pointing at unrelated code.
    //
    // The fix is not a wider `Span` (that type is upstream, and its own docs
    // put file identity on the caller: spans "are meaningful only relative to
    // the string that produced them, which the caller is responsible for
    // holding onto"). blue holds onto it BESIDE the span, per top-level form —
    // see `uses::ResolvedProgram`.
    let (outcome, names, cached) = crate::timings::stage(crate::timings::Stage::Check, || {
        check_stage(&program, builtins, false)
    });
    if !outcome.ok() {
        return Err(RunError::Types(
            outcome
                .errors()
                // `file:line:col: error[CODE]: message`, resolved against the
                // file the form actually came from, then its help line.
                .map(|d| render(&program, d))
                .collect(),
        ));
    }

    // ERASE, so the interpreter never sees a type — **on the spanned tree,
    // and back out as one.**
    //
    // This used to be `erase_types(&program.sexps())` followed by a
    // `lower_to_spanned` that stamped `Span::synthetic()` over every node, and
    // the comment here said carrying real positions through was "a larger
    // piece and is NOT built". It was not larger: erasure only ever DELETES
    // nodes — the single node it invents is the `define` replacing
    // `define-typed` — so there was never anything for a synthetic span to
    // stand in for. See `crate::erase`.
    //
    // No lowering step follows. The tree the evaluator receives IS the tree the
    // parser built, minus annotations, with the author's byte offsets intact.
    let (lowered, erased, levers) = crate::timings::stage(crate::timings::Stage::Erase, || {
        let lowered = cached.map_or_else(|| lower(&program, &names), |c| c.lowered);
        let fused = crate::erase::erase_fused(&lowered);
        let mut levers = Levers {
            fused: fused.chains.clone(),
            ..Levers::default()
        };
        let forms = if folding && crate::fold::enabled() {
            let folded = crate::fold::fold(fused.forms, &lowered);
            levers.folded = folded.calls;
            folded.forms
        } else {
            fused.forms
        };
        let forms = if folding && crate::member_index::enabled() {
            let indexed = crate::member_index::index(forms, &lowered);
            levers.indexed = indexed.lists;
            indexed.forms
        } else {
            forms
        };
        let forms = if folding && crate::builder::enabled() {
            let built = crate::builder::build(forms, &lowered);
            levers.built = built.sites.len();
            built.forms
        } else {
            forms
        };
        (lowered, forms, levers)
    });

    Ok(Prepared {
        program,
        lowered: std::sync::Arc::new(lowered),
        erased,
        visited: outcome.stats.visited,
        typed_decls: outcome.stats.typed_decls,
        seams: outcome.seams.len(),
        levers,
        identity: None,
    })
    .inspect(Prepared::replay_levers)
}

/// Parse the entry (in `surface`, if one is given) and splice in its imports.
pub(crate) fn parse_and_resolve(
    entry: Entry<'_>,
    loader: &dyn crate::uses::Loader,
    surface: Option<&blue_lang_syntax::yakugo::Yakugo>,
) -> Result<crate::uses::ResolvedProgram, RunError> {
    let forms = crate::timings::stage(crate::timings::Stage::Parse, || {
        let mut forms = match surface {
            Some(pack) => blue_lang_syntax::parse_program_tree_in(entry.text, pack)
                .map_err(|e| RunError::Parse(e.to_string()))?,
            None => loader
                .parse(entry.text)
                .map_err(|e| RunError::Parse(e.to_string()))?,
        };
        // Every `@doc` example is a `test` block of the entry file: checked with
        // the file's names, run by `blue test`, dropped by `run` with the others.
        if surface.is_none() {
            let tests = blue_lang_syntax::doc::doctests(entry.text)
                .map_err(|e| RunError::Parse(e.to_string()))?;
            let drawn = generated_properties(&forms, &tests)?;
            let laws = generated_laws(&forms)?;
            forms.extend(tests);
            forms.extend(drawn);
            forms.extend(laws);
        }
        Ok::<_, RunError>(forms)
    })?;

    // RESOLVE imports first, so everything below sees ONE program.
    //
    // Before the check on purpose: imported code is type-checked at the point
    // its consumer imports it, rather than at whatever later moment its code
    // first runs. A package that does not typecheck should break its importer's
    // build, not their production run.
    //
    // One program, but not one FILE: the result records which file each
    // top-level form came from, which is what lets a diagnostic below name a
    // place instead of only a problem.
    crate::timings::stage(crate::timings::Stage::Resolve, || {
        crate::uses::resolve_uses(forms, entry, loader).map_err(RunError::Import)
    })
}

/// The entry file's generated properties (`blue_lang_check::properties`):
/// read the seed only when the file has an example, so a program with none
/// never reads `BLUE_PROPERTY_SEED`.
fn generated_properties(
    forms: &[tatara_lisp::Spanned],
    tests: &[tatara_lisp::Spanned],
) -> Result<Vec<tatara_lisp::Spanned>, RunError> {
    use blue_lang_check::properties::{properties, Setting};
    if tests.is_empty() {
        return Ok(Vec::new());
    }
    match Setting::configured().map_err(RunError::Parse)? {
        Setting::Off => Ok(Vec::new()),
        Setting::Seed(seed) => Ok(properties(forms, tests, seed)),
    }
}

/// The entry file's law blocks (`blue_lang_check::laws`): read the settings
/// only when the file has a typed law, so a program with none reads neither
/// `BLUE_LAWS` nor `BLUE_PROPERTY_SEED`.
fn generated_laws(forms: &[tatara_lisp::Spanned]) -> Result<Vec<tatara_lisp::Spanned>, RunError> {
    use blue_lang_check::{laws, properties};
    if !laws::has_laws(forms) {
        return Ok(Vec::new());
    }
    let backend = match laws::Setting::configured().map_err(RunError::Parse)? {
        laws::Setting::Off => return Ok(Vec::new()),
        laws::Setting::On(b) => b,
    };
    let seed = match properties::Setting::configured().map_err(RunError::Parse)? {
        properties::Setting::Off => None,
        properties::Setting::Seed(s) => Some(s),
    };
    Ok(laws::laws(forms, backend, seed))
}

/// The start of `span` widened over the comment lines directly above it:
/// the text that travels with a top-level form when it moves.
fn with_leading_comments(text: &str, span: tatara_lisp::Span) -> tatara_lisp::Span {
    let mut start = span.start;
    loop {
        let head = &text[..start];
        let line_start = head.trim_end_matches(' ').len();
        if line_start == 0 || !head[..line_start].ends_with('\n') {
            break;
        }
        let before = &head[..line_start - 1];
        let prev = before.rfind('\n').map_or(0, |i| i + 1);
        if before[prev..].trim_start().starts_with('#') {
            start = prev;
        } else {
            break;
        }
    }
    tatara_lisp::Span::new(start, span.end)
}

/// A B0015 reorder rewritten from the file's own text: each slot takes the
/// `use` that sorts there exactly as written, its comments with it, so a
/// multi-line `use` moves, and a waiver stays on the form it names.
fn reorder_as_written(
    fix: &blue_lang_check::Fix,
    text: &str,
    uses: &[(String, tatara_lisp::Span)],
) -> blue_lang_check::Fix {
    let whole = |package: &str| {
        uses.iter()
            .find(|(p, _)| p == package)
            .map(|(_, s)| with_leading_comments(text, *s))
    };
    let package_of = |rendered: &str| {
        rendered
            .strip_prefix("use(\"")
            .and_then(|r| r.split('"').next())
            .map(str::to_string)
    };
    let moves_a_use = fix
        .edits
        .iter()
        .any(|e| package_of(&e.original) != package_of(&e.replacement));
    if !moves_a_use {
        return fix.clone();
    }
    let edits: Option<Vec<blue_lang_check::Edit>> = fix
        .edits
        .iter()
        .map(|e| {
            let slot = whole(&package_of(&e.original)?)?;
            let target = whole(&package_of(&e.replacement)?)?;
            Some(blue_lang_check::Edit {
                home: blue_lang_check::Home::Source,
                span: slot,
                original: text.get(slot.start..slot.end)?.to_string(),
                replacement: text.get(target.start..target.end)?.to_string(),
            })
        })
        .collect();
    edits.map_or_else(
        || fix.clone(),
        |edits| blue_lang_check::Fix {
            edits,
            ..fix.clone()
        },
    )
}

/// **The check stage**: every rule in `blue_lang_check::RULES`, over a
/// resolved program, with waivers applied.
///
/// One function, called by every door — `run`, the hosted loader, `blue test`
/// and `blue check` — so a rule added to the registry is enforced by all of
/// them at once. That is what makes an architecture rule a pipeline error
/// rather than an optional report: there is no door that skips it.
///
/// Warnings (unused bindings, unused waivers) are reported for the ENTRY
/// file only; an imported package's warnings belong to its author. Errors
/// are reported for every file, because an imported package with one is
/// broken for its importer.
pub(crate) fn check_stage(
    program: &crate::uses::ResolvedProgram,
    builtins: &NameTable,
    with_tests: bool,
) -> (blue_lang_check::Outcome, NameTable, Option<Cached>) {
    let cache = crate::check_cache::installed();
    let checked = check_stage_in(program, builtins, with_tests, cache.as_ref());
    if let Some(cache) = &cache {
        cache.flush();
    }
    checked
}

#[derive(Clone)]
pub(crate) struct Cached {
    lowered: Vec<tatara_lisp::Spanned>,
    resolved: blue_lang_check::names::Resolved,
    forms: Vec<CachedForm>,
}

#[derive(Clone, Copy)]
struct CachedForm {
    identity: [u8; 32],
    resolve: [u8; 32],
    bucket: crate::def_hash::DefHash,
}

thread_local! {
    static LOWERINGS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[must_use]
pub fn lowerings() -> usize {
    LOWERINGS.with(std::cell::Cell::get)
}

fn check_stage_in(
    program: &crate::uses::ResolvedProgram,
    builtins: &NameTable,
    with_tests: bool,
    cache: Option<&crate::check_cache::CheckCache<'_>>,
) -> (blue_lang_check::Outcome, NameTable, Option<Cached>) {
    let (outcome, table, cached, _) = check_stage_lowered(program, builtins, with_tests, cache);
    (outcome, table, cached)
}

fn check_stage_lowered(
    program: &crate::uses::ResolvedProgram,
    builtins: &NameTable,
    with_tests: bool,
    cache: Option<&crate::check_cache::CheckCache<'_>>,
) -> (
    blue_lang_check::Outcome,
    NameTable,
    Option<Cached>,
    Option<Vec<tatara_lisp::Spanned>>,
) {
    use crate::check_cache::{digest, Pass};
    use crate::uses::ResolvedProgram;
    let forms = program.forms();
    let is_entry = |i: usize| program.owner_of(i) == Some(ResolvedProgram::ENTRY);

    // Rules B0003–B0005: the typing ladder.
    let mut outcome = blue_lang_check::check_program_with(
        forms,
        &|a, b| program.owner_of(a) == program.owner_of(b),
        &|i| {
            program
                .owner_of(i)
                .and_then(|id| program.file(id))
                .and_then(|f| f.package.clone())
        },
    );
    outcome
        .diagnostics
        .extend(data_law_diagnostics(program, &is_entry));

    // Rules B0001–B0002: names. The program's own scopes come first (the
    // entry file, then each bidama in import order), then the interpreter's.
    let table = program_names(program, builtins);
    let whole = |i: usize| with_tests && is_entry(i);
    let cached = cache.and_then(|cache| {
        let fingerprint = digest(&[table
            .fingerprint(&|i| forms.get(i).map(|f| f.span.start))
            .as_bytes()]);
        let keys = resolve_keys(cache, program, forms, &fingerprint);
        let (lowered, resolved) =
            lower_in(program, &table, true, Some((cache, &fingerprint, &keys)));
        let resolved = resolved?;
        let hashes = crate::def_hash::hash_program(&lowered);
        let forms = keys
            .iter()
            .enumerate()
            .map(|(i, (resolve, bucket))| {
                let identity = hashes.at(i).map_or_else(
                    || {
                        digest(&[lowered
                            .get(i)
                            .map(|f| f.to_sexp().to_string())
                            .unwrap_or_default()
                            .as_bytes()])
                    },
                    |d| d.hash.0,
                );
                CachedForm {
                    identity,
                    resolve: *resolve,
                    bucket: *bucket,
                }
            })
            .collect();
        Some(Cached {
            lowered,
            resolved,
            forms,
        })
    });
    let (names, resolved) = match (cache, &cached) {
        (Some(cache), Some(c)) => {
            let keys = c
                .forms
                .iter()
                .enumerate()
                .map(|(i, f)| {
                    let key = cache.key(
                        Pass::Names,
                        &[
                            &f.resolve,
                            &f.identity,
                            &[u8::from(is_entry(i)), u8::from(whole(i))],
                        ],
                    );
                    (key, f.bucket)
                })
                .collect();
            let mut memo = crate::check_cache::FormMemo {
                cache,
                pass: Pass::Names,
                keys,
            };
            blue_lang_check::names::check_names_whole_with(
                forms,
                &table,
                &|i| namespace_of(program, i),
                &is_entry,
                &whole,
                Some(&mut memo),
            )
        }
        _ => blue_lang_check::names::check_names_whole(
            forms,
            &table,
            &|i| namespace_of(program, i),
            &is_entry,
            &whole,
        ),
    };
    let stored = program
        .file(ResolvedProgram::ENTRY)
        .is_some_and(|f| f.path.is_some());
    outcome.diagnostics.extend(names);
    outcome
        .diagnostics
        .extend(blue_lang_check::form_rules::returns(forms, &is_entry));
    outcome.stats.names_resolved = resolved;
    if stored {
        let script = program
            .file(ResolvedProgram::ENTRY)
            .is_some_and(|f| f.package.is_none());
        let found = blue_lang_check::form_rules::check(forms, &is_entry, script);
        let silenced: Vec<tatara_lisp::Span> = found
            .iter()
            .filter(|d| d.code == blue_lang_check::Code::B0038)
            .map(|d| d.span)
            .collect();
        outcome
            .diagnostics
            .retain(|d| !(d.code == blue_lang_check::Code::B0002 && silenced.contains(&d.span)));
        outcome.diagnostics.extend(found);
    }
    if let Some(file) = program.file(ResolvedProgram::ENTRY) {
        outcome
            .diagnostics
            .extend(blue_lang_check::rebind::captured(
                forms, &is_entry, &file.text,
            ));
    }
    outcome
        .diagnostics
        .extend(blue_lang_check::contracts::check(
            forms,
            &table,
            &|i| namespace_of(program, i),
            &is_entry,
            &|i| {
                program
                    .owner_of(i)
                    .and_then(|f| program.file(f))
                    .map(|f| f.text.as_str())
            },
            crate::docs::signatures(),
        ));

    let fresh = std::cell::OnceCell::new();
    let resolution = || match &cached {
        Some(c) => &c.resolved,
        None => fresh.get_or_init(|| {
            blue_lang_check::names::resolve_program(forms, &table, &|i| namespace_of(program, i))
        }),
    };
    if forms.iter().any(|f| {
        blue_lang_syntax::record::record_parts(f).is_some()
            || blue_lang_syntax::union::declared(f).is_some()
    }) {
        let tree = resolution().resolved_tree(forms, blue_lang_check::names::Rule::Namespaced);
        outcome
            .diagnostics
            .extend(blue_lang_check::records::check(&tree));
        outcome
            .diagnostics
            .extend(blue_lang_check::unions::check(&tree));
    }
    outcome.diagnostics.extend(doc_diagnostics(program));
    if with_tests {
        outcome
            .diagnostics
            .extend(point_diagnostics(program, &resolution));
        outcome
            .diagnostics
            .extend(declared_capabilities(forms, &is_entry));
        outcome
            .diagnostics
            .extend(blue_lang_check::points::project_points(
                forms,
                &is_entry,
                &project_points_of(program.roles()),
            ));
        outcome
            .diagnostics
            .extend(blue_lang_check::points::unstaged_gates(
                forms,
                &is_entry,
                &program
                    .roles()
                    .iter()
                    .filter_map(|r| match r {
                        crate::uses::Role::Gate(n, None) => Some(n.clone()),
                        _ => None,
                    })
                    .collect::<Vec<_>>(),
            ));
        outcome
            .diagnostics
            .extend(blue_lang_check::points::undeclared_access(
                forms,
                &is_entry,
                &program
                    .roles()
                    .iter()
                    .filter_map(|r| match r {
                        crate::uses::Role::ServiceWithoutAccess(n) => Some(n.clone()),
                        _ => None,
                    })
                    .collect::<Vec<_>>(),
            ));
    }
    outcome
        .diagnostics
        .extend(blue_lang_check::form_rules::evaluator_names(
            forms, &is_entry, &table,
        ));

    // Waivers, per file: B0007 for a malformed one, B0008 for one that
    // suppresses nothing.
    let mut waivers = Vec::new();
    for file in program.files() {
        let spans: Vec<(usize, tatara_lisp::Span)> = forms
            .iter()
            .enumerate()
            .filter(|(i, _)| program.owner_of(*i) == Some(file.id))
            .map(|(i, f)| (i, f.span))
            .collect();
        let (found, malformed) = blue_lang_check::waiver::collect(&file.text, &spans);
        waivers.extend(found);
        outcome.diagnostics.extend(malformed);
    }
    for d in outcome
        .diagnostics
        .iter_mut()
        .filter(|d| d.code == blue_lang_check::Code::B0015)
    {
        let owner = program.owner_of(d.top_level);
        let Some(file) = program.files().iter().find(|f| Some(f.id) == owner) else {
            continue;
        };
        let uses: Vec<(String, tatara_lisp::Span)> = (0..forms.len())
            .filter(|i| program.owner_of(*i) == owner)
            .filter_map(|i| {
                let imports = blue_lang_syntax::scope::use_targets(&forms[i])?;
                let [one] = imports.as_slice() else {
                    return None;
                };
                Some((one.package.clone(), forms[i].span))
            })
            .collect();
        for fix in &mut d.fixes {
            *fix = reorder_as_written(fix, &file.text, &uses);
        }
    }
    for d in &mut outcome.diagnostics {
        let owner = program.owner_of(d.top_level);
        let Some(file) = program.files().iter().find(|f| Some(f.id) == owner) else {
            continue;
        };
        for e in d.fixes.iter_mut().flat_map(|f| f.edits.iter_mut()) {
            if e.original.is_empty() && e.span.start < e.span.end {
                if let Some(text) = file.text.get(e.span.start..e.span.end) {
                    e.original = text.to_string();
                }
            }
        }
    }
    if outcome.ok() && entry_is_restricted(program) {
        let lowered = match &cached {
            Some(c) => std::borrow::Cow::Borrowed(c.lowered.as_slice()),
            None => std::borrow::Cow::Owned(lower(program, &table)),
        };
        outcome
            .diagnostics
            .extend(colour_diagnostics(program, &lowered));
    }
    let (reuse_waivers, waivers): (Vec<_>, Vec<_>) = waivers
        .into_iter()
        .partition(|w| w.code == blue_lang_check::Code::B0070);
    let (mut obligation_waivers, waivers): (Vec<_>, Vec<_>) = waivers
        .into_iter()
        .partition(|w| blue_lang_check::obligations::of_code(w.code).is_some());
    outcome.waived = blue_lang_check::waiver::apply(&mut outcome.diagnostics, waivers, &is_entry);
    let points_found = with_tests
        && (!program.roles().is_empty()
            || program
                .file(ResolvedProgram::ENTRY)
                .is_some_and(|f| f.package.is_some()));
    if points_found {
        let refused = blue_lang_check::relations::refuse_exclusive_waivers(&mut obligation_waivers);
        outcome
            .diagnostics
            .extend(refused.into_iter().filter(|d| is_entry(d.top_level)));
        outcome.waived.extend(blue_lang_check::waiver::apply(
            &mut outcome.diagnostics,
            obligation_waivers,
            &is_entry,
        ));
        blue_lang_check::relations::annotate(&mut outcome.diagnostics);
    }
    let mut lowered = None;
    if with_tests && outcome.ok() {
        let own = match &cached {
            Some(_) => None,
            None => Some(lower(program, &table)),
        };
        outcome.diagnostics.extend(reimplemented_words_in(
            program,
            &table,
            cached
                .as_ref()
                .map(|c| c.lowered.as_slice())
                .or(own.as_deref()),
        ));
        lowered = own;
        outcome.waived.extend(blue_lang_check::waiver::apply(
            &mut outcome.diagnostics,
            reuse_waivers,
            &is_entry,
        ));
    }
    if !stored {
        outcome.diagnostics.retain(|d| {
            !matches!(
                d.code,
                blue_lang_check::Code::B0023
                    | blue_lang_check::Code::B0036
                    | blue_lang_check::Code::B0037
                    | blue_lang_check::Code::B0067
                    | blue_lang_check::Code::B0061
                    | blue_lang_check::Code::B0062
                    | blue_lang_check::Code::B0063
                    | blue_lang_check::Code::B0072
            )
        });
    }
    let judge = blue_lang_check::evolution::FormJudge::from_env().unwrap_or_default();
    outcome
        .diagnostics
        .retain(|d| judge.reports(d.code, is_entry(d.top_level)));
    // A rule whose census has not reached zero is computed, and counted, but
    // not enforced: its findings move to `census` (see `RULES`' `ratchet`).
    let (enforced, census): (Vec<_>, Vec<_>) = std::mem::take(&mut outcome.diagnostics)
        .into_iter()
        .partition(|d| d.code.rule().active());
    outcome.diagnostics = enforced;
    outcome.census = census;
    outcome
        .diagnostics
        .sort_by_key(|d| (d.top_level, d.span.start, d.code));
    (outcome, table, cached, lowered)
}

/// Whether `form` defines a function with no parameters, whose bare name is a
/// call.
fn nullary(form: &tatara_lisp::Spanned) -> bool {
    form.as_list()
        .and_then(|items| items.get(1))
        .and_then(tatara_lisp::Spanned::as_list)
        .is_some_and(|signature| signature.len() == 1)
}

fn entry_is_restricted(program: &crate::uses::ResolvedProgram) -> bool {
    let entry: Vec<tatara_lisp::Spanned> = program
        .forms()
        .iter()
        .enumerate()
        .filter(|(i, _)| program.owner_of(*i) == Some(crate::uses::ResolvedProgram::ENTRY))
        .map(|(_, f)| f.clone())
        .collect();
    crate::shift::rung_of(&entry) == Some(crate::shift::Rung::Restricted)
}

/// B0101 over a restricted entry file (A-colour of docs/ASYNC.md): each of its
/// definitions that can reach a suspension point and is not declared with
/// `suspends(f)`, with the chain to the word. `lowered` is what [`lower`]
/// returns for `program`.
fn colour_diagnostics(
    program: &crate::uses::ResolvedProgram,
    lowered: &[tatara_lisp::Spanned],
) -> Vec<blue_lang_check::Diagnostic> {
    use blue_lang_check::{Code, Diagnostic};
    let erased = crate::erase::unfused(lowered);
    let hashes = crate::def_hash::hash_program(lowered);
    let declared = crate::reach::declared_suspending(&erased, &hashes);
    hashes
        .defs()
        .iter()
        .zip(crate::reach::suspension_reach(&erased, &hashes))
        .filter_map(|(d, chain)| {
            let chain = chain?;
            if declared.contains(&d.key)
                || program.owner_of(d.top_level) != Some(crate::uses::ResolvedProgram::ENTRY)
            {
                return None;
            }
            let form = program.forms().get(d.top_level)?;
            let at = form
                .as_list()
                .and_then(blue_lang_syntax::scope::defined_name_node)
                .map_or(form.span, |n| n.span);
            let name = crate::observe::display_key(&d.key);
            let via: Vec<String> = chain
                .iter()
                .map(|k| crate::observe::display_key(k))
                .collect();
            let declaration = if nullary(form) {
                format!("suspends(fn() {name} end)")
            } else {
                format!("suspends({name})")
            };
            let end = tatara_lisp::Span {
                start: form.span.end,
                end: form.span.end,
            };
            Some(
                Diagnostic::new(
                    Code::B0101,
                    format!("`{name}` can suspend: it reaches {}", via.join(" → ")),
                    at,
                )
                .at_top_level(d.top_level)
                .with_help(format!("declare it: `{declaration}` after the definition"))
                .with_fix(blue_lang_check::Fix {
                    then: blue_lang_check::Then::Nothing,
                    claim: blue_lang_check::Claim::Open,
                    message: format!("declare `{declaration}`"),
                    edits: vec![blue_lang_check::Edit {
                        home: blue_lang_check::Home::Source,
                        span: end,
                        original: String::new(),
                        replacement: format!("\n\n{declaration}"),
                    }],
                    applicability: blue_lang_check::Applicability::MachineApplicable,
                }),
            )
        })
        .collect()
}

fn entry_shapes_of(
    program: &crate::uses::ResolvedProgram,
    names: &NameTable,
) -> Vec<crate::def_hash::Shape> {
    crate::def_hash::computed_shape_hashes(&lower(program, names), &|i| {
        program.owner_of(i) == Some(crate::uses::ResolvedProgram::ENTRY)
    })
}

fn reimplemented_words(
    program: &crate::uses::ResolvedProgram,
    names: &NameTable,
) -> Vec<blue_lang_check::Diagnostic> {
    reimplemented_words_in(program, names, None)
}

fn reimplemented_words_in(
    program: &crate::uses::ResolvedProgram,
    names: &NameTable,
    lowered: Option<&[tatara_lisp::Spanned]>,
) -> Vec<blue_lang_check::Diagnostic> {
    use crate::word_shapes::{standing, Standing};
    use blue_lang_check::{shape::Near, Code, Diagnostic};
    let shapes = match lowered {
        Some(lowered) => crate::def_hash::computed_shape_hashes(lowered, &|i| {
            program.owner_of(i) == Some(crate::uses::ResolvedProgram::ENTRY)
        }),
        None => entry_shapes_of(program, names),
    };
    shapes
        .iter()
        .filter(|s| s.size >= Near::DEFAULT.min_size)
        .filter_map(|s| {
            let Standing::CopyOf { word, foundation } = standing(&s.hash, &s.key) else {
                return None;
            };
            let form = program.forms().get(s.top_level)?;
            let at = form
                .as_list()
                .and_then(blue_lang_syntax::scope::defined_name_node)
                .map_or(form.span, |n| n.span);
            let name = s.name();
            let d = Diagnostic::new(Code::B0070, format!("`{name}` is the shape of `{word}`"), at)
                .at_top_level(s.top_level);
            Some(if foundation {
                let (pkg, bare) = word.rsplit_once("::")?;
                let d = d.with_help(format!(
                    "use the word: `use(\"{pkg}\", [:{bare}])`; `blue check --fix` forwards `{name}` to it"
                ));
                match forwarding_fix(program, names, s.top_level, word) {
                    Some(fix) => d.with_fix(fix),
                    None => d,
                }
            } else {
                let (pkg, bare) = word.rsplit_once("::")?;
                d.with_help(format!(
                    "move down: `{word}` is a domain word; move the shape to a foundation bidama, then both use it; until then `use(\"{pkg}\", [:{bare}])`"
                ))
            })
        })
        .collect()
}

/// # Errors
///
/// A parse or import error, which leaves no program to measure.
pub fn word_copies(
    entry: Entry<'_>,
    loader: &dyn crate::uses::Loader,
) -> Result<Vec<blue_lang_check::Diagnostic>, RunError> {
    use crate::uses::ResolvedProgram;
    let program = parse_and_resolve(entry, loader, None)?;
    let host = match entry.path {
        Some(path) => crate::host_surface::near(path)
            .map_err(|e| RunError::Import(e.to_string()))?
            .map(|s| s.functions)
            .unwrap_or_default(),
        None => Vec::new(),
    };
    let builtins = builtin_names_with(&runtime(Inputs::new()), &host);
    let table = program_names(&program, &builtins);
    let mut found = reimplemented_words(&program, &table);
    if let Some(file) = program.file(ResolvedProgram::ENTRY) {
        let spans: Vec<(usize, tatara_lisp::Span)> = program
            .forms()
            .iter()
            .enumerate()
            .filter(|(i, _)| program.owner_of(*i) == Some(ResolvedProgram::ENTRY))
            .map(|(i, f)| (i, f.span))
            .collect();
        let (waivers, _) = blue_lang_check::waiver::collect(&file.text, &spans);
        let reuse = waivers
            .into_iter()
            .filter(|w| w.code == blue_lang_check::Code::B0070)
            .collect();
        blue_lang_check::waiver::apply(&mut found, reuse, &|_| false);
    }
    Ok(found)
}

fn forwarding_fix(
    program: &crate::uses::ResolvedProgram,
    names: &NameTable,
    top_level: usize,
    word: &str,
) -> Option<blue_lang_check::Fix> {
    let form = program.forms().get(top_level)?;
    let items = form.as_list()?;
    if items.first()?.as_symbol()? != "define" {
        return None;
    }
    let params: Vec<&str> = items
        .get(1)?
        .as_list()?
        .iter()
        .skip(1)
        .map(tatara_lisp::Spanned::as_symbol)
        .collect::<Option<_>>()?;
    if params
        .iter()
        .any(|p| p.starts_with('&') || p.ends_with('?') || *p == ".")
    {
        return None;
    }
    let (first, last) = (items.get(2)?, items.last()?);
    let span = tatara_lisp::Span {
        start: first.span.start,
        end: last.span.end,
    };
    let file = program.file(program.owner_of(top_level)?)?;
    let original = file.text.get(span.start..span.end)?.to_string();
    let replacement = if params.is_empty() {
        blue_lang_syntax::spell_level(word)
    } else {
        let word = blue_lang_syntax::spell_level(word);
        format!("{word}({})", params.join(", "))
    };
    let mut edits = vec![blue_lang_check::Edit {
        home: blue_lang_check::Home::Source,
        span,
        original,
        replacement,
    }];
    let (pkg, _) = word.split_once("::")?;
    let imports = names.imports_of(top_level);
    if !imports.is_some_and(|i| i.uses.contains(pkg)) {
        edits.push(blue_lang_check::names::use_insertion(
            imports,
            &format!("use(\"{pkg}\")"),
        ));
    }
    Some(blue_lang_check::Fix {
        then: blue_lang_check::Then::Nothing,
        claim: blue_lang_check::Claim::Open,
        message: format!("forward to `{word}`"),
        edits,
        applicability: blue_lang_check::Applicability::MachineApplicable,
    })
}

/// The documentation rules over the entry file: B0056–B0060 when it is a
/// bidama's, B0104 when it is a program that is kept. A file is judged at its
/// own check, as its form is; an importer is not answerable for a dependency's
/// documentation.
fn doc_diagnostics(program: &crate::uses::ResolvedProgram) -> Vec<blue_lang_check::Diagnostic> {
    use crate::uses::ResolvedProgram;
    let Some(file) = program.file(ResolvedProgram::ENTRY) else {
        return Vec::new();
    };
    if file.package.is_none() && !program.kept() {
        return Vec::new();
    }
    let forms: Vec<(usize, &tatara_lisp::Spanned)> = program
        .forms()
        .iter()
        .enumerate()
        .filter(|(i, f)| {
            program.owner_of(*i) == Some(ResolvedProgram::ENTRY)
                && !blue_lang_syntax::doc::is_doctest(f)
        })
        .collect();
    let Some(package) = file.package.as_deref() else {
        return blue_lang_check::doc_rules::check_program(
            &file.text,
            &forms,
            &blue_lang_check::doc_rules::Sources {
                meaning: &|_| None,
                names_line: &|_| None,
            },
        );
    };
    let graph = file.path.as_deref().map(crate::doc_sources::graph_meanings);
    let meaning = |name: &str| {
        graph
            .as_ref()
            .and_then(|g| g.get(&(package.to_string(), name.to_string())).cloned())
    };
    let names_line = |name: &str| crate::docs::doc_of(name).map(|d| d.doc.to_string());
    blue_lang_check::doc_rules::check_file(
        &file.text,
        &forms,
        package,
        &blue_lang_check::doc_rules::Sources {
            meaning: &meaning,
            names_line: &names_line,
        },
    )
}

/// The capability an integration point needs, for a host builtin outside the
/// ambient set: the filesystem, the environment and the clock are reached by
/// a unit test through a scratch directory, a set variable and `now` passed
/// in, so naming them makes no point.
#[must_use]
pub fn point_capability(name: &str) -> Option<&'static str> {
    use blue_lang_waku::Capability;
    Capability::host_effects()
        .into_iter()
        .filter(|c| {
            !matches!(
                c,
                Capability::FileSystem | Capability::Environment | Capability::Clock
            )
        })
        .find(|c| c.grants(name))
        .map(Capability::label)
}

/// B0083 and B0084 over the entry file, when it is a bidama's: an
/// integration point with no test of its kind in its own file.
fn point_diagnostics<'r>(
    program: &crate::uses::ResolvedProgram,
    resolution: &dyn Fn() -> &'r blue_lang_check::names::Resolved,
) -> Vec<blue_lang_check::Diagnostic> {
    use crate::uses::ResolvedProgram;
    let Some(package) = program
        .file(ResolvedProgram::ENTRY)
        .and_then(|f| f.package.clone())
    else {
        return Vec::new();
    };
    let forms = program.forms();
    let resolved = resolution();
    let p = blue_lang_check::points::Program {
        forms,
        references: &resolved.references,
        is_entry: &|i| {
            program.owner_of(i) == Some(ResolvedProgram::ENTRY)
                && !blue_lang_syntax::doc::is_doctest(&forms[i])
        },
        namespace_of: &|i| namespace_of(program, i),
        point_capability: &point_capability,
    };
    let mut out = blue_lang_check::points::check(&p);
    out.extend(blue_lang_check::points::strength(&p));
    out.extend(blue_lang_check::points::reach(&p));
    out.extend(blue_lang_check::points::sliced_assertions(&p));
    out.extend(blue_lang_check::points::variants(&p));
    out.extend(blue_lang_check::points::optional_shapes(&p));
    out.extend(blue_lang_check::points::flags(&p));
    out.extend(blue_lang_check::points::fakes(&p));
    out.extend(blue_lang_check::points::environment(&p, &package));
    out
}

/// The points a file's project roles make, each with the test kind it owes
/// and the code that refuses it.
fn project_points_of(roles: &[crate::uses::Role]) -> Vec<blue_lang_check::points::ProjectPoint> {
    use crate::uses::Role;
    use blue_lang_check::points::ProjectPoint;
    use blue_lang_check::Code;
    roles
        .iter()
        .filter_map(|r| match r {
            Role::Generator(n) => Some(ProjectPoint {
                what: format!("the program of generate(\"{n}\", …)"),
                kind: "rendering",
                code: Code::B0085,
            }),
            Role::Service(n) => Some(ProjectPoint {
                what: format!("the program of service(\"{n}\", …)"),
                kind: "e2e",
                code: Code::B0086,
            }),
            Role::Binding(n, b) => Some(ProjectPoint {
                what: format!("the program of service(\"{n}\", …), which binds a {b}"),
                kind: "contract",
                code: Code::B0087,
            }),
            Role::Gate(..) | Role::ServiceWithoutAccess(_) => None,
        })
        .collect()
}

/// B0069 for every capability a test's `allow:` names that is not a host
/// capability blue knows.
fn declared_capabilities(
    forms: &[tatara_lisp::Spanned],
    is_entry: &dyn Fn(usize) -> bool,
) -> Vec<blue_lang_check::Diagnostic> {
    let mut out = Vec::new();
    for (i, form) in forms.iter().enumerate().filter(|(i, _)| is_entry(*i)) {
        let Some(meta) = blue_lang_syntax::test_parts(form)
            .and_then(|p| p.meta)
            .and_then(blue_lang_syntax::test_meta)
        else {
            continue;
        };
        for (word, span) in meta.allow {
            if blue_lang_waku::Capability::host_named(word).is_none() {
                out.push(
                    blue_lang_check::Diagnostic::new(
                        blue_lang_check::Code::B0069,
                        format!("`:{word}` is not a host capability"),
                        span,
                    )
                    .at_top_level(i)
                    .with_help(format!(
                        "a test allows host capabilities by their labels, in snake case: {}",
                        blue_lang_waku::Capability::HOST_SPELLINGS
                            .iter()
                            .map(|l| format!(":{l}"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )),
                );
            }
        }
    }
    out
}

fn data_law_diagnostics(
    program: &crate::uses::ResolvedProgram,
    is_entry: &dyn Fn(usize) -> bool,
) -> Vec<blue_lang_check::Diagnostic> {
    use blue_lang_check::data_laws;
    let forms = program.forms();
    let fragments = data_laws::Fragments::collect(forms);
    let frontend = program.frontend();
    let mut out = Vec::new();
    let schema = match frontend.and_then(|f| f.table.as_ref()) {
        Some((label, text)) => match data_laws::Schema::read(text) {
            Ok(s) => Some(s),
            Err(why) => {
                if let Some((i, first)) = forms.iter().enumerate().find(|(i, _)| is_entry(*i)) {
                    out.push(
                        blue_lang_check::Diagnostic::new(
                            blue_lang_check::Code::B0050,
                            format!("the generated schema table {label} does not read: {why}"),
                            first.span,
                        )
                        .at_top_level(i)
                        .with_help("regenerate it: `nix run .#regen`"),
                    );
                }
                None
            }
        },
        None => None,
    };
    if fragments.is_empty() && schema.is_none() && !frontend.is_some_and(|f| f.view) {
        return out;
    }
    out.extend(data_laws::check(
        forms,
        &data_laws::Context {
            fragments: &fragments,
            schema: schema.as_ref(),
            is_entry,
            view: frontend.is_some_and(|f| f.view),
        },
    ));
    out
}

/// The whole name table the check stage resolves against: the program's
/// own scopes (each file and bidama, by namespace) followed by `builtins`.
///
/// **A top-level call to a builtin macro can define names**: `defflow(slug,
/// trim, downcase)` expands to `(define slug …)`, and nothing in the source
/// spells `define`. Such a call is expanded here, on a hostless fork, and what
/// its expansion defines is bound in the calling file's namespace. Only
/// BUILTIN macros are expanded: their bodies are the runtime's own
/// templates. A program's own `defmacro` is not run at check time — checking a
/// file (and an editor checking on every keystroke) must not execute the code
/// it checks — so names a program macro generates are not seen: gap G3, the
/// row `macros.generated_names_are_seen`. Measured 2026-11-25 at b003734f: the
/// tree's programs hold 3 top-level `defmacro` forms (`examples/08_tatara_forms.b`,
/// `spec/macros.b`) and bidamas hold none, and none of the 3 generates a name.
#[must_use]
pub fn program_names(program: &crate::uses::ResolvedProgram, builtins: &NameTable) -> NameTable {
    use blue_lang_check::Binding;
    let mut table = NameTable::new();
    table.add_program(program.forms(), |i| namespace_of(program, i));
    let builtin_macro = |head: &str| {
        builtins
            .scopes()
            .iter()
            .any(|s| s.namespace == Namespace::Macro && s.get(head).is_some())
    };
    let mut expander: Option<tatara_lisp_eval::Interpreter<()>> = None;
    for (i, form) in program.forms().iter().enumerate() {
        let Some(head) = form
            .as_list()
            .and_then(|items| items.first())
            .and_then(tatara_lisp::Spanned::as_symbol)
        else {
            continue;
        };
        if !builtin_macro(head) {
            continue;
        }
        let interp = expander.get_or_insert_with(crate::interpreter_hostless);
        // A failed expansion defines nothing here; the evaluator will report
        // it, with its position, when the form runs.
        let Ok(expanded) = interp.fully_expand(form, &mut ()) else {
            continue;
        };
        let nullary = blue_lang_syntax::scope::nullary_definition(&expanded);
        for (name, span, kind) in blue_lang_check::names::definitions_of(&expanded) {
            table.define(
                namespace_of(program, i),
                Binding {
                    nullary: nullary == Some(name.as_str()),
                    name,
                    kind,
                    span: Some(span),
                    top_level: Some(i),
                },
            );
        }
    }
    for scope in builtins.scopes() {
        table.push(scope.clone());
    }
    table.spell_bare_like(builtins);
    let form_file: Vec<usize> = (0..program.forms().len())
        .map(|i| program.owner_of(i).map_or(usize::MAX, |f| f.index()))
        .collect();
    let mut imports: std::collections::BTreeMap<usize, blue_lang_check::names::FileImports> =
        std::collections::BTreeMap::new();
    for (file, import) in program.imports() {
        let entry = imports.entry(file.index()).or_default();
        entry.add(&import.package, import.names.iter().map(|(n, _)| n.clone()));
        if let Some(alias) = &import.alias {
            entry
                .aliases
                .entry(alias.clone())
                .or_insert_with(|| import.package.clone());
        }
        let at = import.span.start;
        entry.use_at = Some(entry.use_at.map_or(at, |a| a.min(at)));
    }
    let entry = crate::uses::ResolvedProgram::ENTRY;
    if !imports.contains_key(&entry.index()) {
        let head = program.file(entry);
        if let Some(at) = head.and_then(|f| blue_lang_syntax::doc::head_end(&f.text)) {
            imports.entry(entry.index()).or_default().head_end = Some(at);
        }
    }
    // A moved bidama's old name qualifies what it loaded: `bpf::x` after
    // `use("bpf")` is `kaaneru::bpf::x` while the bridge stands (B0074).
    for b in program.bridged() {
        if let Some((file, _)) = program.imports().get(b.import) {
            imports
                .entry(file.index())
                .or_default()
                .aliases
                .entry(b.moved.old.clone())
                .or_insert_with(|| b.moved.new.clone());
        }
    }
    // A FACADE — a bidama that defines nothing and `use`s others (zenbu) —
    // exists so a consumer can depend on "everything": `use("zenbu")` makes
    // every member's QUALIFIER reachable (`suugaku::toukei::median`), never a bare
    // name. Followed to a fixpoint, so a facade of facades works too.
    let facade_uses =
        |pkg: &str,
         imports: &std::collections::BTreeMap<usize, blue_lang_check::names::FileImports>| {
            let defines = table.bidama(pkg).is_some_and(|s| !s.is_empty());
            if defines {
                return std::collections::BTreeSet::new();
            }
            program
                .files()
                .iter()
                .filter(|f| f.package.as_deref() == Some(pkg))
                .filter_map(|f| imports.get(&f.id.index()))
                .flat_map(|i| i.uses.iter().cloned())
                .collect::<std::collections::BTreeSet<String>>()
        };
    loop {
        let mut grew = false;
        let files: Vec<usize> = imports.keys().copied().collect();
        for f in files {
            let used: Vec<String> = imports[&f].uses.iter().cloned().collect();
            for p in used {
                for member in facade_uses(&p, &imports) {
                    if let Some(i) = imports.get_mut(&f) {
                        if i.uses.insert(member.clone()) {
                            i.via.insert(member, p.clone());
                            grew = true;
                        }
                    }
                }
            }
        }
        if !grew {
            break;
        }
    }
    let mut pkg_uses: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> =
        std::collections::BTreeMap::new();
    for (file, import) in program.imports() {
        if let Some(p) = program.file(*file).and_then(|f| f.package.clone()) {
            pkg_uses
                .entry(p)
                .or_default()
                .insert(import.package.clone());
        }
    }
    table.attach_levels(
        program
            .files()
            .iter()
            .filter_map(|f| f.package.clone())
            .collect(),
    );
    table.attach_files(form_file, imports);
    table.attach_package_uses(pkg_uses);
    table.attach_needs(program.needs().clone());
    table.attach_bridges(package_bridges(program));
    // Where each file lives and which distribution each bidama ships in: a
    // bridge reference (B0021) is an error inside the bidama's own
    // distribution and a warning outside it.
    let canonical = |p: &std::path::Path| {
        std::fs::canonicalize(p)
            .unwrap_or_else(|_| p.to_path_buf())
            .display()
            .to_string()
    };
    let mut file_paths = std::collections::BTreeMap::new();
    let mut pkg_roots = std::collections::BTreeMap::new();
    for f in program.files() {
        if let Some(path) = &f.path {
            file_paths.insert(f.id.index(), canonical(path));
            let depth = f
                .package
                .as_deref()
                .map_or(1, |p| p.split(blue_lang_syntax::QUALIFIER).count());
            if let (Some(pkg), Some(root), true) =
                (&f.package, path.ancestors().nth(depth + 1), path.exists())
            {
                pkg_roots
                    .entry(pkg.clone())
                    .or_insert_with(|| canonical(root));
            }
        }
    }
    table.attach_paths(file_paths, pkg_roots);
    let versions = program.versions().clone();
    table.apply_legacy(program.forms(), &|i| namespace_of(program, i), &|p| {
        versions.get(p).cloned()
    });
    table
}

/// Each import the resolver loaded through a moved bidama's bridge, at the
/// `use` form that wrote it.
fn package_bridges(
    program: &crate::uses::ResolvedProgram,
) -> Vec<blue_lang_check::names::PackageBridge> {
    program
        .bridged()
        .iter()
        .filter_map(|b| {
            let (file, import) = program.imports().get(b.import)?;
            let top_level = (0..program.forms().len()).find(|i| {
                program.owner_of(*i) == Some(*file) && program.forms()[*i].span == import.span
            })?;
            Some(blue_lang_check::names::PackageBridge {
                top_level,
                written: b.written.clone(),
                to: import.package.clone(),
                old: b.moved.old.clone(),
                new: b.moved.new.clone(),
                since: b.moved.since.clone(),
                open: blue_lang_check::names::bridge_open(
                    &b.moved.since,
                    b.moved.version.as_deref(),
                ),
            })
        })
        .collect()
}

/// The forms the evaluator runs, from a checked program: every `use`
/// declaration inert (`nil`, so each index still names its top-level form)
/// and every name at the key it runs under — the RESOLVED tree under
/// per-bidama namespaces (`blue_lang_check::names::Resolved::resolved_tree`).
///
/// A definition runs as `retsu/first` (a script's as `%root/f`), a
/// reference to it as the same key, and a builtin as its bare name. Keys
/// cannot collide across namespaces, so a bidama's `first` no longer
/// replaces the builtin for anyone who did not import it, and an importer's
/// `helper` no longer replaces a bidama's own: the runtime binds exactly what
/// the check stage resolved.
#[must_use]
pub fn lower(
    program: &crate::uses::ResolvedProgram,
    names: &NameTable,
) -> Vec<tatara_lisp::Spanned> {
    lower_with(program, names, true)
}

#[must_use]
pub fn lower_with(
    program: &crate::uses::ResolvedProgram,
    names: &NameTable,
    simplify_chains: bool,
) -> Vec<tatara_lisp::Spanned> {
    lower_in(program, names, simplify_chains, None).0
}

type FormKeys = Vec<([u8; 32], crate::def_hash::DefHash)>;

fn resolve_keys(
    cache: &crate::check_cache::CheckCache<'_>,
    program: &crate::uses::ResolvedProgram,
    forms: &[tatara_lisp::Spanned],
    fingerprint: &[u8; 32],
) -> FormKeys {
    use crate::check_cache::{tree_digest, Pass};
    let mut placed: std::collections::HashMap<Option<crate::uses::FileId>, usize> =
        std::collections::HashMap::new();
    let mut buckets: std::collections::HashMap<
        (Option<crate::uses::FileId>, usize),
        crate::def_hash::DefHash,
    > = std::collections::HashMap::new();
    forms
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let owner = program.owner_of(i);
            let at = placed.entry(owner).or_insert(0);
            let shard = *at / SHARD;
            *at += 1;
            let bucket = *buckets.entry((owner, shard)).or_insert_with(|| {
                let file = owner.and_then(|id| program.file(id));
                let label = file.map_or_else(String::new, bucket_label);
                bucket_of(fingerprint, &label, shard)
            });
            let ns = format!("{:?}", namespace_of(program, i));
            let key = cache.key(
                Pass::Resolve,
                &[
                    fingerprint,
                    ns.as_bytes(),
                    &(i as u64).to_le_bytes(),
                    &tree_digest(f),
                ],
            );
            (key, bucket)
        })
        .collect()
}

const SHARD: usize = 2048;

fn bucket_of(fingerprint: &[u8; 32], label: &str, shard: usize) -> crate::def_hash::DefHash {
    use crate::check_cache::digest;
    if shard == 0 {
        return crate::def_hash::DefHash(digest(&[b"bucket", fingerprint, label.as_bytes()]));
    }
    crate::def_hash::DefHash(digest(&[
        b"bucket",
        fingerprint,
        label.as_bytes(),
        &(shard as u64).to_le_bytes(),
    ]))
}

fn bucket_label(f: &crate::uses::SourceFile) -> String {
    match (&f.package, &f.path) {
        (Some(package), Some(path)) => format!(
            "{package}/{}",
            path.file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        ),
        (Some(package), None) => package.clone(),
        (None, Some(path)) => path.display().to_string(),
        (None, None) => String::new(),
    }
}

fn resolve_in(
    program: &crate::uses::ResolvedProgram,
    forms: &[tatara_lisp::Spanned],
    names: &NameTable,
    cache: Option<(&crate::check_cache::CheckCache<'_>, FormKeys)>,
) -> blue_lang_check::names::Resolved {
    let ns = |i| namespace_of(program, i);
    match cache {
        Some((cache, keys)) => {
            let mut memo = crate::check_cache::FormMemo {
                cache,
                pass: crate::check_cache::Pass::Resolve,
                keys,
            };
            blue_lang_check::names::resolve_program_with(forms, names, &ns, Some(&mut memo))
        }
        None => blue_lang_check::names::resolve_program(forms, names, &ns),
    }
}

fn lower_in(
    program: &crate::uses::ResolvedProgram,
    names: &NameTable,
    simplify_chains: bool,
    cache: Option<(&crate::check_cache::CheckCache<'_>, &[u8; 32], &FormKeys)>,
) -> (
    Vec<tatara_lisp::Spanned>,
    Option<blue_lang_check::names::Resolved>,
) {
    LOWERINGS.with(|n| n.set(n.get() + 1));
    let mut resolved = resolve_in(
        program,
        program.forms(),
        names,
        cache.map(|(c, _, keys)| (c, keys.clone())),
    );
    let simplified = if simplify_chains {
        chain_simplified(program.forms(), &resolved)
    } else {
        None
    };
    let first = cache.map(|_| resolved.clone());
    let forms: &[tatara_lisp::Spanned] = simplified.as_deref().unwrap_or(program.forms());
    if simplified.is_some() {
        resolved = resolve_in(
            program,
            forms,
            names,
            cache.map(|(c, fingerprint, _)| (c, resolve_keys(c, program, forms, fingerprint))),
        );
    }
    let lowered = resolved
        .resolved_tree(forms, blue_lang_check::names::Rule::Namespaced)
        .into_iter()
        .zip(forms)
        .enumerate()
        .map(|(i, (resolved, written))| {
            if blue_lang_syntax::scope::is_file_declaration(written) {
                tatara_lisp::Spanned::new(written.span, tatara_lisp::SpannedForm::Nil)
            } else {
                let file = program.owner_of(i).and_then(|id| program.file(id));
                match file {
                    Some(f) => locate_raises(&resolved, &raise_site(f)),
                    None => resolved,
                }
            }
        })
        .collect();
    (lowered, first)
}

fn chain_simplified(
    forms: &[tatara_lisp::Spanned],
    resolved: &blue_lang_check::names::Resolved,
) -> Option<Vec<tatara_lisp::Spanned>> {
    let respell: std::collections::HashMap<usize, blue_lang_check::respell::Respelling> = resolved
        .respellings
        .iter()
        .filter(|(_, r)| matches!(r.respell, blue_lang_check::respell::Respell::Chain(_)))
        .cloned()
        .collect();
    if respell.is_empty() {
        return None;
    }
    let bare = std::collections::HashSet::new();
    let canon = Canon {
        bare: &bare,
        respell: &respell,
    };
    Some(forms.iter().map(|f| canon.form(f)).collect())
}

fn raise_site(file: &crate::uses::SourceFile) -> impl Fn(tatara_lisp::Span) -> String + '_ {
    move |span| {
        let (line, _) =
            blue_lang_syntax::Span::line_col(&file.text, span.start.min(file.text.len()));
        let shown = file
            .path
            .as_ref()
            .map_or_else(|| "<source>".to_string(), |p| p.display().to_string());
        format!("{shown}:{line}")
    }
}

fn locate_raises(
    form: &tatara_lisp::Spanned,
    site: &dyn Fn(tatara_lisp::Span) -> String,
) -> tatara_lisp::Spanned {
    use tatara_lisp::{Atom, Spanned, SpannedForm};
    let inner = match &form.form {
        SpannedForm::List(items) => {
            let mut out: Vec<Spanned> = items.iter().map(|i| locate_raises(i, site)).collect();
            let raising = items.first().and_then(Spanned::as_symbol) == Some("raise")
                && (3..=4).contains(&items.len());
            if raising {
                out[0] = Spanned::new(
                    items[0].span,
                    SpannedForm::Atom(Atom::Symbol(crate::errors::RAISE_AT.to_string())),
                );
                out.insert(
                    1,
                    Spanned::new(items[0].span, SpannedForm::Atom(Atom::Str(site(form.span)))),
                );
            }
            SpannedForm::List(out)
        }
        SpannedForm::Quote(_) | SpannedForm::Quasiquote(_) => return form.clone(),
        other => other.clone(),
    };
    Spanned::new(form.span, inner)
}

/// The namespace top-level form `i` of `program` defines into.
#[must_use]
pub fn namespace_of(program: &crate::uses::ResolvedProgram, i: usize) -> Namespace {
    let file = program.owner_of(i).and_then(|id| program.file(id));
    match file {
        Some(f) => match &f.package {
            Some(p) => Namespace::Bidama(p.clone()),
            None => Namespace::File(
                f.path
                    .as_ref()
                    .map_or_else(|| "<anonymous>".to_string(), |p| p.display().to_string()),
            ),
        },
        None => Namespace::File("<unknown file>".to_string()),
    }
}

/// Names only the test harness binds.
///
/// In scope for EVERY check, not only for test blocks. A bidama may carry a
/// test helper — a plain `def` that asserts, called only from its `test`
/// blocks (`heni`'s `hn_end_to_end` is one) — and every program importing that
/// bidama would otherwise be refused for a function it never calls. The
/// refusal would be scoped to the importer's whole program, not to the fault.
/// The cost, stated: an `assert` outside any test that `blue run` actually
/// reaches is caught at runtime (`blue-assert` is unbound there), not here.
///
/// `blue-lang-test` registers these on its own interpreter, and this crate
/// cannot depend on it (it depends on this one), so the list lives beside the
/// only name in it: the lowered `assert`, which `blue-lang-syntax` owns.
pub const HARNESS_NAMES: &[&str] = &[
    blue_lang_syntax::LOWERED_ASSERT,
    blue_lang_syntax::LOWERED_ASSERT_PANICS,
    blue_lang_syntax::LOWERED_TEST_META,
];

/// The check stage's builtin scopes, read off the interpreter that will run
/// the program: the test harness's names ([`HARNESS_NAMES`]), then its special
/// forms, its macros, and every value it binds — the last three in the order
/// the evaluator consults for a head.
///
/// Read from a live interpreter rather than a list, for the reason
/// `Interpreter::resolve_head` gives: a list is a second copy of the truth and
/// goes stale on the next installer that lands. An embedder's own
/// primitives are in scope here because the embedder installs them first.
#[must_use]
pub fn builtin_names<H: 'static>(interp: &tatara_lisp_eval::Interpreter<H>) -> NameTable {
    builtin_names_with(interp, &[])
}

/// The names blue itself binds, with no program loaded.
#[must_use]
pub fn standard_names() -> NameTable {
    builtin_names(&runtime(Inputs::new()))
}

/// The names bound in the file at `path` before its own: the builtins, and in a
/// Bluefile the manifest's words, which no other file may call.
fn entry_names_with<H: 'static>(
    path: Option<&std::path::Path>,
    interp: &tatara_lisp_eval::Interpreter<H>,
    host: &[crate::host_surface::HostName],
) -> NameTable {
    use blue_lang_check::{Binding, Scope, ScopeKind};
    let mut table = builtin_names_with(interp, host);
    if path.and_then(std::path::Path::file_name)
        != Some(std::ffi::OsStr::new(blue_lang_waku::MANIFEST_FILE))
    {
        return table;
    }
    let mut manifest = Scope::new(Namespace::Builtin);
    for name in blue_lang_waku::Capability::ManifestDeclaration.names() {
        manifest.bind(Binding {
            name: name.to_string(),
            kind: ScopeKind::Value,
            span: None,
            top_level: None,
            nullary: false,
        });
    }
    table.push(manifest);
    table
}

#[must_use]
pub fn builtin_names_with<H: 'static>(
    interp: &tatara_lisp_eval::Interpreter<H>,
    host: &[crate::host_surface::HostName],
) -> NameTable {
    use blue_lang_check::{Binding, Scope, ScopeKind};
    use tatara_lisp_eval::HeadBinding;
    let mut special = Scope::new(Namespace::SpecialForm);
    let mut macros = Scope::new(Namespace::Macro);
    let mut values = Scope::new(Namespace::Builtin);
    // `reserved_head_names` reads the ROOT frame only, so a name installed on
    // a fork (the input primitives, on every `run`) is invisible to it; those
    // are asked about by name instead, which `resolve_head` answers through
    // every frame.
    let mut names: Vec<std::sync::Arc<str>> = interp.reserved_head_names().into_iter().collect();
    names.extend(
        crate::inputs::INPUT_PRIMITIVES
            .iter()
            .filter(|n| interp.resolve_head(n).is_some())
            .map(|n| std::sync::Arc::from(*n)),
    );
    for name in names {
        let (scope, kind) = match interp.resolve_head(&name) {
            Some(HeadBinding::SpecialForm) => (&mut special, ScopeKind::SpecialForm),
            Some(HeadBinding::Macro) => (&mut macros, ScopeKind::Macro),
            _ => (&mut values, ScopeKind::Value),
        };
        let nullary = kind == ScopeKind::Value
            && interp.lookup_global(&name).is_some_and(|v| {
                nullary_value(&v)
                    || (crate::docs::doc_of(&name).is_some_and(|d| d.signature == &*name)
                        && matches!(
                            v,
                            tatara_lisp_eval::Value::NativeFn(_)
                                | tatara_lisp_eval::Value::Closure(_)
                        ))
            });
        scope.bind(Binding {
            name: name.to_string(),
            kind,
            span: None,
            top_level: None,
            nullary,
        });
    }
    for h in host {
        values.bind(Binding {
            name: h.name.clone(),
            kind: ScopeKind::Value,
            span: None,
            top_level: None,
            nullary: h.nullary(),
        });
    }
    let mut table = NameTable::new();
    let mut harness = Scope::new(Namespace::Harness);
    for n in HARNESS_NAMES {
        harness.bind(Binding {
            name: (*n).to_string(),
            kind: ScopeKind::Value,
            span: None,
            top_level: None,
            nullary: false,
        });
    }
    table.push(harness);
    table.push(special);
    table.push(macros);
    table.push(values);
    table.spell_bare_only(
        crate::docs::NAMES
            .iter()
            .filter(|d| d.signature == d.name)
            .map(|d| d.name.to_string())
            .chain(host.iter().filter(|h| h.nullary()).map(|h| h.name.clone()))
            .collect(),
    );
    table
}

#[must_use]
pub fn nullary_value(value: &tatara_lisp_eval::Value) -> bool {
    match value {
        tatara_lisp_eval::Value::NativeFn(f) => {
            matches!(f.arity, tatara_lisp_eval::ffi::Arity::Exact(0))
        }
        tatara_lisp_eval::Value::Closure(c) => c.params.is_empty() && c.rest.is_none(),
        _ => false,
    }
}

/// A diagnostic as a person reads it: `file:line:col: error[B0001]: message`,
/// then an indented `help:` line when it has one, and a `fix:` line naming
/// the one command that applies blue's fixer for it.
#[must_use]
pub fn render(program: &crate::uses::ResolvedProgram, d: &blue_lang_check::Diagnostic) -> String {
    let head = d.to_string();
    let mut out = program.locate(d.top_level, d.span, &head).to_string();
    if let Some(help) = &d.help {
        out.push_str("\n  help: ");
        out.push_str(help);
    }
    let file = program
        .owner_of(d.top_level)
        .and_then(|id| program.file(id))
        .and_then(|f| f.path.as_ref());
    if let Some(cmd) =
        file.and_then(|p| blue_lang_check::evolution::fix_line(d, &p.display().to_string()))
    {
        out.push_str("\n  fix: ");
        out.push_str(&cmd);
    }
    out
}

/// What [`check_entry`] checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checking {
    /// The program `blue run` would evaluate: test blocks dropped.
    Program,
    /// The program plus the entry file's test blocks, as `blue test` and
    /// `blue check` see it.
    WithTests,
}

/// A program through the check stage, with everything the stage found.
pub struct Checked {
    pub program: crate::uses::ResolvedProgram,
    pub outcome: blue_lang_check::Outcome,
    /// The name table the stage resolved against: every program scope, then
    /// the builtins. What an editor completes from.
    pub names: NameTable,
    cached: Option<Cached>,
    lowered: std::sync::OnceLock<Vec<tatara_lisp::Spanned>>,
}

impl Checked {
    /// The forms an evaluator runs: [`lower`]ed, then erased — the tree
    /// `run` evaluates, for a door that brings its own evaluator (the VM).
    #[must_use]
    pub fn erased(&self) -> Vec<tatara_lisp::Spanned> {
        erase_types(&self.lowered())
    }

    /// The program [`lower`]ed: what [`Checked::erased`] erases, and the
    /// tree `def_hash` reads (`crate::Account::defer_identities`).
    #[must_use]
    pub fn lowered(&self) -> Vec<tatara_lisp::Spanned> {
        self.lowered_ref().to_vec()
    }

    #[must_use]
    pub fn lowered_ref(&self) -> &[tatara_lisp::Spanned] {
        match &self.cached {
            Some(c) => &c.lowered,
            None => self
                .lowered
                .get_or_init(|| lower(&self.program, &self.names)),
        }
    }

    #[must_use]
    pub fn form_identity(&self, top_level: usize) -> Option<([u8; 32], [u8; 32])> {
        let f = self.cached.as_ref()?.forms.get(top_level)?;
        Some((f.identity, f.bucket.0))
    }

    #[must_use]
    pub fn entry_shapes(&self) -> Vec<crate::def_hash::Shape> {
        crate::def_hash::computed_shape_hashes(self.lowered_ref(), &|i| {
            self.program.owner_of(i) == Some(crate::uses::ResolvedProgram::ENTRY)
        })
    }

    #[must_use]
    pub fn entry_written_shapes(&self) -> Vec<crate::def_hash::Shape> {
        crate::def_hash::shape_hashes(self.lowered_ref(), &|i| {
            self.program.owner_of(i) == Some(crate::uses::ResolvedProgram::ENTRY)
        })
    }

    /// What the program does, names aside ([`crate::def_hash::meaning`]).
    #[must_use]
    pub fn meaning(&self) -> crate::def_hash::Meaning {
        crate::def_hash::meaning(self.lowered_ref())
    }

    /// What `blue test` hands the harness: the program [`lower`]ed, spans
    /// projected away.
    #[must_use]
    pub fn evaluable(&self) -> Vec<tatara_lisp::Sexp> {
        lower(&self.program, &self.names)
            .iter()
            .map(tatara_lisp::Spanned::to_sexp)
            .collect()
    }

    /// Every non-local reference, resolved under both rules — today's flat
    /// one and per-bidama namespaces — and the resolved trees built from them
    /// (`blue ast --resolved`).
    #[must_use]
    pub fn resolve(&self) -> blue_lang_check::names::Resolved {
        if let Some(c) = &self.cached {
            return c.resolved.clone();
        }
        blue_lang_check::names::resolve_program(self.program.forms(), &self.names, &|i| {
            namespace_of(&self.program, i)
        })
    }
}

impl Checked {
    #[must_use]
    pub fn call_explicit_forms(&self) -> Vec<tatara_lisp::Spanned> {
        self.resolve().call_explicit_tree(self.program.forms())
    }

    #[must_use]
    pub fn canonical_entry(&self, src: &str) -> Option<Vec<tatara_lisp::Spanned>> {
        self.entry_layout(src).map(|(tree, _)| tree)
    }

    /// [`Self::canonical_entry`], and whether it is the entry as written:
    /// no call, name or form of it is spelled differently once resolved.
    pub fn entry_layout(&self, src: &str) -> Option<(Vec<tatara_lisp::Spanned>, bool)> {
        use crate::uses::ResolvedProgram;
        let program = &self.program;
        let entry: Vec<&tatara_lisp::Spanned> = program
            .forms()
            .iter()
            .enumerate()
            .filter(|(i, _)| program.owner_of(*i) == Some(ResolvedProgram::ENTRY))
            .map(|(_, f)| f)
            .filter(|f| !blue_lang_syntax::doc::is_doctest(f))
            .collect();
        let written = blue_lang_syntax::parse_program_tree(src).ok()?;
        let same = written.len() == entry.len()
            && written
                .iter()
                .zip(&entry)
                .all(|(w, e)| blue_lang_syntax::same_form(w, e) && w.span == e.span);
        if !same {
            return None;
        }
        let resolved = self.resolve();
        let bare: std::collections::HashSet<usize> = resolved
            .parenthesized_nullary_calls()
            .into_iter()
            .filter(|r| program.owner_of(r.top_level) == Some(ResolvedProgram::ENTRY))
            .map(blue_lang_check::names::Reference::node_address)
            .collect();
        let waived: Vec<tatara_lisp::Span> = self
            .outcome
            .waived
            .iter()
            .map(|w| w.diagnostic.span)
            .collect();
        let respell: std::collections::HashMap<usize, blue_lang_check::respell::Respelling> =
            resolved
                .respellings
                .iter()
                .filter(|(_, r)| !waived.contains(&r.span))
                .cloned()
                .collect();
        let canon = Canon {
            bare: &bare,
            respell: &respell,
        };
        let mut written = bare.is_empty() && respell.is_empty();
        let forms: Vec<tatara_lisp::Spanned> = entry.into_iter().map(|f| canon.form(f)).collect();
        let script = program
            .file(ResolvedProgram::ENTRY)
            .is_some_and(|f| f.package.is_none());
        let mut step = |forms: Vec<tatara_lisp::Spanned>,
                        rule: Option<Vec<tatara_lisp::Spanned>>| {
            match rule {
                Some(changed) => {
                    written = false;
                    changed
                }
                None => forms,
            }
        };
        let forms = if script {
            let rule = blue_lang_check::form_rules::without_prefix(&forms);
            step(forms, rule)
        } else {
            forms
        };
        let rule = blue_lang_check::form_rules::without_main_guard(&forms);
        let forms = step(forms, rule);
        let rule = blue_lang_check::form_rules::eta_reduced(&forms);
        let forms = step(forms, rule);
        Some((forms, written))
    }
}

struct Canon<'a> {
    bare: &'a std::collections::HashSet<usize>,
    respell: &'a std::collections::HashMap<usize, blue_lang_check::respell::Respelling>,
}

impl Canon<'_> {
    fn form(&self, form: &tatara_lisp::Spanned) -> tatara_lisp::Spanned {
        use tatara_lisp::{Spanned, SpannedForm};
        let inner = match &form.form {
            SpannedForm::List(items) => match items.as_slice() {
                [head] if self.bare.contains(&(std::ptr::from_ref(head) as usize)) => {
                    return Spanned::new(form.span, head.form.clone());
                }
                [head, ..]
                    if self
                        .respell
                        .contains_key(&(std::ptr::from_ref(head) as usize)) =>
                {
                    let r = &self.respell[&(std::ptr::from_ref(head) as usize)];
                    let walked: Vec<Spanned> = items.iter().map(|i| self.form(i)).collect();
                    return blue_lang_check::respell::apply(form, &walked, r);
                }
                _ => SpannedForm::List(items.iter().map(|i| self.form(i)).collect()),
            },
            SpannedForm::Quote(i) => SpannedForm::Quote(Box::new(self.form(i))),
            SpannedForm::Quasiquote(i) => SpannedForm::Quasiquote(Box::new(self.form(i))),
            SpannedForm::Unquote(i) => SpannedForm::Unquote(Box::new(self.form(i))),
            SpannedForm::UnquoteSplice(i) => SpannedForm::UnquoteSplice(Box::new(self.form(i))),
            other => other.clone(),
        };
        Spanned::new(form.span, inner)
    }
}

/// Parse, resolve and CHECK, without running: the door for `blue check`,
/// `blue test` and the language server.
///
/// Returns every diagnostic, errors and warnings alike, rather than failing on
/// the first error: a reader fixing a file wants the whole list, and an agent
/// repairing one wants it in one pass. Whether errors stop anything is the
/// caller's decision — `blue test` refuses to run tests over a program with
/// one, exactly as `run` refuses to evaluate it.
///
/// The name oracle is the interpreter `blue run` would build: hostless plus
/// input primitives.
///
/// # Errors
///
/// A parse or import error, which leaves no program to check.
pub fn check_entry(
    entry: Entry<'_>,
    loader: &dyn crate::uses::Loader,
    surface: Option<&blue_lang_syntax::yakugo::Yakugo>,
    checking: Checking,
) -> Result<Checked, RunError> {
    let cache = crate::check_cache::installed();
    let checked = check_entry_cached(entry, loader, surface, checking, cache.as_ref());
    if let Some(cache) = &cache {
        cache.flush();
    }
    checked
}

/// The entry parsed and resolved against the names the check stage would
/// resolve it against, with no rule run: what [`Checked::entry_layout`] reads
/// of a text that waives nothing. Its outcome is empty.
///
/// # Errors
///
/// As [`check_entry`], before its check stage.
pub fn resolve_entry(
    entry: Entry<'_>,
    loader: &dyn crate::uses::Loader,
) -> Result<Checked, RunError> {
    let program = parse_and_resolve(entry, loader, None)?;
    let host = match entry.path {
        Some(path) => crate::host_surface::near(path)
            .map_err(|e| RunError::Import(e.to_string()))?
            .map(|s| s.functions)
            .unwrap_or_default(),
        None => Vec::new(),
    };
    let interp = runtime(Inputs::new());
    let builtins = crate::timings::stage(crate::timings::Stage::Names, || {
        entry_names_with(entry.path, &interp, &host)
    });
    let names = program_names(&program, &builtins);
    Ok(Checked {
        program,
        outcome: blue_lang_check::Outcome::default(),
        names,
        cached: None,
        lowered: std::sync::OnceLock::new(),
    })
}

pub fn check_entry_cached(
    entry: Entry<'_>,
    loader: &dyn crate::uses::Loader,
    surface: Option<&blue_lang_syntax::yakugo::Yakugo>,
    checking: Checking,
    cache: Option<&crate::check_cache::CheckCache<'_>>,
) -> Result<Checked, RunError> {
    let mut checked = check_entry_bare(entry, loader, surface, checking, cache)?;
    let Checked {
        program, outcome, ..
    } = &mut checked;
    if let Some(file) = program.file(crate::uses::ResolvedProgram::ENTRY) {
        let found = outcome.diagnostics.iter_mut();
        let entry = found
            .filter(|d| program.owner_of(d.top_level) == Some(crate::uses::ResolvedProgram::ENTRY));
        let at = Entry {
            path: file.path.as_deref(),
            text: &file.text,
        };
        crate::uses::repair(loader, at, file.package.as_deref(), entry.collect());
    }
    Ok(checked)
}

/// [`check_entry_cached`] with no fix written for what it finds: what a proof
/// asks of a copy it is about to throw away.
///
/// # Errors
///
/// As [`check_entry_cached`].
pub fn check_entry_bare(
    entry: Entry<'_>,
    loader: &dyn crate::uses::Loader,
    surface: Option<&blue_lang_syntax::yakugo::Yakugo>,
    checking: Checking,
    cache: Option<&crate::check_cache::CheckCache<'_>>,
) -> Result<Checked, RunError> {
    let mut program = parse_and_resolve(entry, loader, surface)?;
    if checking == Checking::Program {
        program.retain(|f| !crate::uses::is_test_form(f));
    }
    let host = match entry.path {
        Some(path) => crate::host_surface::near(path)
            .map_err(|e| RunError::Import(e.to_string()))?
            .map(|s| s.functions)
            .unwrap_or_default(),
        None => Vec::new(),
    };
    let interp = runtime(Inputs::new());
    let builtins = crate::timings::stage(crate::timings::Stage::Names, || {
        entry_names_with(entry.path, &interp, &host)
    });
    let (outcome, names, cached, lowered) =
        crate::timings::stage(crate::timings::Stage::Check, || {
            check_stage_lowered(&program, &builtins, checking == Checking::WithTests, cache)
        });
    Ok(Checked {
        program,
        outcome,
        names,
        cached,
        lowered: lowered.map_or_else(std::sync::OnceLock::new, std::sync::OnceLock::from),
    })
}

#[must_use]
pub fn spelling_code(spelling: blue_lang_syntax::Spelling) -> blue_lang_check::Code {
    use blue_lang_check::Code;
    use blue_lang_syntax::Spelling;
    match spelling {
        Spelling::LogicalSymbol => Code::B0025,
        Spelling::Unless => Code::B0026,
        Spelling::ElseIf => Code::B0027,
        Spelling::CallForm => Code::B0028,
        Spelling::KeywordRocket => Code::B0029,
        Spelling::ParameterList => Code::B0030,
        Spelling::OperatorSpelling => Code::B0031,
        Spelling::TrailingComma => Code::B0032,
        Spelling::NegatedComparison => Code::B0034,
        Spelling::ElseNil => Code::B0035,
        Spelling::TryCatch | Spelling::KebabKind => Code::B0037,
        Spelling::Apply => Code::B0042,
        Spelling::MapPun => Code::B0046,
        Spelling::NilTest => Code::B0047,
        Spelling::NewlineEscape => Code::B0065,
        Spelling::Index => Code::B0066,
        Spelling::TestDeclaration => Code::B0068,
    }
}

#[must_use]
pub fn form_diagnostics(text: &str) -> Vec<blue_lang_check::Diagnostic> {
    match blue_lang_fmt::format_source_lossless(text) {
        Ok(formatted) => form_diagnostics_against(text, &formatted),
        Err(_) => Vec::new(),
    }
}

#[must_use]
pub fn form_diagnostics_against(text: &str, formatted: &str) -> Vec<blue_lang_check::Diagnostic> {
    use blue_lang_check::{Code, Diagnostic};
    if formatted.trim_end() == text.trim_end() {
        return Vec::new();
    }
    let help = blue_lang_check::evolution::layout_help();
    let mut out: Vec<Diagnostic> = blue_lang_syntax::spelling_notes(text)
        .unwrap_or_default()
        .into_iter()
        .map(|n| {
            let message = if n.canonical.is_empty() {
                format!("`{}` is not written", n.written)
            } else {
                format!("`{}` is written `{}`", n.written, n.canonical)
            };
            Diagnostic::new(spelling_code(n.spelling), message, n.span)
                .at_top_level(0)
                .with_help(help.as_str())
        })
        .collect();
    out.extend(
        literal_diagnostics(text)
            .into_iter()
            .map(|d| d.with_help(help.as_str())),
    );
    if let Some(fixed) = blue_lang_syntax::shebang::canonical(text) {
        let written = text.split('\n').next().unwrap_or_default();
        out.push(
            Diagnostic::new(
                Code::B0024,
                format!(
                    "line 1 is written `{}`",
                    fixed.split('\n').next().unwrap_or_default()
                ),
                tatara_lisp::Span::new(0, written.len()),
            )
            .at_top_level(0)
            .with_help(help.as_str()),
        );
    }
    if out.is_empty() {
        let at = text
            .lines()
            .zip(formatted.lines())
            .position(|(a, b)| a != b)
            .unwrap_or_else(|| text.lines().count().min(formatted.lines().count()));
        let start: usize = text.lines().take(at).map(|l| l.len() + 1).sum();
        let start = start.min(text.len());
        let end = text[start..].find('\n').map_or(text.len(), |e| start + e);
        out.push(
            Diagnostic::new(
                Code::B0024,
                format!("line {} is not laid out as blue writes it", at + 1),
                tatara_lisp::Span::new(start, end),
            )
            .at_top_level(0)
            .with_help(help.as_str()),
        );
    }
    out.sort_by_key(|d| (d.span.start, d.code));
    out
}

fn literal_diagnostics(text: &str) -> Vec<blue_lang_check::Diagnostic> {
    use blue_lang_syntax::{Atom, TokenKind};
    let Ok(toks) = blue_lang_syntax::lex(text) else {
        return Vec::new();
    };
    toks.iter()
        .filter_map(|t| {
            let atom = match &t.kind {
                TokenKind::Int(v) => Atom::Int(*v),
                TokenKind::Float(v) => Atom::Float(*v),
                TokenKind::Str(v) => Atom::Str(v.clone()),
                _ => return None,
            };
            let written = text.get(t.span.start..t.span.end)?;
            let canonical = blue_lang_fmt::render_literal(&atom);
            (written != canonical).then(|| {
                blue_lang_check::Diagnostic::new(
                    blue_lang_check::Code::B0033,
                    format!("`{written}` is written `{canonical}`"),
                    t.span,
                )
                .at_top_level(0)
            })
        })
        .collect()
}

/// A syntax error in `text` as a [`B0006`](blue_lang_check::Code::B0006)
/// diagnostic, or a spelling the parser refuses as the rule it breaks
/// (`x.f(y)` is [`B0028`](blue_lang_check::Code::B0028)), so a tool reading
/// `--format json` gets a parse failure in the same shape as every other
/// finding. An example of a `@doc` is part of the file: one that does not
/// parse is B0006 too. `None` when `text` parses.
#[must_use]
pub fn syntax_diagnostic(text: &str) -> Option<blue_lang_check::Diagnostic> {
    syntax_diagnostic_of(text, blue_lang_syntax::parse_program_tree(text).err())
}

/// [`syntax_diagnostic`] of a text already parsed, whose error was `unread`.
#[must_use]
pub fn syntax_diagnostic_of(
    text: &str,
    unread: Option<blue_lang_syntax::ParseError>,
) -> Option<blue_lang_check::Diagnostic> {
    let e = unread.or_else(|| blue_lang_syntax::doc::doctests(text).err())?;
    Some(
        blue_lang_check::Diagnostic::new(
            e.code
                .and_then(blue_lang_check::Code::parse)
                .unwrap_or(blue_lang_check::Code::B0006),
            e.message,
            e.span,
        )
        .at_top_level(0),
    )
}

/// What `blue check` reports of a checked program whose entry is `text`: the
/// check stage's findings and the formatter's. The editor shows the same.
#[must_use]
pub fn reported(checked: &Checked, text: &str) -> Vec<blue_lang_check::Diagnostic> {
    let entry = (0..checked.program.forms().len())
        .find(|i| in_entry(checked, *i))
        .unwrap_or(0);
    let form = form_diagnostics(text);
    let form = form.into_iter().map(|d| d.at_top_level(entry));
    let mut out = checked.outcome.diagnostics.clone();
    out.extend(form);
    out
}

/// Give each of `found` that the formatter repairs its fix: the entry as
/// `rewritten`, which is what `blue fmt --write` writes.
pub fn rewritten(
    checked: &Checked,
    found: &mut [blue_lang_check::Diagnostic],
    text: &str,
    rewritten: &str,
) {
    let entry = |i: usize| in_entry(checked, i);
    blue_lang_check::fixes::complete_with_rewrite(found, &entry, text, rewritten);
}

/// Whether top-level form `i` of the program is the entry file's.
#[must_use]
pub fn in_entry(checked: &Checked, i: usize) -> bool {
    checked.program.owner_of(i) == Some(crate::uses::ResolvedProgram::ENTRY)
}

/// The syntax error of `entry` with the fixes `loader` writes for it: the one
/// door `blue check` and the editor report it through.
#[must_use]
pub fn syntax_finding(
    entry: crate::uses::Entry<'_>,
    loader: &dyn crate::uses::Loader,
) -> Option<blue_lang_check::Diagnostic> {
    let mut d = syntax_diagnostic_of(entry.text, loader.parse(entry.text).err())?;
    crate::uses::repair(loader, entry, None, vec![&mut d]);
    Some(d)
}

/// A runtime message as the author wrote the names in it: a definition runs
/// under its key (`retsu/first`, `%root/f`), and a message naming one in
/// backticks names it `retsu::first`, or `f` for the author's own script.
#[must_use]
pub fn display_keys(message: &str) -> String {
    let mut out = String::with_capacity(message.len());
    let mut parts = message.split('`');
    if let Some(first) = parts.next() {
        out.push_str(first);
    }
    for (i, part) in parts.enumerate() {
        out.push('`');
        // Odd pieces (0-based here) are inside backticks.
        if i % 2 == 0 {
            out.push_str(&crate::observe::display_key(part));
        } else {
            out.push_str(part);
        }
    }
    out
}

/// Evaluate a prepared program's top-level forms into `interp`, with `host`.
pub(crate) fn eval_prepared<H: 'static>(
    interp: &mut tatara_lisp_eval::Interpreter<H>,
    prepared: &Prepared,
    host: &mut H,
) -> Result<Value, RunError> {
    let Prepared {
        program, erased, ..
    } = prepared;

    // RUN, one top-level form at a time, **counting them**.
    //
    // This is literally the loop `Interpreter::eval_program` runs internally
    // (tatara-lisp-eval `eval.rs`) — unrolled here for exactly one reason: the
    // INDEX. `resolve_uses` flattens N files into one form list and a `Span` is
    // a byte range with no file identity, so an offset alone is ambiguous
    // across files — 66 means something in every one of them. The index is the
    // join key back to `ResolvedProgram`'s file table, and `eval_program`
    // consumes it internally and hands back only the error.
    //
    // The same key, the same renderer and the same file table the type errors
    // above already use. A runtime error was the one diagnostic in this
    // function still reporting a bare message.
    let mut value = Value::Nil;
    for (top_level, form) in erased.iter().enumerate() {
        value = interp.eval_top_form(form, host).map_err(|e| {
            // The message, its position and the blue call stack, read off the
            // frames the error unwound through (`observe::Fault`). The message
            // is `short_message` rather than upstream's `Display`, whose
            // trailing ` at {span}` is a bare byte range with no file, through
            // `messages::describe`, which names the function a wrong argument
            // count was called on.
            RunError::Eval(Box::new(crate::observe::Fault::of(
                program,
                erased,
                top_level,
                &crate::memory::named(e),
                &interp.take_trace(),
            )))
        })?;
    }
    Ok(value)
}

pub const MAIN: &str = "main";

#[must_use]
pub fn entry_main(program: &crate::uses::ResolvedProgram) -> Option<(usize, tatara_lisp::Span)> {
    use crate::uses::ResolvedProgram;
    let stored = program
        .file(ResolvedProgram::ENTRY)
        .is_some_and(|f| f.path.is_some());
    if !stored {
        return None;
    }
    program.forms().iter().enumerate().find_map(|(i, f)| {
        if program.owner_of(i) != Some(ResolvedProgram::ENTRY) {
            return None;
        }
        let items = f.as_list()?;
        let sig = items.get(1)?.as_list()?;
        let named_main = matches!(
            items.first().and_then(tatara_lisp::Spanned::as_symbol),
            Some("define" | "define-typed")
        ) && sig.len() == 1
            && sig[0].as_symbol() == Some(MAIN);
        named_main.then_some((i, sig[0].span))
    })
}

/// The entry's `main`: its top-level form, where it is named, and the key
/// a call to it is written with.
fn main_call(prepared: &Prepared) -> Option<(usize, tatara_lisp::Span, String)> {
    let (top_level, span) = entry_main(&prepared.program)?;
    let ns = namespace_of(&prepared.program, top_level);
    Some((top_level, span, blue_lang_check::names::key(&ns, MAIN)))
}

fn main_key(prepared: &Prepared) -> Option<String> {
    main_call(prepared).map(|(_, _, key)| key)
}

thread_local! {
    static PROGRAM_COPIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many times the VM door copied a whole program on this thread.
#[must_use]
pub fn program_copies() -> usize {
    PROGRAM_COPIES.with(std::cell::Cell::get)
}

fn program_copy(forms: &[tatara_lisp::Spanned]) -> Vec<tatara_lisp::Spanned> {
    PROGRAM_COPIES.with(|n| n.set(n.get() + 1));
    forms.to_vec()
}

/// The program's forms and, when the entry has one, its `main` call, compiled
/// to one chunk and run on the VM.
fn eval_on_vm<H: 'static>(
    interp: &mut tatara_lisp_eval::Interpreter<H>,
    prepared: &mut Prepared,
    host: &mut H,
) -> Result<Value, RunError> {
    let main = main_call(prepared).map(|(_, span, key)| {
        tatara_lisp::Spanned::new(
            span,
            tatara_lisp::SpannedForm::List(vec![tatara_lisp::Spanned::new(
                span,
                tatara_lisp::SpannedForm::Atom(tatara_lisp::Atom::Symbol(key)),
            )]),
        )
    });
    let fault = |prepared: &Prepared, e| {
        let mut forms = program_copy(&prepared.erased);
        forms.extend(main.clone());
        RunError::Eval(Box::new(crate::observe::Fault::unplaced(
            &crate::memory::named(e),
            &forms,
        )))
    };
    let chunk = crate::timings::stage(crate::timings::Stage::Compile, || {
        let expands = names_a_macro(interp.expander(), &prepared.erased)
            || main
                .as_ref()
                .is_some_and(|m| names_a_macro(interp.expander(), std::slice::from_ref(m)));
        let compiled = if expands {
            EXPANSIONS.with(|n| n.set(n.get() + 1));
            let mut expanded = interp.expand_program(&prepared.erased, host)?;
            if let Some(main) = &main {
                expanded.extend(interp.expand_program(std::slice::from_ref(main), host)?);
            }
            tatara_lisp_eval::vm::compile_program(&expanded)
        } else {
            let added = main.is_some();
            prepared.erased.extend(main.clone());
            let compiled = tatara_lisp_eval::vm::compile_program(&prepared.erased);
            if added {
                prepared.erased.pop();
            }
            compiled
        };
        compiled.map_err(|e| match e {
            tatara_lisp_eval::vm::CompileError::Bad { at, message } => {
                tatara_lisp_eval::EvalError::bad_form(
                    std::sync::Arc::<str>::from("vm:compile"),
                    message,
                    at,
                )
            }
        })
    })
    .map_err(|e| fault(prepared, e))?;
    crate::timings::stage(crate::timings::Stage::Eval, || {
        let mut vm = tatara_lisp_eval::vm::Vm::with_budget(interp.budget());
        vm.run(&chunk, interp, host).map_err(|e| match e {
            tatara_lisp_eval::vm::VmError::Eval(inner) => inner,
            budget @ tatara_lisp_eval::vm::VmError::BudgetExhausted { .. } => {
                budget.budget_as_eval().expect("a budget refusal")
            }
            other => tatara_lisp_eval::EvalError::native_fn(
                std::sync::Arc::<str>::from("vm"),
                format!("{other}"),
                tatara_lisp::Span::synthetic(),
            ),
        })
    })
    .map_err(|e| fault(prepared, e))
}

thread_local! {
    static EXPANSIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many times the VM door ran macro expansion over a whole program on
/// this thread.
#[must_use]
pub fn program_expansions() -> usize {
    EXPANSIONS.with(std::cell::Cell::get)
}

/// Whether expanding `forms` could change them: a top-level form defines a
/// macro, or a list outside a quote is headed by a name `expander` holds.
/// When neither holds, expansion returns the forms as they are.
fn names_a_macro(expander: &tatara_lisp::SpannedExpander, forms: &[tatara_lisp::Spanned]) -> bool {
    fn walk(expander: &tatara_lisp::SpannedExpander, form: &tatara_lisp::Spanned) -> bool {
        match &form.form {
            tatara_lisp::SpannedForm::List(items) => {
                items
                    .first()
                    .and_then(tatara_lisp::Spanned::as_symbol)
                    .is_some_and(|head| expander.has(head))
                    || items.iter().any(|item| walk(expander, item))
            }
            tatara_lisp::SpannedForm::Quote(_) => false,
            tatara_lisp::SpannedForm::Quasiquote(_) => true,
            _ => false,
        }
    }
    forms.iter().any(|form| {
        form.as_list()
            .and_then(|items| items.first())
            .and_then(tatara_lisp::Spanned::as_symbol)
            .is_some_and(|head| tatara_lisp::MacroDefHead::from_keyword(head).is_some())
            || walk(expander, form)
    })
}

pub(crate) fn call_main<H: 'static>(
    interp: &mut tatara_lisp_eval::Interpreter<H>,
    prepared: &Prepared,
    host: &mut H,
) -> Result<Option<Value>, RunError> {
    let Some((top_level, span, key)) = main_call(prepared) else {
        return Ok(None);
    };
    let call = tatara_lisp::Spanned::new(
        span,
        tatara_lisp::SpannedForm::List(vec![tatara_lisp::Spanned::new(
            span,
            tatara_lisp::SpannedForm::Atom(tatara_lisp::Atom::Symbol(key)),
        )]),
    );
    interp.eval_top_form(&call, host).map(Some).map_err(|e| {
        RunError::Eval(Box::new(crate::observe::Fault::of(
            &prepared.program,
            &prepared.erased,
            top_level,
            &crate::memory::named(e),
            &interp.take_trace(),
        )))
    })
}

/// **A runtime error names a place.** The gates for the last stage that
/// reported a bare message.
///
/// Each fixture is sized so that resolving the failing span against ANY file
/// but the right one lands somewhere else — a different path and a different
/// line — so a green run here is evidence about the join and not about the
/// renderer being called at all.
///
/// **Each raise is an unbound name, WAIVED.** Since the check stage resolves
/// names (B0001), an unbound call no longer reaches the evaluator; these
/// fixtures need exactly that runtime raise, so each carries
/// `# waive B0001: …` above the definition holding it — the one escape hatch,
/// used for what it is for. The waiver adds a line above each failing call,
/// which is why the positions below are one line later than their red runs
/// (recorded against the unwaived fixtures) show.
#[cfg(test)]
mod position_tests {
    use super::*;
    use crate::uses::{Entry, Loader};
    use std::collections::BTreeMap;
    use std::path::Path;

    struct MemLoader(BTreeMap<&'static str, &'static str>);

    impl Loader for MemLoader {
        fn load(&self, name: &str) -> Result<Vec<(String, String)>, String> {
            self.0
                .get(name)
                .map(|s| vec![(format!("{name}.b"), (*s).to_owned())])
                .ok_or_else(|| format!("no bidama named \"{name}\""))
        }
    }

    /// A package whose OWN top-level code raises, deep inside a file that is
    /// deliberately taller than either of the other two.
    ///
    /// Byte 66 — where `kore_wa_sonzai_shinai` starts — is past the end of the
    /// entry file (30 bytes) and past the end of `kotae.b` (21 bytes). So the
    /// only file this span can honestly resolve against is this one, and the
    /// other two now refuse to answer rather than walking off their ends.
    const BAKUHATSU: &str = "\
def tsukawanai_a()
  1
end

def tsukawanai_b()
  2
end

# waive B0001: the fixture needs a raise at runtime
def bakuhatsu()
  kore_wa_sonzai_shinai()
end

bakuhatsu";

    const KOTAE: &str = "def kotae()\n  42\nend";

    /// The same failing call, but only ever reached by a CALLER in another
    /// file — the shape the call stack resolved (the last position test).
    const BAKUHATSU2: &str =
        "# waive B0001: a raise at runtime\ndef yobu()\n  kore_wa_sonzai_shinai()\nend";

    fn loader() -> MemLoader {
        MemLoader(BTreeMap::from([
            ("kotae", KOTAE),
            ("bakuhatsu", BAKUHATSU),
            ("bakuhatsu2", BAKUHATSU2),
        ]))
    }

    fn run_named(path: &str, src: &str) -> RunError {
        run_in_surface(
            Entry {
                path: Some(Path::new(path)),
                text: src,
            },
            Inputs::new(),
            &loader(),
            None,
        )
        .expect_err("the fixture must raise")
    }

    /// **The load-bearing gate: a raise inside an IMPORTED package reports the
    /// IMPORTED file's path and line.**
    ///
    /// Hand-computed. In `bakuhatsu.b` the failing call sits on line 11 at
    /// column 3, and the whole point of the fixture's height is that no other
    /// file in the program can produce that pair: the entry file has 2 lines
    /// and `kotae.b` has 3, so *any* mis-attribution is visible as a different
    /// path AND a different position, never as a coincidence.
    ///
    /// **Three red runs, one per edit this change makes** — each isolates a
    /// different half of the mechanism, which is what stops the gate being a
    /// tautology over "some renderer ran".
    ///
    /// 1. `eval_program` + `.map_err(|e| RunError::Eval(e.to_string()))`
    ///    restored (the pre-change code):
    ///    ```text
    ///    left:  "runtime error: unbound symbol: kore_wa_sonzai_shinai at 74..95"
    ///    right: "runtime error: bakuhatsu.b:10:3: unbound symbol `kore_wa_sonzai_shinai`"
    ///    ```
    ///    No place at all — the state this change is fixing — and the trailing
    ///    `at 74..95` is upstream's `Display`, an offset with no file, which is
    ///    why the loop renders `short_message` instead.
    ///
    /// 2. The loop kept, but `0` passed to `locate` in place of `top_level`:
    ///    ```text
    ///    left:  "runtime error: kotae.b: unbound symbol `kore_wa_sonzai_shinai`"
    ///    right: "runtime error: bakuhatsu.b:10:3: unbound symbol `kore_wa_sonzai_shinai`"
    ///    ```
    ///    **This is the one that proves the INDEX is load-bearing** rather than
    ///    the renderer: form 0 belongs to `kotae.b`, so the wrong file is named
    ///    — and named without a position, because the guard in `locate` sees
    ///    that byte 74 is not a range in a 21-byte file and declines to invent
    ///    one. A fixture with one imported package could not tell these apart.
    ///
    /// 3. `crate::lower_to_spanned(&crate::to_sexps(&erased))` reinstated
    ///    between erasure and the loop:
    ///    ```text
    ///    left:  "runtime error: bakuhatsu.b: unbound symbol `kore_wa_sonzai_shinai`"
    ///    right: "runtime error: bakuhatsu.b:10:3: unbound symbol `kore_wa_sonzai_shinai`"
    ///    ```
    ///    The right FILE with no position — which is exactly the shape of the
    ///    bug: the index survived the lift and every span did not.
    /// kotae loads first so bakuhatsu's forms do not start at index 0: the
    /// order is the fixture, and the waiver says so (B0015 wants them sorted).
    const TWO_IMPORTS: &str =
        "use(\"kotae\")\n# waive B0015: kotae loads first on purpose\nuse(\"bakuhatsu\")\n";

    #[test]
    fn a_raise_inside_an_imported_package_names_that_package() {
        let err = run_named("entry.b", TWO_IMPORTS);
        assert_eq!(
            err.to_string(),
            "runtime error: bakuhatsu.b:11:3: unbound symbol `kore_wa_sonzai_shinai`\n  \
             at bakuhatsu::bakuhatsu (bakuhatsu.b:11:3)\n  \
             at <top level> (bakuhatsu.b:14:1)"
        );
    }

    /// Anti-vacuity for the fixture itself: the position asserted above is a
    /// FACT ABOUT `bakuhatsu.b`, checked against the source text rather than
    /// against the thing that produced it.
    ///
    /// Without this, `11:3` is just a number that happened to come out of the
    /// code under test, and a change that moved every reported line by one
    /// would move this assertion with it.
    #[test]
    fn line_11_column_3_of_the_fixture_is_the_failing_call() {
        let line = BAKUHATSU.lines().nth(10).expect("line 11 exists");
        assert_eq!(line, "  kore_wa_sonzai_shinai()");
        assert_eq!(
            &line[2..],
            "kore_wa_sonzai_shinai()",
            "column 3 (1-indexed) is where the call starts"
        );
        // And the other two files cannot reach that far, which is what makes a
        // mis-attribution loud instead of plausible.
        let offset = BAKUHATSU.find("kore_wa_sonzai_shinai").expect("in fixture");
        assert!(
            offset > KOTAE.len(),
            "kotae.b could answer for byte {offset}"
        );
        assert!(
            offset > TWO_IMPORTS.len(),
            "the entry file could answer for byte {offset}"
        );
    }

    /// **The `FileId(0)` path: a raise in the ENTRY file reports the entry
    /// file.** The single-file case, which is every program that imports
    /// nothing — and the one where the index and the span cannot disagree.
    ///
    /// **Red run** (2026-08-12), `eval_program` +
    /// `.map_err(|e| RunError::Eval(e.to_string()))` restored:
    /// ```text
    /// left:  "runtime error: unbound symbol: nani_mo_nai at 17..28"
    /// right: "runtime error: honmono.b:5:1: unbound symbol `nani_mo_nai`"
    /// ```
    ///
    /// **Second red run**, `lower_to_spanned` reinstated after erasure — the
    /// one that isolates the SPAN half from the index half, since a
    /// single-file program cannot get its file wrong:
    /// ```text
    /// left:  "runtime error: honmono.b: unbound symbol `nani_mo_nai`"
    /// right: "runtime error: honmono.b:5:1: unbound symbol `nani_mo_nai`"
    /// ```
    #[test]
    fn a_raise_in_the_entry_file_names_the_entry_file() {
        let err = run_named(
            "honmono.b",
            "def f()\n  1\nend\n\n# waive B0001: a raise at runtime\nnani_mo_nai()\n",
        );
        assert_eq!(
            err.to_string(),
            "runtime error: honmono.b:6:1: unbound symbol `nani_mo_nai`"
        );
    }

    /// A raise from a form that came through the SURFACE-level erasure still
    /// reports a real position — the annotated path, where erasure rewrites
    /// the node rather than passing it through.
    ///
    /// Separate from the two above because the erasure rewrite is the only
    /// place a node is built rather than kept, and a synthetic span there
    /// would be invisible to a fixture whose failing form is untouched.
    ///
    /// **Red run** (2026-08-12), `lower_to_spanned` reinstated after erasure:
    /// ```text
    /// left:  "runtime error: chuu.b: unbound symbol `mada_nai`"
    /// right: "runtime error: chuu.b:2:3: unbound symbol `mada_nai`"
    /// ```
    #[test]
    fn a_raise_inside_an_annotated_def_still_names_its_line() {
        let err = run_named(
            "chuu.b",
            "# waive B0001: a raise at runtime\ndef f(a: Int) -> Int\n  mada_nai(a)\nend\n\nf(1)\n",
        );
        assert_eq!(
            err.to_string(),
            "runtime error: chuu.b:3:3: unbound symbol `mada_nai`\n  \
             at f (chuu.b:3:3)\n  \
             at <top level> (chuu.b:6:1)"
        );
    }

    /// **The limit this module used to state, closed by the call stack.**
    ///
    /// A top-level form in the entry file calls a function defined in an
    /// imported one, and the raise happens inside the callee. The executing
    /// form is the entry's and the span is the callee's bytes, so until the
    /// evaluator reported the frames an error unwound through, the best blue
    /// could do was name the caller's file with no position (the guard in
    /// `uses::ResolvedProgram::locate` refusing an offset it could not
    /// justify). The innermost frame's definition now names the file the
    /// offsets belong to, and the stack shows the call that led there.
    ///
    /// **Red run** (2026-10-10): `Fault::of` locating against the executing
    /// top-level form instead of the innermost frame's definition:
    /// ```text
    /// left:  "runtime error: yobidashi.b: unbound symbol `kore_wa_sonzai_shinai`\n  at bakuhatsu2::yobu (bakuhatsu2.b:3:3)\n  at <top level> (yobidashi.b:3:1)"
    /// ```
    /// The old answer, kept by the guard: the caller's file and no position.
    #[test]
    fn a_raise_in_a_callee_from_another_file_names_the_callees_file() {
        // The comment is padding, and load-bearing: `bakuhatsu2.b`'s failing
        // call starts at byte 47 (after its waiver line) and ends at 70, and
        // this file is 57 bytes, so the start is in range here and the end is
        // not — a mis-attribution would still be refused rather than placed.
        let err = run_named(
            "yobidashi.b",
            "use(\"bakuhatsu2\")\n# pad: 47's in range\nbakuhatsu2::yobu\n",
        );
        assert_eq!(
            err.to_string(),
            "runtime error: bakuhatsu2.b:3:3: unbound symbol `kore_wa_sonzai_shinai`\n  \
             at bakuhatsu2::yobu (bakuhatsu2.b:3:3)\n  \
             at <top level> (yobidashi.b:3:1)"
        );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn expansion_is_skipped_only_when_no_form_could_change() {
        let mut expander = tatara_lisp::SpannedExpander::new();
        let def = tatara_lisp::read_spanned("(defmacro twice (x) `(+ ,x ,x))").expect("reads");
        assert!(expander.try_register_macro(&def[0]).expect("registers"));
        let says = |src: &str| {
            super::names_a_macro(&expander, &tatara_lisp::read_spanned(src).expect("reads"))
        };
        assert!(!says("(define (f x) (+ x 1)) (f 2)"));
        assert!(says("(define (f x) (twice x))"));
        assert!(says("(f (g (twice 1)))"));
        assert!(!says("(f '(twice 1))"));
        assert!(says("(f `(a ,(b)))"));
        assert!(says("(defmacro other (x) x)"));
        assert!(!super::names_a_macro(
            &tatara_lisp::SpannedExpander::new(),
            &def[..0]
        ));
    }

    use super::*;

    fn int(src: &str) -> i64 {
        match run(src).unwrap_or_else(|e| panic!("{src:?}: {e}")).value {
            Value::Int(v) => v,
            other => panic!("{src:?} produced {other:?}"),
        }
    }

    /// **The sliding scale, as one assertion.** Annotating changes the
    /// analysis and nothing else.
    #[test]
    fn annotating_buys_analysis_and_changes_nothing_else() {
        let plain = run("def add(a, b)\n  a + b\nend\nadd(2, 3)").expect("plain");
        let typed = run("def add(a: Int, b: Int) -> Int\n  a + b\nend\nadd(2, 3)").expect("typed");

        assert!(matches!(plain.value, Value::Int(5)));
        assert!(
            matches!(typed.value, Value::Int(5)),
            "the annotated program must compute the same answer"
        );
        assert_eq!(plain.visited, 0, "no annotations means no analysis");
        assert!(
            typed.visited > 0,
            "an annotation must actually buy analysis, not just decorate"
        );
        assert_eq!(plain.typed_decls, 0);
        assert_eq!(typed.typed_decls, 1);
    }

    /// **Checking happens before erasure.** This is the test that catches the
    /// reordering: a program with a declared-type violation must be rejected,
    /// and it can only be rejected while the annotations still exist.
    #[test]
    fn a_type_error_is_reported_and_the_program_does_not_run() {
        let err = run("def add(a: Int, b: Int) -> Str\n  a + b\nend\nadd(1, 2)")
            .expect_err("a declared Str return from an Int body must be rejected");
        assert!(
            matches!(err, RunError::Types(ref d) if !d.is_empty()),
            "expected type diagnostics, got {err}"
        );
    }

    /// And the untyped version of the same program runs, so the rejection
    /// above is the annotation's doing rather than a parse failure.
    #[test]
    fn the_same_program_without_annotations_runs() {
        assert_eq!(int("def add(a, b)\n  a + b\nend\nadd(1, 2)"), 3);
    }

    #[test]
    fn a_parse_error_is_reported_as_one() {
        assert!(matches!(run("def (").unwrap_err(), RunError::Parse(_)));
    }

    /// Every stage reports in its own vocabulary, so a failure names which
    /// stage failed rather than surfacing as a generic error.
    #[test]
    fn a_runtime_error_is_reported_as_one() {
        let err = run("throw(error(\"boom\"))").expect_err("a raise");
        assert!(matches!(err, RunError::Eval(_)), "got {err}");
    }

    /// Stdlib and primitives are both reachable through the pipeline — the
    /// gap that made `6 % 3` fail.
    #[test]
    fn the_pipeline_reaches_both_runtime_layers() {
        assert_eq!(int("6 % 3"), 0);
        assert_eq!(int("7 % 3"), 1);
        assert_eq!(int("2 + 3 * 4"), 14);
    }

    /// **The deleted hop was a no-op on everything blue emits — so removing it
    /// is a swap, not a behaviour change.**
    ///
    /// The old lowering printed the erased tree and read it back through
    /// `tatara_lisp::read_spanned`. This walks a corpus and asserts the two
    /// paths land on the same tree, which is the equivalence the swap rests on.
    /// It is stated as a *measurement over this corpus*, not as a theorem:
    /// the round trip is not identity in general (that is precisely why it had
    /// to go), it merely happened to be identity for the bytes blue emits.
    #[test]
    fn the_deleted_round_trip_agreed_with_the_direct_lowering() {
        let corpus = [
            "def add(a, b)\n  a + b\nend\nadd(2, 3)",
            "def fact(n)\n  if n < 2\n    1\n  else\n    n * fact(n - 1)\n  end\nend\nfact(5)",
            "def f(a, b)\n  c = a + b\n  c * 2\nend\nf(1, 2)",
            "defmacro sq(e)\n  quote\n    unquote(e) * unquote(e)\n  end\nend\nsq(2 + 3)",
            "\"a string with spaces, a ( and a )\"",
            "def g(a: Int) -> Int\n  a + 1\nend\ng(1)",
            "6 % 3",
            "1.5 + 2.25",
        ];
        for src in corpus {
            // Projected to `Sexp` because that is what the deleted hop
            // operated on. Erasure itself no longer goes near it.
            let erased = crate::to_sexps(&erase_types(&parse_tree(src).expect("parse")));

            let direct: Vec<Sexp> = crate::lower_to_spanned(&erased)
                .iter()
                .map(tatara_lisp::Spanned::to_sexp)
                .collect();
            assert_eq!(direct, erased, "the direct lowering must be the identity");

            let text = erased
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n");
            let round_tripped: Vec<Sexp> = tatara_lisp::read_spanned(&text)
                .unwrap_or_else(|e| panic!("{src:?}: the old path could not read back: {e:?}"))
                .iter()
                .map(tatara_lisp::Spanned::to_sexp)
                .collect();
            assert_eq!(
                round_tripped, erased,
                "{src:?}: the old print-and-reparse path changed the tree"
            );
        }
    }

    /// Anti-vacuity for the test above: the round trip really is *not* the
    /// identity in general, so agreeing on the corpus was a property of what
    /// blue happens to emit rather than a property of the reader.
    ///
    /// **`Atom::Symbol`'s `Display` writes the name raw, with no escaping.**
    /// `Atom::Str` escapes and its docs explain at length why; the symbol arm
    /// is `f.write_str(s)`. So print-then-read is not inverse over the symbol
    /// domain, and the failure is *silent*: a symbol containing a space prints
    /// as two tokens, reads back as two symbols, and the result is a perfectly
    /// well-formed tree with a different meaning. No error, nothing to catch.
    ///
    /// Measured 2026-08-02 across the separators: `a b` and `x'y` come back
    /// `Ok` with a different tree; `x)y`, `x"y` and `x;y` come back `Err`;
    /// `x{y` and `x[y` DO round-trip at this level — those two are one symbol
    /// in and one symbol out, so the brace-fusion reported in tatara *source*
    /// is not what bites a printed tree. The silent pair is what makes this a
    /// miscompile class rather than a noisy one.
    #[test]
    fn the_round_trip_is_not_the_identity_in_general() {
        let tree = Sexp::List(vec![
            Sexp::Atom(tatara_lisp::Atom::Symbol("f".into())),
            Sexp::Atom(tatara_lisp::Atom::Symbol("a b".into())),
        ]);
        let text = tree.to_string();
        let back: Vec<Sexp> = tatara_lisp::read_spanned(&text)
            .expect("it reads back cleanly — that IS the problem")
            .iter()
            .map(tatara_lisp::Spanned::to_sexp)
            .collect();
        assert_ne!(
            back,
            vec![tree.clone()],
            "if print-then-read became inverse over symbols, the class would be \
             closed upstream and this test should be deleted rather than relaxed"
        );
        // …and the direct lowering is unaffected by any of it.
        let direct: Vec<Sexp> = crate::lower_to_spanned(std::slice::from_ref(&tree))
            .iter()
            .map(tatara_lisp::Spanned::to_sexp)
            .collect();
        assert_eq!(direct, vec![tree]);
    }

    #[test]
    fn line_one_is_reported_as_blue_writes_it_and_a_comment_on_it_is_already_written() {
        let line_one = |src: &str| -> Vec<String> {
            form_diagnostics(src)
                .into_iter()
                .filter(|d| d.code == blue_lang_check::Code::B0024 && d.span.start == 0)
                .map(|d| d.message)
                .collect()
        };
        assert_eq!(
            line_one("#!/usr/bin/env -S blue --allow filesystem,process\nx = 1\n"),
            ["line 1 is written `#!/usr/bin/env -S blue --allow filesystem --allow process`"]
        );
        assert_eq!(
            line_one("#!/usr/bin/env blue \nx = 1\n"),
            ["line 1 is written `#!/usr/bin/env blue`"]
        );
        for written in [
            "#!/usr/bin/env -S blue --allow environment # reads HOME\nx = 1\n",
            "#!/usr/bin/env -S blue --allow environment\nx = 1\n",
        ] {
            assert!(form_diagnostics(written).is_empty(), "{written}");
        }
    }
}

#[cfg(test)]
mod macro_tests {
    use super::*;

    fn int(src: &str) -> i64 {
        match run(src).unwrap_or_else(|e| panic!("{src:?}: {e}")).value {
            Value::Int(v) => v,
            other => panic!("{src:?} produced {other:?}"),
        }
    }

    /// **A blue macro expands and runs.** Tenet 2's surface, end to end.
    #[test]
    fn a_macro_expands_and_runs() {
        assert_eq!(
            int("defmacro double(x)\n  quote\n    unquote(x) + unquote(x)\n  end\nend\ndouble(21)"),
            42
        );
    }

    /// A macro receives *source forms*, not values — so it can duplicate its
    /// argument, which a function cannot do without re-evaluating it.
    #[test]
    fn a_macro_operates_on_syntax_not_values() {
        assert_eq!(
            int("defmacro sq(e)\n  quote\n    unquote(e) * unquote(e)\n  end\nend\nsq(2 + 3)"),
            25,
            "the argument form `2 + 3` must be substituted twice"
        );
    }

    /// **A runaway macro is a typed error, not a dead compiler.** This is the
    /// property that makes the metaprogramming surface safe to hand to a user.
    ///
    /// The assertion was `contains("expansion limit")` and now reads
    /// `contains("expansion")`, because the pipeline renders `short_message`
    /// rather than `Display`: upstream words the same fact as "exceeded 256
    /// expansion steps" instead of "exceeded the expansion limit of 256
    /// rewrites". The PROPERTY is unchanged and still asserted — the macro is
    /// named, and the failure is attributed to expansion rather than to
    /// evaluation. **This reword was the whole measured blast radius of that
    /// switch**, one test in the workspace.
    ///
    /// The number is deliberately NOT pinned. It is upstream's constant, this
    /// test owns none of it, and matching it would turn an upstream bump into
    /// a red run here that proves nothing about blue.
    ///
    /// The third clause is new capability rather than repair: the message now
    /// carries `<anonymous>:6:1`, so a runaway macro says WHERE it ran away.
    #[test]
    fn a_runaway_macro_fails_the_compilation_rather_than_the_process() {
        let err =
            run("defmacro forever(x)\n  quote\n    forever(unquote(x))\n  end\nend\nforever(1)")
                .expect_err("a self-referential macro must be rejected");
        let msg = err.to_string();
        assert!(
            msg.contains("forever") && msg.contains("expansion"),
            "the error must name the macro and the limit it hit: {msg}"
        );
        assert!(
            msg.contains("<anonymous>:6:1"),
            "and must place the call that ran away — line 6 is `forever(1)`: {msg}"
        );
    }
}

#[cfg(test)]
mod input_tests {
    use super::*;
    use crate::inputs::{Declaration, Inputs};

    /// A schema a macro will generate code from.
    const SCHEMA: &[u8] = b"3";

    fn with_schema(src: &str) -> Result<Run, RunError> {
        let hash = Inputs::hash_of(SCHEMA);
        let mut inputs = Inputs::new();
        inputs
            .bind(
                &Declaration {
                    name: "schema".to_string(),
                    hash,
                },
                SCHEMA.to_vec(),
            )
            .expect("bind");
        run_with_inputs(src, inputs)
    }

    fn decl_line() -> String {
        let mut s = String::from("definput(\"schema\", \"");
        s.push_str(&Inputs::hash_of(SCHEMA));
        s.push_str("\")\n");
        s
    }

    /// **A macro reads a declared build input.** This is §VI OPEN #6 closed —
    /// the spec names it as gating blue's whole "stronger than Ruby's
    /// metaprogramming" claim, because a macro that cannot read a schema cannot
    /// generate code from one.
    #[test]
    fn a_macro_can_read_a_declared_build_input() {
        let src = decl_line() + "input(\"schema\")";
        let out = with_schema(&src).expect("run");
        assert!(
            matches!(out.value, Value::Str(ref s) if &**s == "3"),
            "got {:?}",
            out.value
        );
    }

    /// **An undeclared input is an error, not a file read and not nil.**
    /// Returning nil is how a macro generates an empty table and nobody notices
    /// until runtime.
    #[test]
    fn an_undeclared_input_is_an_error() {
        let err = with_schema("input(\"not_declared\")").expect_err("must fail");
        let msg = err.to_string();
        assert!(msg.contains("not_declared"), "must name it: {msg}");
        assert!(msg.contains("definput"), "and say how to declare it: {msg}");
    }

    /// **There is no path-based read at all.** With no host capability granted,
    /// a path read is refused: an unbound symbol, or the one capability breach
    /// a withheld host word raises at every door.
    ///
    /// Holds for the DEFAULT surface — the one every embedder gets. The `sys`
    /// cargo feature (CLI only) is the one declared exception: it is the
    /// operator's own trusted host surface, and is asserted in
    /// `sys_read_file_is_the_trusted_cli_only_exception` below.
    #[cfg(not(feature = "host"))]
    #[test]
    fn there_is_no_ambient_file_read() {
        for attempt in [
            "read_file(\"/etc/passwd\")",
            "File(\"/etc/passwd\")",
            "slurp(\"/etc/passwd\")",
            "open(\"/etc/passwd\")",
        ] {
            let err = with_schema(attempt).expect_err("must not resolve");
            let msg = err.to_string();
            assert!(
                msg.contains("unbound") || msg.contains("capability breach"),
                "{attempt} must be refused with no host capability granted: {err}"
            );
        }
    }

    /// With the `sys` feature compiled in, `read_file` IS bound — that is the
    /// point of the feature. The doctrine does not move: this is the operator's
    /// own machine (the CLI), not an embedder's sandbox. Pin the boundary so a
    /// future default-build change is heard, and assert that `input()` still
    /// works beside it.
    #[cfg(feature = "host")]
    #[test]
    fn sys_read_file_is_the_trusted_cli_only_exception() {
        let err = with_schema("definitely_not_a_primitive(\"x\")").expect_err("must not resolve");
        assert!(err.to_string().contains("unbound"), "{err}");
        assert!(
            with_schema("read_file(\"/etc/passwd\")").is_ok(),
            "with `sys` on, read_file is the trusted CLI surface"
        );
        let out = with_schema("input(\"schema\")").expect("run");
        assert!(
            matches!(out.value, Value::Str(ref s) if &**s == "3"),
            "input() still binds beside the sys surface: {:?}",
            out.value
        );
    }

    /// Anti-vacuity: with no inputs supplied at all, even a declared name fails
    /// — so the success above is the binding's doing.
    #[test]
    fn a_declared_input_with_no_bytes_supplied_fails() {
        let src = decl_line() + "input(\"schema\")";
        assert!(run(&src).is_err(), "no bytes were supplied");
    }
}

#[cfg(test)]
mod tier2_tests {
    use super::*;
    use crate::inputs::{Declaration, Inputs};

    /// **The first step of the Tier-2 conversion §V.6.3 said was gated: a
    /// macro whose expansion depends on a schema.** A declaration whose name
    /// comes from the schema is the next step, and waits on G3: the check stage
    /// does not see a name a program macro generates.
    ///
    /// The blocker was plain: tenet 2 installs a `NoLoader`, so a macro cannot
    /// read a schema, which gated every Tier-2 conversion and therefore blue's
    /// whole 'stronger than Ruby's metaprogramming' claim.
    ///
    /// Here the schema supplies a *value the generated code depends on*, read at
    /// expansion time. Ruby and Elixir can both do this — with the whole
    /// filesystem open. blue does it through a name bound to a content hash.
    #[test]
    fn a_macro_generates_code_from_a_schema() {
        let schema = b"7";
        let mut inputs = Inputs::new();
        inputs
            .bind(
                &Declaration {
                    name: "arity".to_string(),
                    hash: Inputs::hash_of(schema),
                },
                schema.to_vec(),
            )
            .expect("bind");

        // The macro reads the input at EXPANSION time and splices the value it
        // found into the code it emits.
        let mut src = String::from("definput(\"arity\", \"");
        src.push_str(&Inputs::hash_of(schema));
        src.push_str("\")\n");
        src.push_str(
            "defmacro from_schema()\n  quote\n    unquote(to_int(input(\"arity\")))\n  end\nend\n\
             from_schema() * 6",
        );

        let out = run_with_inputs(&src, inputs).expect("run");
        assert!(
            matches!(out.value, Value::Int(42)),
            "the schema's 7 must reach the generated code: got {:?}",
            out.value
        );
    }
}

#[cfg(test)]
mod executor_tests {
    use super::*;
    use tatara_lisp_eval::vm::run::CompiledClosure;

    fn on(entry: Entry<'_>, executor: Executor) -> Value {
        run_framed_on(
            entry,
            Inputs::new(),
            &crate::uses::NoLoader,
            None,
            None,
            &crate::Account::default(),
            executor,
        )
        .unwrap_or_else(|e| panic!("{e}"))
        .value
    }

    #[test]
    fn a_sink_the_caller_names_carries_the_programs_output_on_every_executor() {
        use crate::door::Stream;
        for executor in [Executor::Walker, Executor::Vm, Executor::Auto] {
            let got = std::sync::Arc::new(std::sync::Mutex::new(Vec::<(Stream, String)>::new()));
            let into = std::sync::Arc::clone(&got);
            let sink = std::sync::Arc::new(crate::door::Sink::to(move |stream, bytes, _| {
                into.lock()
                    .unwrap()
                    .push((stream, String::from_utf8_lossy(bytes).into_owned()));
                Ok(())
            }));
            let account = crate::Account {
                sink: Some(sink),
                ..crate::Account::default()
            };
            run_framed_on(
                Entry {
                    path: Some(std::path::Path::new("sink.b")),
                    text: "def main()\n  write_stdout(\"out\")\n  write_stderr(\"err\")\nend\n",
                },
                Inputs::new(),
                &crate::uses::NoLoader,
                None,
                None,
                &account,
                executor,
            )
            .unwrap_or_else(|e| panic!("{executor:?}: {e}"));
            let got = got.lock().unwrap().clone();
            assert_eq!(
                got,
                [
                    (Stream::Stdout, "out".to_string()),
                    (Stream::Stderr, "err".to_string())
                ],
                "{executor:?}"
            );
        }
    }

    #[test]
    fn a_sink_an_earlier_run_left_witnessing_passes_in_the_next_run() {
        let sink = std::sync::Arc::new(crate::door::Sink::default());
        sink.record();
        sink.replay();
        let account = crate::Account {
            sink: Some(std::sync::Arc::clone(&sink)),
            ..crate::Account::default()
        };
        let run = run_framed_on(
            Entry::anonymous("def probe()\n  f = (x) -> x\n  f(1)\nend\n\nprobe"),
            Inputs::new(),
            &crate::uses::NoLoader,
            None,
            None,
            &account,
            Executor::Auto,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert!(matches!(run.value, Value::Int(1)));
        let ran = account.door.lock().unwrap().as_ref().map(|d| d.ran);
        assert_eq!(ran, Some(crate::door::Ran::Walker));
        assert!(!sink.witnessing());
    }

    #[test]
    fn the_vm_evaluates_the_program_so_a_function_it_defines_is_compiled() {
        let src = "def double(x: Int) -> Int\n  x * 2\nend\n\ndouble";
        let vm = on(Entry::anonymous(src), Executor::Vm);
        assert!(
            matches!(&vm, Value::Foreign(f) if f.is::<CompiledClosure>()),
            "{vm:?}"
        );
        let walker = on(Entry::anonymous(src), Executor::Walker);
        assert!(!matches!(walker, Value::Foreign(_)), "{walker:?}");
    }

    #[test]
    fn compiling_for_the_vm_is_not_evaluation() {
        let defs: String = (0..3000)
            .map(|i| format!("def f{i}(x, y)\n  a = x * {i} + y\n  if a > 10\n    a - 1\n  else\n    a + 1\n  end\nend\n\n"))
            .collect();
        let src = format!("{defs}def main()\n  f0(1, 2)\nend\n");
        crate::timings::enable();
        let ran = on(
            Entry {
                path: Some(std::path::Path::new("m.b")),
                text: &src,
            },
            Executor::Vm,
        );
        assert!(matches!(ran, Value::Int(3)), "{ran:?}");
        let spent = |stage| {
            crate::timings::totals()
                .iter()
                .filter(|(s, _)| *s == stage)
                .map(|(_, d)| *d)
                .sum::<std::time::Duration>()
        };
        let evaluated = spent(crate::timings::Stage::Eval);
        let compiled = spent(crate::timings::Stage::Compile);
        assert!(
            evaluated < compiled,
            "evaluation {evaluated:?} was charged the compile {compiled:?}"
        );
    }

    #[test]
    fn both_executors_agree_and_the_vm_calls_main() {
        let fib = "def fib(n: Int) -> Int\n  if n < 2\n    n\n  else\n    fib(n - 1) + fib(n - 2)\n  end\nend\n\nfib(15)";
        assert!(matches!(
            on(Entry::anonymous(fib), Executor::Vm),
            Value::Int(610)
        ));
        assert!(matches!(
            on(Entry::anonymous(fib), Executor::Walker),
            Value::Int(610)
        ));
        let main = Entry {
            path: Some(std::path::Path::new("m.b")),
            text: "def main()\n  41 + 1\nend\n\n7",
        };
        assert!(matches!(on(main, Executor::Vm), Value::Int(42)));
    }

    #[test]
    fn the_check_stage_resolves_a_program_at_most_once() {
        let src = "record point(x: Int, y: Int)\nunion shape = circle(r: Float) | rect(w: Float, h: Float)\npoint(1)\n";
        let before = blue_lang_check::names::program_resolutions();
        let checked = check_entry_cached(
            Entry::anonymous(src),
            &crate::uses::NoLoader,
            None,
            Checking::WithTests,
            None,
        )
        .expect("parses");
        let resolutions = blue_lang_check::names::program_resolutions() - before;
        assert_eq!(
            resolutions, 1,
            "the check stage walked the program {resolutions} times"
        );
        assert!(
            checked
                .outcome
                .errors()
                .any(|d| d.code == blue_lang_check::Code::B0079),
            "{:?}",
            checked.outcome.diagnostics
        );
        let before = blue_lang_check::names::program_resolutions();
        check_entry_cached(
            Entry::anonymous("def twice(x)\n  y * 2\nend\n"),
            &crate::uses::NoLoader,
            None,
            Checking::WithTests,
            None,
        )
        .expect("parses");
        assert_eq!(blue_lang_check::names::program_resolutions(), before);
    }

    #[test]
    fn a_checked_program_and_every_shape_read_from_it_lower_it_once() {
        let src = "def double(x)\n  x * 2\nend\n\ntest \"double\"\n  assert double(2) == 4\nend\n";
        let before = lowerings();
        let checked = check_entry_cached(
            Entry::anonymous(src),
            &crate::uses::NoLoader,
            None,
            Checking::WithTests,
            None,
        )
        .expect("parses");
        assert!(checked.outcome.ok(), "{:?}", checked.outcome.diagnostics);
        assert!(!checked.entry_shapes().is_empty());
        assert!(!checked.entry_written_shapes().is_empty());
        assert_eq!(checked.lowered().as_slice(), checked.lowered_ref());
        let lowered = lowerings() - before;
        assert_eq!(lowered, 1, "the program was lowered {lowered} times");
    }
}
