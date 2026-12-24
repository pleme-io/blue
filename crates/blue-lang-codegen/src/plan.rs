//! The backend-neutral schedule of one named function: every IR value is a
//! slot holding a handle into the running program's frame, and every
//! operation is a call into the program through one of three host entries.
//! Cranelift (B4) and LLVM (B5) emit the same plan, so what a function means
//! and what it declines are decided here once.

use std::collections::{BTreeMap, BTreeSet};

use blue_lang_ir::module::{
    Callee, Const, Function, GlobalKind, Inst, Module, SeamKind, Terminator, ValueId,
};
use blue_lang_waku::Capability;
use tatara_lisp::Span;

use crate::Refusal;

pub type Slot = usize;

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Word(usize),
    First,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    pub target: Target,
    pub at: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Const {
        to: Slot,
        k: usize,
    },
    Apply {
        to: Slot,
        site: usize,
        args: Vec<Slot>,
    },
    Truthy {
        to: Slot,
        of: Slot,
    },
    Word {
        to: Slot,
        word: usize,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    pub block: usize,
    pub moves: Vec<(Slot, Slot)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Exit {
    Ret(Slot),
    Goto(Edge),
    If {
        flag: Slot,
        then: Edge,
        otherwise: Edge,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub ops: Vec<Op>,
    pub exit: Exit,
    /// Where an op that raises sends the caught value: the handler block
    /// and the slot its one parameter lives in. `None` returns raised.
    pub catch: Option<(usize, Slot)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub name: String,
    pub slots: usize,
    pub params: Vec<Slot>,
    pub blocks: Vec<Block>,
    pub words: Vec<String>,
    pub consts: Vec<Const>,
    pub sites: Vec<Site>,
}

impl Plan {
    #[must_use]
    pub fn arity(&self) -> usize {
        self.params.len()
    }

    #[must_use]
    pub fn applies(&self) -> impl Iterator<Item = (&Op, usize)> {
        self.blocks
            .iter()
            .flat_map(|b| b.ops.iter())
            .filter_map(|o| match o {
                Op::Apply { args, .. } => Some((o, args.len())),
                _ => None,
            })
    }

    pub fn of(modules: &[Module], name: &str) -> Result<Plan, Refusal> {
        Self::held(modules, name, &BTreeSet::new())
    }

    /// [`Plan::of`] for a run that withholds `withheld`: a function that
    /// calls or reads a host word under one of them is refused, so no stub
    /// for it is ever emitted, and the call runs where the run's frame
    /// answers it.
    pub fn held(
        modules: &[Module],
        name: &str,
        withheld: &BTreeSet<Capability>,
    ) -> Result<Plan, Refusal> {
        let f = modules
            .iter()
            .flat_map(|m| m.functions.iter())
            .find(|f| f.name == name)
            .ok_or_else(|| Refusal(format!("{name} is not lowered")))?;
        if f.blocks.is_empty() {
            return Err(Refusal(format!("{name} has no blocks")));
        }
        if f.rest {
            return Err(Refusal(format!("{name} collects a rest parameter")));
        }
        refuse_unmodeled(f)?;
        refuse_withheld(f, withheld)?;
        Builder::new(modules, f).build()
    }
}

struct Builder<'m> {
    modules: &'m [Module],
    f: &'m Function,
    slot: BTreeMap<ValueId, Slot>,
    slots: usize,
    blocks: Vec<Option<Block>>,
    words: Vec<String>,
    word_at: BTreeMap<String, usize>,
    consts: Vec<Const>,
    sites: Vec<Site>,
    catch: Option<(usize, Slot)>,
}

impl<'m> Builder<'m> {
    fn new(modules: &'m [Module], f: &'m Function) -> Self {
        let slot: BTreeMap<ValueId, Slot> = values_of(f)
            .into_iter()
            .enumerate()
            .map(|(n, v)| (v, n))
            .collect();
        let slots = slot.len();
        Builder {
            modules,
            f,
            slot,
            slots,
            blocks: f.blocks.iter().map(|_| None).collect(),
            words: Vec::new(),
            word_at: BTreeMap::new(),
            consts: Vec::new(),
            sites: Vec::new(),
            catch: None,
        }
    }

    fn s(&self, v: &ValueId) -> Slot {
        self.slot[v]
    }

    fn fresh(&mut self) -> Slot {
        self.slots += 1;
        self.slots - 1
    }

    fn word(&mut self, name: &str) -> usize {
        if let Some(i) = self.word_at.get(name) {
            return *i;
        }
        self.words.push(name.to_string());
        self.word_at.insert(name.to_string(), self.words.len() - 1);
        self.words.len() - 1
    }

    fn constant(&mut self, ops: &mut Vec<Op>, c: Const) -> Slot {
        self.consts.push(c);
        let to = self.fresh();
        ops.push(Op::Const {
            to,
            k: self.consts.len() - 1,
        });
        to
    }

    fn apply(&mut self, ops: &mut Vec<Op>, to: Slot, target: Target, at: Span, args: Vec<Slot>) {
        self.sites.push(Site { target, at });
        ops.push(Op::Apply {
            to,
            site: self.sites.len() - 1,
            args,
        });
    }

    fn edge(&self, block: usize, args: &[ValueId]) -> Edge {
        Edge {
            block,
            moves: self.f.blocks[block]
                .param_values
                .iter()
                .zip(args)
                .map(|(p, a)| (self.s(p), self.s(a)))
                .collect(),
        }
    }

    fn span(&self, v: &ValueId) -> Span {
        self.f.spans.get(v).copied().unwrap_or_else(Span::synthetic)
    }

    fn build(mut self) -> Result<Plan, Refusal> {
        let f = self.f;
        for (bi, b) in f.blocks.iter().enumerate() {
            self.catch = match b.catch {
                None => None,
                Some(h) => {
                    let handler = f.blocks.get(h as usize).ok_or_else(|| {
                        Refusal(format!("{} catches into a missing block", f.name))
                    })?;
                    let [param] = handler.param_values.as_slice() else {
                        return Err(Refusal(format!(
                            "{} catches into a block without one parameter",
                            f.name
                        )));
                    };
                    Some((h as usize, self.s(param)))
                }
            };
            let mut ops = Vec::new();
            for inst in &b.insts {
                self.inst(&mut ops, inst)?;
            }
            let exit = self.exit(&mut ops, &b.term)?;
            self.blocks[bi] = Some(Block {
                ops,
                exit,
                catch: self.catch,
            });
        }
        let blocks = self
            .blocks
            .into_iter()
            .map(|b| b.ok_or_else(|| Refusal(format!("{} left a block unplanned", f.name))))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Plan {
            name: f.name.clone(),
            slots: self.slots,
            params: f.blocks[0]
                .param_values
                .iter()
                .map(|p| self.slot[p])
                .collect(),
            blocks,
            words: self.words,
            consts: self.consts,
            sites: self.sites,
        })
    }

    fn inst(&mut self, ops: &mut Vec<Op>, inst: &Inst) -> Result<(), Refusal> {
        let to = self.s(&defined(inst));
        let at = self.span(&defined(inst));
        match inst {
            Inst::Const { value, .. } => {
                self.consts.push(value.clone());
                ops.push(Op::Const {
                    to,
                    k: self.consts.len() - 1,
                });
            }
            Inst::List { items, .. } => {
                let args = items.iter().map(|i| self.s(i)).collect();
                let w = self.word("list");
                self.apply(ops, to, Target::Word(w), at, args);
            }
            Inst::Map { pairs, .. } => {
                let mut args = Vec::new();
                for (k, v) in pairs {
                    args.push(self.constant(ops, Const::Keyword(k.clone())));
                    args.push(self.s(v));
                }
                let w = self.word(blue_lang_syntax::LOWERED_MAP);
                self.apply(ops, to, Target::Word(w), at, args);
            }
            Inst::Call { callee, args, .. } | Inst::SeamCall { callee, args, .. } => {
                let mut handles = Vec::new();
                let target = match callee {
                    Callee::Fun(key) | Callee::Builtin(key) => Target::Word(self.word(key)),
                    Callee::Value(c) => {
                        handles.push(self.s(c));
                        Target::First
                    }
                };
                handles.extend(args.iter().map(|a| self.s(a)));
                self.apply(ops, to, target, at, handles);
            }
            Inst::MakeRecord { record, fields, .. } => {
                let args = fields.iter().map(|(_, v)| self.s(v)).collect();
                let w = self.word(record_key(self.modules, record)?);
                self.apply(ops, to, Target::Word(w), at, args);
            }
            Inst::FieldGet {
                of, field, word, ..
            } => {
                let subject = self.s(of);
                let key = self.constant(ops, Const::Keyword(field.clone()));
                let w = self.word(word);
                self.apply(ops, to, Target::Word(w), at, vec![subject, key]);
            }
            Inst::TagIs { of, word, .. } => {
                let subject = self.s(of);
                let w = self.word(word);
                self.apply(ops, to, Target::Word(w), at, vec![subject]);
            }
            Inst::MakeClosure { .. } => {
                return Err(Refusal(format!("{} makes a closure", self.f.name)))
            }
            Inst::Global { name, .. } => {
                let word = self.word(name);
                ops.push(Op::Word { to, word });
            }
        }
        Ok(())
    }

    fn exit(&mut self, ops: &mut Vec<Op>, term: &Terminator) -> Result<Exit, Refusal> {
        let name = &self.f.name;
        Ok(match term {
            Terminator::Ret { value } => Exit::Ret(self.s(value)),
            Terminator::Jump { to, args } => Exit::Goto(self.edge(*to as usize, args)),
            Terminator::Branch {
                cond,
                then,
                otherwise,
            } => {
                let flag = self.fresh();
                ops.push(Op::Truthy {
                    to: flag,
                    of: self.s(cond),
                });
                Exit::If {
                    flag,
                    then: self.edge(then.0 as usize, &then.1),
                    otherwise: self.edge(otherwise.0 as usize, &otherwise.1),
                }
            }
            Terminator::SwitchTag {
                subject,
                arms,
                tests,
                otherwise,
            } => {
                if tests.len() != arms.len() {
                    return Err(Refusal(format!(
                        "{name} has a case whose arms and tests differ in number"
                    )));
                }
                let otherwise =
                    otherwise.ok_or_else(|| Refusal(format!("{name} has a case with no else")))?;
                let at = self.span(subject);
                let subject = self.s(subject);
                let chain: Vec<(usize, String)> = arms
                    .iter()
                    .map(|(_, b)| *b as usize)
                    .zip(tests.iter().cloned())
                    .collect();
                if chain.is_empty() {
                    return Ok(Exit::Goto(Edge {
                        block: otherwise as usize,
                        moves: Vec::new(),
                    }));
                }
                let extra: Vec<usize> = (1..chain.len())
                    .map(|_| {
                        self.blocks.push(None);
                        self.blocks.len() - 1
                    })
                    .collect();
                let mut first = None;
                for (i, (arm, test)) in chain.iter().enumerate() {
                    let next = extra.get(i).copied().unwrap_or(otherwise as usize);
                    if i == 0 {
                        first = Some(self.test(ops, subject, test, at, *arm, next));
                    } else {
                        let mut tail = Vec::new();
                        let exit = self.test(&mut tail, subject, test, at, *arm, next);
                        self.blocks[extra[i - 1]] = Some(Block {
                            ops: tail,
                            exit,
                            catch: self.catch,
                        });
                    }
                }
                first.expect("a case with arms tests its first")
            }
            Terminator::Raise { args, site, at } => {
                let mut handles = Vec::new();
                let word = match site {
                    Some(s) => {
                        handles.push(self.constant(ops, Const::Str(s.clone())));
                        blue_lang_runtime::errors::RAISE_AT
                    }
                    None => "raise",
                };
                handles.extend(args.iter().map(|a| self.s(a)));
                let w = self.word(word);
                let to = self.fresh();
                self.apply(ops, to, Target::Word(w), *at, handles);
                Exit::Ret(to)
            }
            Terminator::Refused { what } => {
                return Err(Refusal(format!("{name} has a refused path: {what}")))
            }
        })
    }

    fn test(
        &mut self,
        ops: &mut Vec<Op>,
        subject: Slot,
        test: &str,
        at: Span,
        arm: usize,
        otherwise: usize,
    ) -> Exit {
        let w = self.word(test);
        let tested = self.fresh();
        self.apply(ops, tested, Target::Word(w), at, vec![subject]);
        let flag = self.fresh();
        ops.push(Op::Truthy {
            to: flag,
            of: tested,
        });
        Exit::If {
            flag,
            then: Edge {
                block: arm,
                moves: Vec::new(),
            },
            otherwise: Edge {
                block: otherwise,
                moves: Vec::new(),
            },
        }
    }
}

fn record_key<'m>(modules: &'m [Module], name: &str) -> Result<&'m str, Refusal> {
    let keys: Vec<&str> = modules
        .iter()
        .flat_map(|m| m.records.iter())
        .filter(|r| r.name == name)
        .map(|r| r.key.as_str())
        .collect();
    match keys.as_slice() {
        [key] => Ok(key),
        [] => Err(Refusal(format!("no record `{name}` is declared"))),
        _ => Err(Refusal(format!(
            "record `{name}` is declared {} times",
            keys.len()
        ))),
    }
}

fn values_of(f: &Function) -> BTreeSet<ValueId> {
    let mut all = BTreeSet::new();
    for b in &f.blocks {
        all.extend(b.param_values.iter().copied());
        for i in &b.insts {
            all.insert(defined(i));
            all.extend(used(i));
        }
        match &b.term {
            Terminator::Ret { value } => {
                all.insert(*value);
            }
            Terminator::Jump { args, .. } => all.extend(args.iter().copied()),
            Terminator::Branch {
                cond,
                then,
                otherwise,
            } => {
                all.insert(*cond);
                all.extend(then.1.iter().chain(otherwise.1.iter()).copied());
            }
            Terminator::SwitchTag { subject, .. } => {
                all.insert(*subject);
            }
            Terminator::Raise { args, .. } => all.extend(args.iter().copied()),
            Terminator::Refused { .. } => {}
        }
    }
    all
}

fn defined(i: &Inst) -> ValueId {
    match i {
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
    }
}

fn used(i: &Inst) -> Vec<ValueId> {
    match i {
        Inst::Const { .. } | Inst::Global { .. } => Vec::new(),
        Inst::List { items, .. } => items.clone(),
        Inst::Map { pairs, .. } => pairs.iter().map(|p| p.1).collect(),
        Inst::Call { callee, args, .. } | Inst::SeamCall { callee, args, .. } => {
            let mut v = args.clone();
            if let Callee::Value(c) = callee {
                v.push(*c);
            }
            v
        }
        Inst::MakeRecord { fields, .. } => fields.iter().map(|f| f.1).collect(),
        Inst::FieldGet { of, .. } | Inst::TagIs { of, .. } => vec![*of],
        Inst::MakeClosure { captures, .. } => captures.iter().map(|c| c.1).collect(),
    }
}

fn refuse_withheld(f: &Function, withheld: &BTreeSet<Capability>) -> Result<(), Refusal> {
    let mut reached = f
        .blocks
        .iter()
        .flat_map(|b| &b.insts)
        .filter_map(|i| match i {
            Inst::SeamCall {
                seam: SeamKind::Host { capability },
                callee: Callee::Builtin(word),
                ..
            } => Some((word.as_str(), *capability)),
            Inst::Global {
                name,
                kind: GlobalKind::Word,
                ..
            } => blue_lang_runtime::reach::host_capability(name).map(|c| (name.as_str(), c)),
            _ => None,
        });
    match reached.find(|(_, capability)| withheld.contains(capability)) {
        Some((word, capability)) => Err(Refusal(format!(
            "{} reaches `{word}`, under {}, which this run withholds: no host stub is emitted",
            f.name,
            capability.label()
        ))),
        None => Ok(()),
    }
}

fn refuse_unmodeled(f: &Function) -> Result<(), Refusal> {
    for b in &f.blocks {
        for i in &b.insts {
            match i {
                Inst::MakeClosure { .. } => {
                    return Err(Refusal(format!("{} makes a closure", f.name)))
                }
                Inst::Const {
                    value: Const::Quoted(_),
                    ..
                } => return Err(Refusal(format!("{} quotes data", f.name))),
                Inst::SeamCall {
                    seam: SeamKind::Posture { .. } | SeamKind::Checked { .. },
                    ..
                } => {
                    return Err(Refusal(format!(
                        "{} crosses a posture or check seam",
                        f.name
                    )))
                }
                Inst::SeamCall {
                    callee: Callee::Fun(_) | Callee::Value(_),
                    ..
                } => return Err(Refusal(format!("{} calls a host seam by value", f.name))),
                _ => {}
            }
        }
        match &b.term {
            Terminator::Refused { what } => {
                return Err(Refusal(format!("{} has a refused path: {what}", f.name)))
            }
            Terminator::SwitchTag {
                otherwise: None, ..
            } => return Err(Refusal(format!("{} has a case with no else", f.name))),
            _ => {}
        }
    }
    Ok(())
}
