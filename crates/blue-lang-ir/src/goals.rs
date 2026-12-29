//! Proof obligations lifted at the IR (Track V, `docs/RATTLE.md`; RG.1).
//!
//! A partial operation IS an obligation: a word that can fail on values of
//! the right type owes the claim under which it cannot. [`PARTIAL`] is the
//! one table of those words. A wrong type is not here: it is the check
//! stage's to refuse. A claim is a typed term over the function's values,
//! so an engine reads it and never parses text; [`Goal`] prints as a person
//! reads it.

use crate::module::{Callee, Function, Inst, Module, Terminator, ValueId};

/// What a call owes, by the position of the argument it is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owes {
    /// The result fits an `Int`.
    Fits,
    NonZero(usize),
    /// The list at a position holds at least this many items.
    AtLeast(usize, usize),
    /// The number at a position lies between two bounds, both allowed.
    Within(usize, i64, i64),
    /// Every item of the list at a position is a byte.
    Bytes(usize),
    /// The text at a position reads as this.
    Reads(usize, &'static str),
}

/// Every builtin word that can fail on values of the right type, and what a
/// call of it owes. `tests/goals.rs` runs each row to that failure.
pub const PARTIAL: &[(&str, &[Owes])] = &[
    ("+", &[Owes::Fits]),
    ("-", &[Owes::Fits]),
    ("*", &[Owes::Fits]),
    ("inc", &[Owes::Fits]),
    ("dec", &[Owes::Fits]),
    ("abs", &[Owes::Fits]),
    ("expt", &[Owes::Fits]),
    ("gcd", &[Owes::Fits]),
    ("lcm", &[Owes::Fits]),
    ("floor", &[Owes::Fits]),
    ("ceiling", &[Owes::Fits]),
    ("round", &[Owes::Fits]),
    ("truncate", &[Owes::Fits]),
    ("/", &[Owes::NonZero(1)]),
    ("mod", &[Owes::NonZero(1), Owes::Fits]),
    ("modulo", &[Owes::NonZero(1), Owes::Fits]),
    ("rem", &[Owes::NonZero(1), Owes::Fits]),
    ("unsigned_div", &[Owes::NonZero(1)]),
    ("unsigned_mod", &[Owes::NonZero(1)]),
    ("shift_left", &[Owes::Within(1, 0, 63)]),
    ("shift_right", &[Owes::Within(1, 0, 63)]),
    ("shift_right_logical", &[Owes::Within(1, 0, 63)]),
    ("asin", &[Owes::Within(0, -1, 1)]),
    ("acos", &[Owes::Within(0, -1, 1)]),
    ("range", &[Owes::NonZero(2)]),
    ("bytes_text", &[Owes::Bytes(0)]),
    ("hex_encode", &[Owes::Bytes(0)]),
    ("first", &[Owes::AtLeast(0, 1)]),
    ("last", &[Owes::AtLeast(0, 1)]),
    ("car", &[Owes::AtLeast(0, 1)]),
    ("cdr", &[Owes::AtLeast(0, 1)]),
    ("rest", &[Owes::AtLeast(0, 1)]),
    ("next", &[Owes::AtLeast(0, 1)]),
    ("butlast", &[Owes::AtLeast(0, 1)]),
    ("second", &[Owes::AtLeast(0, 2)]),
    ("third", &[Owes::AtLeast(0, 3)]),
    ("fourth", &[Owes::AtLeast(0, 4)]),
    ("to_int!", &[Owes::Reads(0, "an integer")]),
    ("json_parse", &[Owes::Reads(0, "JSON")]),
    ("json_read", &[Owes::Reads(0, "JSON")]),
    ("json_canonical", &[Owes::Reads(0, "JSON")]),
    ("xml_parse", &[Owes::Reads(0, "XML")]),
];

/// The claim that discharges a goal, over the values of its function.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Claim {
    Fits {
        result: ValueId,
    },
    NonZero {
        value: ValueId,
    },
    AtLeast {
        list: ValueId,
        items: usize,
    },
    Within {
        value: ValueId,
        low: i64,
        high: i64,
    },
    Bytes {
        list: ValueId,
    },
    Reads {
        text: ValueId,
        what: &'static str,
    },
    Has {
        record: ValueId,
        field: String,
    },
    /// No run reaches the `raise` that ends this block.
    Unreached {
        block: usize,
    },
}

impl std::fmt::Display for Claim {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Claim::Fits { .. } => write!(f, "the result fits the number range"),
            Claim::NonZero { .. } => write!(f, "the number is not zero"),
            Claim::AtLeast { items: 1, .. } => write!(f, "the list is not empty"),
            Claim::AtLeast { items, .. } => write!(f, "the list holds at least {items} items"),
            Claim::Within { low, high, .. } => {
                write!(f, "the number is from {low} to {high}")
            }
            Claim::Bytes { .. } => write!(f, "every item is a byte, 0 to 255"),
            Claim::Reads { what, .. } => write!(f, "the text reads as {what}"),
            Claim::Has { field, .. } => write!(f, "the record carries the field `{field}`"),
            Claim::Unreached { .. } => write!(f, "no run reaches this raise"),
        }
    }
}

/// One proof obligation: the kind of partial operation, the word that owes
/// it, the function it sits in, and the claim that discharges it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Goal {
    pub op: &'static str,
    pub word: String,
    pub function: String,
    /// The block of the function it stands in.
    pub block: usize,
    pub claim: Claim,
}

/// Every goal the lowered program owes, in instruction order. A program
/// with no partial site owes none.
#[must_use]
pub fn goals(modules: &[Module]) -> Vec<Goal> {
    modules
        .iter()
        .flat_map(|m| &m.functions)
        .flat_map(goals_of)
        .collect()
}

fn goals_of(function: &Function) -> Vec<Goal> {
    let mut out = Vec::new();
    for (at, block) in function.blocks.iter().enumerate() {
        let goal = |op, word: &str, claim| Goal {
            op,
            word: word.to_string(),
            function: function.name.clone(),
            block: at,
            claim,
        };
        for inst in &block.insts {
            match inst {
                Inst::Call {
                    to,
                    callee: Callee::Builtin(name),
                    args,
                    ..
                } => out.extend(
                    owed(name)
                        .iter()
                        .filter_map(|o| claim_of(*o, *to, args))
                        .map(|(op, claim)| goal(op, name, claim)),
                ),
                Inst::FieldGet { of, field, .. } if field != "nil?" => out.push(goal(
                    "field_present",
                    field,
                    Claim::Has {
                        record: *of,
                        field: field.clone(),
                    },
                )),
                _ => {}
            }
        }
        if matches!(block.term, Terminator::Raise { .. }) {
            out.push(goal(
                "raise_reached",
                "raise",
                Claim::Unreached { block: at },
            ));
        }
    }
    out
}

fn owed(name: &str) -> &'static [Owes] {
    PARTIAL
        .iter()
        .find(|(word, _)| *word == name)
        .map_or(&[], |(_, owes)| owes)
}

fn claim_of(owes: Owes, result: ValueId, args: &[ValueId]) -> Option<(&'static str, Claim)> {
    Some(match owes {
        Owes::Fits => ("overflow", Claim::Fits { result }),
        Owes::NonZero(at) => (
            "nonzero",
            Claim::NonZero {
                value: *args.get(at)?,
            },
        ),
        Owes::AtLeast(at, items) => (
            "nonempty",
            Claim::AtLeast {
                list: *args.get(at)?,
                items,
            },
        ),
        Owes::Within(at, low, high) => (
            "in_range",
            Claim::Within {
                value: *args.get(at)?,
                low,
                high,
            },
        ),
        Owes::Bytes(at) => (
            "in_range",
            Claim::Bytes {
                list: *args.get(at)?,
            },
        ),
        Owes::Reads(at, what) => (
            "reads",
            Claim::Reads {
                text: *args.get(at)?,
                what,
            },
        ),
    })
}

impl std::fmt::Display for Goal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "goal {} in {}: {}", self.op, self.function, self.claim)
    }
}
