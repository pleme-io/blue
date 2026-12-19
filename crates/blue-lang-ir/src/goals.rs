//! V2 of Track V (`docs/RATTLE.md`): proof obligations lifted at the IR.
//!
//! Rattle's law, blue's shape: a partial operation IS an obligation. The
//! operator `+` must prove no overflow, a field read that the field is
//! present — nothing checks at run time; the IR names the goal and a
//! proof value (keiyaku's `proof`) fills it. This pass walks lowered
//! modules and emits the goals, one per partial site, each naming its
//! function — the data keiyaku's `goal`/`unchecked` judge.

use crate::module::{Callee, Inst, Module};

/// One proof obligation: the partial operation, the function it sits in,
/// and the claim that discharges it (keiyaku's `goal(op, claim)` shape).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Goal {
    pub op: &'static str,
    pub function: String,
    pub claim: &'static str,
}

/// The operators that carry an overflow obligation, by the name the
/// resolved tree (and so the IR's builtin callee) spells them.
const OVERFLOW_OPS: &[&str] = &["+", "-", "*"];

/// Every proof obligation the lowered program carries: one `Goal` per
/// partial-operation site, in instruction order. A program with no
/// partial site owes no goal — the absence is a fact about the program,
/// not a failure of the scan (the pass sees the same `Module`s `blue ir`
/// prints, so a wrong empty answer fails the tests that pin `+` and
/// field reads here).
pub fn goals(modules: &[Module]) -> Vec<Goal> {
    let mut out = Vec::new();
    for module in modules {
        for function in &module.functions {
            for block in &function.blocks {
                for inst in &block.insts {
                    if let Some(op) = partial_op(inst) {
                        out.push(Goal {
                            op,
                            function: function.name.clone(),
                            claim: claim_for(op),
                        });
                    }
                }
            }
        }
    }
    out
}

fn partial_op(inst: &Inst) -> Option<&'static str> {
    match inst {
        Inst::Call {
            callee: Callee::Builtin(name),
            ..
        } if OVERFLOW_OPS.contains(&name.as_str()) => Some("overflow"),
        Inst::FieldGet { .. } => Some("field_present"),
        _ => None,
    }
}

fn claim_for(op: &str) -> &'static str {
    match op {
        "overflow" => "the result fits the number range",
        "field_present" => "the record carries the field",
        _ => "the partial operation is total here",
    }
}

impl std::fmt::Display for Goal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "goal {} in {}: {}", self.op, self.function, self.claim)
    }
}
