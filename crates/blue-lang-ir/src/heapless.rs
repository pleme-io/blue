use std::collections::{BTreeMap, BTreeSet};

use crate::module::{Callee, Const, Function, Inst, Module, Terminator, ValueId};

pub const SCALAR_BUILTINS: &[&str] = &[
    "+", "-", "*", "mod", "<", ">", "<=", ">=", "equal?", "not=", "not", "min", "max", "abs",
    "nil?",
];

pub const LIST_READS: &[(&str, usize)] = &[("nth", 1), ("length", 0), ("first", 0), ("last", 0)];

/// The word that reads a string the zone was given as the list of its
/// characters, a view over the bytes the door laid out, never a copy.
pub const TEXT_VIEW: &str = "chars";

/// Whether a string constant is a scalar in the zone: one character, held
/// as its code point.
#[must_use]
pub fn one_character(s: &str) -> bool {
    let mut cs = s.chars();
    cs.next().is_some() && cs.next().is_none()
}

#[must_use]
pub fn list_position(builtin: &str) -> Option<usize> {
    LIST_READS
        .iter()
        .find(|(name, _)| *name == builtin)
        .map(|(_, at)| *at)
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Violation {
    Allocates {
        function: String,
        what: String,
    },
    Escapes {
        function: String,
        value: ValueId,
        how: String,
    },
    NotScalar {
        function: String,
        builtin: String,
    },
    Seam {
        function: String,
        what: String,
    },
    CallsAValue {
        function: String,
    },
    CallsOutside {
        function: String,
        callee: String,
    },
    Unmodeled {
        function: String,
        what: String,
    },
}

impl Violation {
    #[must_use]
    pub fn function(&self) -> &str {
        match self {
            Violation::Allocates { function, .. }
            | Violation::Escapes { function, .. }
            | Violation::NotScalar { function, .. }
            | Violation::Seam { function, .. }
            | Violation::CallsAValue { function }
            | Violation::CallsOutside { function, .. }
            | Violation::Unmodeled { function, .. } => function,
        }
    }
}

impl std::fmt::Display for Violation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Violation::Allocates { function, what } => {
                write!(f, "{function} allocates {what}")
            }
            Violation::Escapes {
                function,
                value,
                how,
            } => {
                write!(f, "{function}: the frame value v{value} escapes ({how})")
            }
            Violation::NotScalar { function, builtin } => {
                write!(
                    f,
                    "{function} calls `{builtin}`, which is not a scalar operation"
                )
            }
            Violation::Seam { function, what } => write!(f, "{function} crosses a seam: {what}"),
            Violation::CallsAValue { function } => {
                write!(f, "{function} calls a value, whose target is not static")
            }
            Violation::CallsOutside { function, callee } => {
                write!(
                    f,
                    "{function} calls {callee}, which is outside the heapless zone"
                )
            }
            Violation::Unmodeled { function, what } => {
                write!(
                    f,
                    "{function} uses {what}, which the heapless posture does not model"
                )
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Zone {
    pub members: BTreeSet<String>,
    pub refused: BTreeMap<String, Vec<Violation>>,
}

impl Zone {
    #[must_use]
    pub fn admits(&self, function: &str) -> bool {
        self.members.contains(function)
    }
}

#[must_use]
pub fn zone(modules: &[Module]) -> Zone {
    let functions: BTreeMap<&str, &Function> = modules
        .iter()
        .flat_map(|m| m.functions.iter())
        .map(|f| (f.name.as_str(), f))
        .collect();
    let mut refused: BTreeMap<String, Vec<Violation>> = BTreeMap::new();
    let mut calls: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for (name, f) in &functions {
        let (own, callees) = local(f);
        if !own.is_empty() {
            refused.insert((*name).to_string(), own);
        }
        calls.insert(name, callees);
    }
    loop {
        let mut grew = false;
        for (name, callees) in &calls {
            if refused.contains_key(*name) {
                continue;
            }
            let outside: Vec<Violation> = callees
                .iter()
                .filter(|c| !functions.contains_key(c.as_str()) || refused.contains_key(*c))
                .map(|c| Violation::CallsOutside {
                    function: (*name).to_string(),
                    callee: c.clone(),
                })
                .collect();
            if !outside.is_empty() {
                refused.insert((*name).to_string(), outside);
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    let members = functions
        .keys()
        .filter(|n| !refused.contains_key(**n))
        .map(|n| (*n).to_string())
        .collect();
    Zone { members, refused }
}

fn local(f: &Function) -> (Vec<Violation>, BTreeSet<String>) {
    let name = || f.name.clone();
    let mut out = Vec::new();
    let mut callees = BTreeSet::new();
    let records: BTreeSet<ValueId> = f
        .blocks
        .iter()
        .flat_map(|b| b.insts.iter())
        .filter_map(|i| match i {
            Inst::Map { to, .. } | Inst::MakeRecord { to, .. } | Inst::List { to, .. } => Some(*to),
            _ => None,
        })
        .collect();
    let params: BTreeSet<ValueId> = f
        .blocks
        .first()
        .map(|b| b.param_values.iter().copied().collect())
        .unwrap_or_default();
    let lists: BTreeSet<ValueId> = f
        .blocks
        .iter()
        .flat_map(|b| b.insts.iter())
        .filter_map(|i| match i {
            Inst::List { to, .. } => Some(*to),
            Inst::Call {
                to,
                callee: Callee::Builtin(b),
                args,
                ..
            } if b == TEXT_VIEW && args.len() == 1 && params.contains(&args[0]) => Some(*to),
            _ => None,
        })
        .collect();
    if !f.captures.is_empty() {
        out.push(Violation::Allocates {
            function: name(),
            what: "a closure environment".to_string(),
        });
    }
    if f.blocks.iter().any(|b| b.catch.is_some()) {
        out.push(Violation::Unmodeled {
            function: name(),
            what: "a rescue".to_string(),
        });
    }
    for block in &f.blocks {
        for inst in &block.insts {
            match inst {
                Inst::Const { value, .. } => match value {
                    Const::Int(_) | Const::Bool(_) | Const::Nil => {}
                    Const::Str(s) if one_character(s) => {}
                    Const::Str(_) => out.push(Violation::Allocates {
                        function: name(),
                        what: "a string".to_string(),
                    }),
                    Const::Quoted(_) => out.push(Violation::Allocates {
                        function: name(),
                        what: "a quoted form".to_string(),
                    }),
                    Const::Float(_) => out.push(Violation::Unmodeled {
                        function: name(),
                        what: "a float".to_string(),
                    }),
                    Const::Sym(_) | Const::Keyword(_) => out.push(Violation::Unmodeled {
                        function: name(),
                        what: "a symbol or keyword".to_string(),
                    }),
                },
                Inst::List { .. } => {}
                Inst::MakeClosure { .. } => out.push(Violation::Allocates {
                    function: name(),
                    what: "a closure".to_string(),
                }),
                Inst::Global {
                    name: global, kind, ..
                } => out.push(Violation::Unmodeled {
                    function: name(),
                    what: format!("the {} `{global}` read as a value", kind.name()),
                }),
                Inst::Map { .. } | Inst::MakeRecord { .. } => {}
                Inst::FieldGet { of, field, .. } if field != "nil?" && !records.contains(of) => {
                    out.push(Violation::Unmodeled {
                        function: name(),
                        what: format!("the field {field} of a value it did not make"),
                    });
                }
                Inst::FieldGet { .. } => {}
                Inst::TagIs { .. } => out.push(Violation::Unmodeled {
                    function: name(),
                    what: "a union tag test".to_string(),
                }),
                Inst::Call { callee, args, .. } => match callee {
                    Callee::Builtin(b) if SCALAR_BUILTINS.contains(&b.as_str()) => {}
                    Callee::Builtin(b) if b == TEXT_VIEW => {
                        if !args.first().is_some_and(|v| params.contains(v)) || args.len() != 1 {
                            out.push(Violation::Unmodeled {
                                function: name(),
                                what: format!("`{b}` of a string it was not given"),
                            });
                        }
                    }
                    Callee::Builtin(b) if list_position(b).is_some() => {
                        let made = list_position(b)
                            .and_then(|at| args.get(at))
                            .is_some_and(|v| lists.contains(v) || params.contains(v));
                        if !made {
                            out.push(Violation::Unmodeled {
                                function: name(),
                                what: format!("`{b}` of a list it did not make"),
                            });
                        }
                    }
                    Callee::Builtin(b) => out.push(Violation::NotScalar {
                        function: name(),
                        builtin: b.clone(),
                    }),
                    Callee::Fun(g) => {
                        callees.insert(g.clone());
                    }
                    Callee::Value(_) => out.push(Violation::CallsAValue { function: name() }),
                },
                Inst::SeamCall { seam, .. } => out.push(Violation::Seam {
                    function: name(),
                    what: format!("{seam:?}"),
                }),
            }
        }
        match &block.term {
            Terminator::Ret { .. } | Terminator::Jump { .. } | Terminator::Branch { .. } => {}
            Terminator::SwitchTag { .. } => out.push(Violation::Unmodeled {
                function: name(),
                what: "a union switch".to_string(),
            }),
            Terminator::Raise { .. } => out.push(Violation::Unmodeled {
                function: name(),
                what: "a raise".to_string(),
            }),
            Terminator::Refused { what } => out.push(Violation::Unmodeled {
                function: name(),
                what: what.clone(),
            }),
        }
    }
    out.extend(escapes(f, &records, &lists));
    (out, callees)
}

fn escapes(f: &Function, records: &BTreeSet<ValueId>, lists: &BTreeSet<ValueId>) -> Vec<Violation> {
    let mut out = Vec::new();
    let mut flag = |v: &ValueId, how: &str| {
        if records.contains(v) {
            out.push(Violation::Escapes {
                function: f.name.clone(),
                value: *v,
                how: how.to_string(),
            });
        }
    };
    for block in &f.blocks {
        for inst in &block.insts {
            match inst {
                Inst::List { items, .. } => items.iter().for_each(|v| flag(v, "a list item")),
                Inst::Map { pairs, .. } => {
                    pairs.iter().for_each(|(_, v)| flag(v, "a record field"))
                }
                Inst::MakeRecord { fields, .. } => {
                    fields.iter().for_each(|(_, v)| flag(v, "a record field"));
                }
                Inst::Call {
                    args,
                    callee: Callee::Builtin(b),
                    ..
                } if list_position(b).is_some() => {
                    let at = list_position(b);
                    args.iter()
                        .enumerate()
                        .filter(|(i, _)| Some(*i) != at)
                        .for_each(|(_, v)| flag(v, "a call argument"));
                }
                Inst::Call {
                    args,
                    callee: Callee::Fun(_),
                    ..
                } => args
                    .iter()
                    .filter(|v| !lists.contains(v))
                    .for_each(|v| flag(v, "a call argument")),
                Inst::Call { args, callee, .. } | Inst::SeamCall { args, callee, .. } => {
                    args.iter().for_each(|v| flag(v, "a call argument"));
                    if let Callee::Value(v) = callee {
                        flag(v, "called");
                    }
                }
                Inst::MakeClosure { captures, .. } => {
                    captures.iter().for_each(|(_, v)| flag(v, "a capture"));
                }
                Inst::TagIs { of, .. } => flag(of, "a tag test"),
                Inst::FieldGet { of, field, .. } if field == "nil?" => flag(of, "a nil test"),
                Inst::Const { .. } | Inst::FieldGet { .. } | Inst::Global { .. } => {}
            }
        }
        match &block.term {
            Terminator::Ret { value } => flag(value, "returned"),
            Terminator::Jump { args, .. } => args.iter().for_each(|v| flag(v, "a join")),
            Terminator::Branch {
                cond,
                then,
                otherwise,
            } => {
                flag(cond, "a branch condition");
                then.1
                    .iter()
                    .chain(otherwise.1.iter())
                    .for_each(|v| flag(v, "a join"));
            }
            Terminator::SwitchTag { subject, .. } => flag(subject, "a switch subject"),
            Terminator::Raise { args, .. } => args.iter().for_each(|a| flag(a, "raised")),
            Terminator::Refused { .. } => {}
        }
    }
    out
}
