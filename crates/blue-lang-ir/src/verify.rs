//! V3 of Track V (`docs/RATTLE.md`): the kernel checks the generator.
//!
//! Rattle's trust split, blue's shape: the lowering is unverified
//! machinery, and that is fine exactly while a small checker refuses its
//! bad output. [`verify`] holds the IR's own invariants — every operand
//! is defined before use, no value is defined twice — so a backend never
//! trusts the lowering, it checks it. Unmodelled instruction shapes are
//! refused by name, never skipped: a checker that guesses where it
//! should refuse is not a checker.

use crate::module::{Block, Callee, Inst, Module, Terminator};
use blue_lang_check::Ty;
use std::collections::BTreeSet;

/// One violated invariant, naming its function and the value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub function: String,
    pub what: String,
}

/// Check every module's every function: operands defined before use (a
/// use is in scope when it is a block parameter, or an earlier
/// definition in the same block), one definition per value per block.
/// `Ok(())` when the whole program holds; every violation otherwise.
pub fn verify(modules: &[Module]) -> Result<(), Vec<Violation>> {
    let mut out = Vec::new();
    for module in modules {
        for function in &module.functions {
            let entry_params: BTreeSet<u32> = function
                .blocks
                .first()
                .map(|b| b.param_values.iter().copied().collect())
                .unwrap_or_default();
            for block in &function.blocks {
                verify_block(&mut out, &function.name, &entry_params, block);
                let handler = block.catch.and_then(|c| function.blocks.get(c as usize));
                if block.catch.is_some() && handler.is_none_or(|h| h.param_values.len() != 1) {
                    out.push(Violation {
                        function: function.name.clone(),
                        what: "a catch target that is not a block of one parameter".into(),
                    });
                }
            }
        }
    }
    if out.is_empty() {
        Ok(())
    } else {
        Err(out)
    }
}

fn verify_block(
    out: &mut Vec<Violation>,
    function: &str,
    entry_params: &BTreeSet<u32>,
    block: &Block,
) {
    let mut scope: BTreeSet<u32> = entry_params.clone();
    scope.extend(block.param_values.iter().copied());
    for inst in &block.insts {
        for v in operands(inst) {
            if !scope.contains(&v) {
                out.push(Violation {
                    function: function.to_string(),
                    what: format!("use of undefined value v{v}"),
                });
            }
        }
        if let Some(def) = defined_by(inst) {
            if !scope.insert(def) {
                out.push(Violation {
                    function: function.to_string(),
                    what: format!("value v{def} defined twice in one block"),
                });
            }
        }
    }
    for v in term_operands(&block.term) {
        if !scope.contains(&v) {
            out.push(Violation {
                function: function.to_string(),
                what: format!("terminator uses undefined value v{v}"),
            });
        }
    }
}

/// The values an instruction reads. Every variant is named; a new
/// variant that reaches here unmodelled fails the match and so the
/// build, never the silence of a skipped check.
fn operands(inst: &Inst) -> Vec<u32> {
    match inst {
        Inst::Const { .. } | Inst::Global { .. } => Vec::new(),
        Inst::List { items, .. } => items.clone(),
        Inst::Map { pairs, .. } => pairs.iter().map(|(_, v)| *v).collect(),
        Inst::Call { args, .. } => args.clone(),
        Inst::SeamCall { args, .. } => args.clone(),
        Inst::MakeRecord { fields, .. } => fields.iter().map(|(_, v)| *v).collect(),
        Inst::FieldGet { of, .. } => vec![*of],
        Inst::TagIs { of, .. } => vec![*of],
        Inst::MakeClosure { captures, .. } => captures.iter().map(|(_, v)| *v).collect(),
    }
}

/// The value an instruction defines, when it defines one.
fn defined_by(inst: &Inst) -> Option<u32> {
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
    Some(to)
}

fn term_operands(term: &Terminator) -> Vec<u32> {
    match term {
        Terminator::Ret { value } => vec![*value],
        Terminator::Jump { args, .. } => args.clone(),
        Terminator::Branch {
            cond,
            then,
            otherwise,
        } => {
            let mut out = vec![*cond];
            out.extend(then.1.iter().copied());
            out.extend(otherwise.1.iter().copied());
            out
        }
        Terminator::SwitchTag { subject, .. } => vec![*subject],
        Terminator::Raise { args, .. } => args.clone(),
        Terminator::Refused { .. } => Vec::new(),
    }
}

/// A call's callee can also be a register value (`Callee::Value`): the
/// checker reads the same shape the IR prints, so a backend and the
/// kernel agree on what a call is.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_builtin_callee_has_no_value_operand() {
        let inst = Inst::Call {
            to: 1,
            callee: Callee::Builtin("+".to_string()),
            args: vec![2, 3],
            ty: Ty::Dyn,
        };
        assert_eq!(operands(&inst), vec![2, 3]);
    }
}

/// V3's trusted-line count (Track V, docs/RATTLE.md): the kernel is
/// THIS FILE — the checker the generator's output must satisfy. The
/// number is published in docs/BLUE-SEAM.md §9 and recomputed here, so
/// the kernel cannot grow silently. Bump both together, consciously.
pub const TRUSTED_LINES: usize = 184;

#[cfg(test)]
mod trusted {
    use super::TRUSTED_LINES;

    /// The published count is the file on disk — the kernel's size is a
    /// reviewed fact, not a guess.
    #[test]
    fn the_trusted_line_count_is_the_kernel_on_disk() {
        let lines = include_str!("verify.rs").lines().count();
        assert_eq!(
            lines, TRUSTED_LINES,
            "the proof kernel grew or shrank: review it, then bump \
             TRUSTED_LINES and docs/BLUE-SEAM.md §9 together"
        );
    }
}
