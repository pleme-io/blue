use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use blue_lang_ir::heapless::{self, Zone};
use blue_lang_ir::module::{Callee, Const, Function, Inst, Module, Terminator, ValueId};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{
    types, AbiParam, BlockArg, InstBuilder, MemFlags, StackSlotData, StackSlotKind, TrapCode,
};
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{DataDescription, DataId, FuncId, Linkage, Module as _};

use crate::Refusal;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Int,
    Bool,
    Nil,
    Char,
}

/// A scalar in the zone. A `Char` is a one-character string: the zone holds
/// its code point, and it leaves the zone as the same one-character string.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    Int(i64),
    Bool(bool),
    Nil,
    Char(char),
}

/// An argument at the zone's door: a scalar, or a string the door lays out
/// as its code points for the call, which the zone reads and never keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arg<'a> {
    Word(Word),
    Text(&'a str),
}

impl Word {
    #[must_use]
    pub fn kind(self) -> Kind {
        match self {
            Word::Int(_) => Kind::Int,
            Word::Bool(_) => Kind::Bool,
            Word::Nil => Kind::Nil,
            Word::Char(_) => Kind::Char,
        }
    }

    fn bits(self) -> i64 {
        match self {
            Word::Int(i) => i,
            Word::Bool(b) => i64::from(b),
            Word::Nil => 0,
            Word::Char(c) => i64::from(u32::from(c)),
        }
    }

    fn of(kind: Kind, bits: i64) -> Self {
        match kind {
            Kind::Int => Word::Int(bits),
            Kind::Bool => Word::Bool(bits != 0),
            Kind::Nil => Word::Nil,
            Kind::Char => Word::Char(
                u32::try_from(bits)
                    .ok()
                    .and_then(char::from_u32)
                    .unwrap_or(char::REPLACEMENT_CHARACTER),
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Overflow,
    DivisionByZero,
    Depth,
    Index,
}

impl Fault {
    const fn code(self) -> i64 {
        match self {
            Fault::Overflow => 1,
            Fault::DivisionByZero => 2,
            Fault::Depth => 3,
            Fault::Index => 4,
        }
    }

    const fn from_code(code: i64) -> Option<Self> {
        match code {
            1 => Some(Fault::Overflow),
            2 => Some(Fault::DivisionByZero),
            3 => Some(Fault::Depth),
            4 => Some(Fault::Index),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub enum Answer {
    Native(Word),
    Declined(Fault),
    Refused(Refusal),
}

pub const DEPTH: i64 = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Param {
    Scalar(Kind),
    List { len: i64, of: Option<Kind> },
    Text { len: i64 },
}

type Instance = (String, Vec<Param>);

#[derive(Clone, Debug, PartialEq)]
enum Shape {
    Scalar(Kind),
    Record(Vec<(String, ValueId)>),
    List(Vec<ValueId>),
    Borrowed { len: i64, of: Option<Kind> },
    Text { len: i64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Read {
    Item(ValueId),
    Nil,
    Length(i64),
    At { list: ValueId, at: i64 },
    Indexed { list: ValueId, len: i64 },
    Alias(ValueId),
}

struct Analysis {
    order: Vec<usize>,
    shapes: BTreeMap<ValueId, Shape>,
    reads: BTreeMap<ValueId, Read>,
    indexed: BTreeSet<ValueId>,
    reachable: BTreeSet<usize>,
    ret: Option<Kind>,
    callees: BTreeSet<Instance>,
}

fn successors(term: &Terminator) -> Vec<usize> {
    match term {
        Terminator::Jump { to, .. } => vec![*to as usize],
        Terminator::Branch {
            then, otherwise, ..
        } => vec![then.0 as usize, otherwise.0 as usize],
        Terminator::SwitchTag {
            arms, otherwise, ..
        } => arms
            .iter()
            .map(|(_, b)| *b as usize)
            .chain(otherwise.iter().map(|b| *b as usize))
            .collect(),
        _ => Vec::new(),
    }
}

fn order(f: &Function) -> Result<Vec<usize>, Refusal> {
    let mut state = vec![0u8; f.blocks.len()];
    let mut post = Vec::with_capacity(f.blocks.len());
    let mut stack: Vec<(usize, usize)> = vec![(0, 0)];
    state[0] = 1;
    while let Some((b, i)) = stack.pop() {
        let next = successors(&f.blocks[b].term);
        if let Some(&s) = next.get(i) {
            stack.push((b, i + 1));
            match state.get(s) {
                None => return Err(refuse(f, format!("an edge to b{s}, which does not exist"))),
                Some(0) => {
                    state[s] = 1;
                    stack.push((s, 0));
                }
                Some(1) => return Err(refuse(f, format!("a loop from b{b} back to b{s}"))),
                _ => {}
            }
        } else {
            state[b] = 2;
            post.push(b);
        }
    }
    post.reverse();
    Ok(post)
}

fn refuse(f: &Function, why: impl std::fmt::Display) -> Refusal {
    Refusal(format!("{}: {why}", f.name))
}

fn join(f: &Function, into: &mut Option<Kind>, k: Option<Kind>) -> Result<(), Refusal> {
    match (*into, k) {
        (_, None) => Ok(()),
        (None, Some(k)) => {
            *into = Some(k);
            Ok(())
        }
        (Some(a), Some(b)) if a == b => Ok(()),
        (Some(a), Some(b)) => Err(refuse(f, format!("a join of {a:?} and {b:?}"))),
    }
}

fn scalar(
    shapes: &BTreeMap<ValueId, Shape>,
    f: &Function,
    v: ValueId,
) -> Result<Option<Kind>, Refusal> {
    match shapes.get(&v) {
        None => Ok(None),
        Some(Shape::Scalar(k)) => Ok(Some(*k)),
        Some(Shape::Record(_)) => Err(refuse(
            f,
            format!("v{v} is a record where a scalar is read"),
        )),
        Some(Shape::List(_) | Shape::Borrowed { .. }) => {
            Err(refuse(f, format!("v{v} is a list where a scalar is read")))
        }
        Some(Shape::Text { .. }) => Err(refuse(
            f,
            format!("v{v} is a string where a scalar is read"),
        )),
    }
}

/// The scalar a constant is in the zone: a one-character string is a
/// `Char`; any other string, a float, a symbol or a quoted form is none.
fn constant(value: &Const) -> Option<(Kind, i64)> {
    match value {
        Const::Int(i) => Some((Kind::Int, *i)),
        Const::Bool(b) => Some((Kind::Bool, i64::from(*b))),
        Const::Nil => Some((Kind::Nil, 0)),
        Const::Str(s) => {
            let mut cs = s.chars();
            match (cs.next(), cs.next()) {
                (Some(c), None) => Some((Kind::Char, i64::from(u32::from(c)))),
                _ => None,
            }
        }
        _ => None,
    }
}

fn param_of(
    shapes: &BTreeMap<ValueId, Shape>,
    f: &Function,
    v: ValueId,
) -> Result<Option<Param>, Refusal> {
    match shapes.get(&v) {
        Some(Shape::List(items)) => {
            let mut of = None;
            for item in items {
                match scalar(shapes, f, *item)? {
                    Some(k) => join(f, &mut of, Some(k))?,
                    None => return Ok(None),
                }
            }
            let len = i64::try_from(items.len()).map_err(|_| refuse(f, "a list too long"))?;
            Ok(Some(Param::List { len, of }))
        }
        Some(Shape::Borrowed { len, of }) => Ok(Some(Param::List { len: *len, of: *of })),
        Some(Shape::Text { len }) => Ok(Some(Param::Text { len: *len })),
        _ => Ok(scalar(shapes, f, v)?.map(Param::Scalar)),
    }
}

fn list_read(
    f: &Function,
    shapes: &BTreeMap<ValueId, Shape>,
    ints: &BTreeMap<ValueId, i64>,
    name: &str,
    args: &[ValueId],
) -> Result<(Read, Option<Shape>), Refusal> {
    let at = heapless::list_position(name).ok_or_else(|| refuse(f, format!("`{name}`")))?;
    if args.len() != if name == "nth" { 2 } else { 1 } {
        return Err(refuse(f, format!("`{name}` with {} arguments", args.len())));
    }
    let list = args[at];
    if let Some(Shape::Text { len }) = shapes.get(&list) {
        return match name {
            "length" => Ok((Read::Length(*len), Some(Shape::Scalar(Kind::Int)))),
            _ => Err(refuse(
                f,
                format!("`{name}` of a string; the zone reads a string through `chars`"),
            )),
        };
    }
    if let Some(Shape::Borrowed { len, of }) = shapes.get(&list) {
        return borrowed_read(f, shapes, ints, name, args, list, *len, *of);
    }
    let Some(Shape::List(items)) = shapes.get(&list) else {
        return Err(refuse(
            f,
            format!("`{name}` of v{list}, not a list made here"),
        ));
    };
    let len = i64::try_from(items.len()).map_err(|_| refuse(f, "a list too long"))?;
    let item = |i: usize| (Read::Item(items[i]), shapes.get(&items[i]).cloned());
    match name {
        "length" => Ok((Read::Length(len), Some(Shape::Scalar(Kind::Int)))),
        "first" | "last" if items.is_empty() => {
            Err(refuse(f, format!("`{name}` of an empty list raises")))
        }
        "first" => Ok(item(0)),
        "last" => Ok(item(items.len() - 1)),
        _ => {
            let index = args[0];
            match scalar(shapes, f, index)? {
                Some(Kind::Int) | None => {}
                Some(other) => return Err(refuse(f, format!("`nth` at a {other:?}"))),
            }
            if let Some(i) = ints.get(&index) {
                return Ok(
                    match usize::try_from(*i).ok().filter(|i| *i < items.len()) {
                        Some(i) => item(i),
                        None => (Read::Nil, Some(Shape::Scalar(Kind::Nil))),
                    },
                );
            }
            if items.is_empty() {
                return Ok((Read::Nil, Some(Shape::Scalar(Kind::Nil))));
            }
            let mut k = None;
            for v in items {
                match shapes.get(v) {
                    Some(Shape::Scalar(x)) => join(f, &mut k, Some(*x))?,
                    _ => return Err(refuse(f, format!("`nth` over v{v}, not a scalar"))),
                }
            }
            Ok((Read::Indexed { list, len }, k.map(Shape::Scalar)))
        }
    }
}

fn builtin_kind(f: &Function, name: &str, args: &[Option<Kind>]) -> Result<Option<Kind>, Refusal> {
    let arity = |n: usize| {
        if args.len() == n {
            Ok(())
        } else {
            Err(refuse(f, format!("`{name}` with {} arguments", args.len())))
        }
    };
    let all = |want: Kind| args.iter().all(|a| a.is_none_or(|k| k == want));
    let known = args.iter().all(Option::is_some);
    match name {
        "+" | "-" | "*" | "mod" | "min" | "max" | "<" | ">" | "<=" | ">=" => {
            arity(2)?;
            if !all(Kind::Int) {
                return Err(refuse(f, format!("`{name}` of {args:?}")));
            }
            let out = if matches!(name, "<" | ">" | "<=" | ">=") {
                Kind::Bool
            } else {
                Kind::Int
            };
            Ok(known.then_some(out))
        }
        "abs" => {
            arity(1)?;
            if !all(Kind::Int) {
                return Err(refuse(f, format!("`abs` of {args:?}")));
            }
            Ok(known.then_some(Kind::Int))
        }
        "equal?" | "not=" => {
            arity(2)?;
            Ok(known.then_some(Kind::Bool))
        }
        "not" | "nil?" => {
            arity(1)?;
            Ok(known.then_some(Kind::Bool))
        }
        other => Err(refuse(
            f,
            format!("the builtin `{other}` is outside the heapless zone"),
        )),
    }
}

#[allow(clippy::too_many_arguments)]
fn borrowed_read(
    f: &Function,
    shapes: &BTreeMap<ValueId, Shape>,
    ints: &BTreeMap<ValueId, i64>,
    name: &str,
    args: &[ValueId],
    list: ValueId,
    len: i64,
    of: Option<Kind>,
) -> Result<(Read, Option<Shape>), Refusal> {
    let item = of.map(Shape::Scalar);
    match name {
        "length" => Ok((Read::Length(len), Some(Shape::Scalar(Kind::Int)))),
        "first" | "last" if len == 0 => Err(refuse(f, format!("`{name}` of an empty list raises"))),
        "first" => Ok((Read::At { list, at: 0 }, item)),
        "last" => Ok((Read::At { list, at: len - 1 }, item)),
        _ => {
            let index = args[0];
            match scalar(shapes, f, index)? {
                Some(Kind::Int) | None => {}
                Some(other) => return Err(refuse(f, format!("`nth` at a {other:?}"))),
            }
            match ints.get(&index) {
                Some(i) if (0..len).contains(i) => Ok((Read::At { list, at: *i }, item)),
                Some(_) => Ok((Read::Nil, Some(Shape::Scalar(Kind::Nil)))),
                None if len == 0 => Ok((Read::Nil, Some(Shape::Scalar(Kind::Nil)))),
                None => Ok((Read::Indexed { list, len }, item)),
            }
        }
    }
}

fn analyze(
    f: &Function,
    params: &[Param],
    rets: &BTreeMap<Instance, Option<Kind>>,
    zone: &Zone,
) -> Result<Analysis, Refusal> {
    let Some(entry) = f.blocks.first() else {
        return Err(refuse(f, "no blocks"));
    };
    if entry.param_values.len() != params.len() {
        return Err(refuse(
            f,
            format!(
                "{} parameters, called with {}",
                entry.param_values.len(),
                params.len()
            ),
        ));
    }
    let order = order(f)?;
    let mut known: BTreeMap<ValueId, bool> = BTreeMap::new();
    let mut ints: BTreeMap<ValueId, i64> = BTreeMap::new();
    let mut reads: BTreeMap<ValueId, Read> = BTreeMap::new();
    let mut indexed: BTreeSet<ValueId> = BTreeSet::new();
    let mut shapes: BTreeMap<ValueId, Shape> = BTreeMap::new();
    for (v, p) in entry.param_values.iter().zip(params) {
        let shape = match p {
            Param::Scalar(k) => Shape::Scalar(*k),
            Param::List { len, of } => Shape::Borrowed { len: *len, of: *of },
            Param::Text { len } => Shape::Text { len: *len },
        };
        shapes.insert(*v, shape);
    }
    let mut incoming: BTreeMap<usize, Vec<Option<Kind>>> = BTreeMap::new();
    let mut reachable = BTreeSet::from([0]);
    let mut ret = None;
    let mut callees = BTreeSet::new();
    for &bi in &order {
        let block = &f.blocks[bi];
        if !reachable.contains(&bi) {
            continue;
        }
        if bi > 0 {
            let kinds = incoming.remove(&bi).unwrap_or_default();
            for (i, v) in block.param_values.iter().enumerate() {
                if let Some(Some(k)) = kinds.get(i) {
                    shapes.insert(*v, Shape::Scalar(*k));
                }
            }
        }
        for inst in &block.insts {
            match inst {
                Inst::Const { to, value, .. } => {
                    let Some((k, bits)) = constant(value) else {
                        return Err(refuse(f, format!("the constant {value:?}")));
                    };
                    match k {
                        Kind::Int => {
                            ints.insert(*to, bits);
                        }
                        Kind::Bool => {
                            known.insert(*to, bits != 0);
                        }
                        Kind::Nil | Kind::Char => {}
                    }
                    shapes.insert(*to, Shape::Scalar(k));
                }
                Inst::Call {
                    to,
                    callee: Callee::Builtin(name),
                    args,
                    ..
                } if name == "chars" => {
                    let [text] = args.as_slice() else {
                        return Err(refuse(f, format!("`chars` with {} arguments", args.len())));
                    };
                    let Some(Shape::Text { len }) = shapes.get(text) else {
                        return Err(refuse(
                            f,
                            format!("`chars` of v{text}, not a string the zone was given"),
                        ));
                    };
                    shapes.insert(
                        *to,
                        Shape::Borrowed {
                            len: *len,
                            of: Some(Kind::Char),
                        },
                    );
                    reads.insert(*to, Read::Alias(*text));
                }
                Inst::Map { to, pairs, .. } => {
                    shapes.insert(*to, Shape::Record(pairs.clone()));
                }
                Inst::MakeRecord { to, fields, .. } => {
                    shapes.insert(*to, Shape::Record(fields.clone()));
                }
                Inst::List { to, items, .. } => {
                    for v in items {
                        scalar(&shapes, f, *v)?;
                    }
                    shapes.insert(*to, Shape::List(items.clone()));
                }
                Inst::Call {
                    to,
                    callee: Callee::Builtin(name),
                    args,
                    ..
                } if heapless::list_position(name).is_some() => {
                    let (read, shape) = list_read(f, &shapes, &ints, name, args)?;
                    if let Read::Indexed { list, .. } = read {
                        indexed.insert(list);
                    }
                    if let Read::Item(v) = read {
                        if let Some(b) = known.get(&v).copied() {
                            known.insert(*to, b);
                        }
                        if let Some(i) = ints.get(&v).copied() {
                            ints.insert(*to, i);
                        }
                    }
                    if let Read::Length(n) = read {
                        ints.insert(*to, n);
                    }
                    reads.insert(*to, read);
                    if let Some(s) = shape {
                        shapes.insert(*to, s);
                    }
                }
                Inst::FieldGet { to, of, field, .. } if field == "nil?" => {
                    if let Some(k) = scalar(&shapes, f, *of)? {
                        known.insert(*to, k == Kind::Nil);
                        shapes.insert(*to, Shape::Scalar(Kind::Bool));
                    }
                }
                Inst::FieldGet { to, of, field, .. } => {
                    let Some(Shape::Record(fields)) = shapes.get(of) else {
                        return Err(refuse(
                            f,
                            format!("the field {field} of v{of}, not a record made here"),
                        ));
                    };
                    let Some((_, src)) = fields.iter().find(|(n, _)| n == field) else {
                        return Err(refuse(f, format!("the record v{of} has no field {field}")));
                    };
                    if let Some(s) = shapes.get(src).cloned() {
                        shapes.insert(*to, s);
                    }
                }
                Inst::Call {
                    to,
                    callee: Callee::Builtin(name),
                    args,
                    ..
                } => {
                    let kinds = args
                        .iter()
                        .map(|a| scalar(&shapes, f, *a))
                        .collect::<Result<Vec<_>, _>>()?;
                    if let Some(k) = builtin_kind(f, name, &kinds)? {
                        shapes.insert(*to, Shape::Scalar(k));
                    }
                    let fold = match (name.as_str(), kinds.as_slice()) {
                        ("nil?", [Some(k)]) => Some(*k == Kind::Nil),
                        ("not", [Some(Kind::Int | Kind::Char)]) => Some(false),
                        ("not", [Some(Kind::Nil)]) => Some(true),
                        ("not", [Some(Kind::Bool)]) => {
                            args.first().and_then(|a| known.get(a)).map(|b| !b)
                        }
                        ("equal?", [Some(Kind::Nil), Some(Kind::Nil)]) => Some(true),
                        ("equal?", [Some(x), Some(y)]) if x != y => Some(false),
                        ("not=", [Some(Kind::Nil), Some(Kind::Nil)]) => Some(false),
                        ("not=", [Some(x), Some(y)]) if x != y => Some(true),
                        _ => None,
                    };
                    if let Some(b) = fold {
                        known.insert(*to, b);
                    }
                }
                Inst::Call {
                    to,
                    callee: Callee::Fun(g),
                    args,
                    ..
                } => {
                    if !zone.admits(g) {
                        return Err(refuse(f, format!("{g} is outside the heapless zone")));
                    }
                    let kinds = args
                        .iter()
                        .map(|a| param_of(&shapes, f, *a))
                        .collect::<Result<Vec<_>, _>>()?;
                    for a in args {
                        if matches!(shapes.get(a), Some(Shape::List(_))) {
                            indexed.insert(*a);
                        }
                    }
                    if let Some(kinds) = kinds.into_iter().collect::<Option<Vec<Param>>>() {
                        let instance = (g.clone(), kinds);
                        if let Some(Some(k)) = rets.get(&instance) {
                            shapes.insert(*to, Shape::Scalar(*k));
                        }
                        callees.insert(instance);
                    }
                }
                other => return Err(refuse(f, format!("the instruction {other:?}"))),
            }
        }
        let mut edge = |to: usize,
                        args: &[ValueId],
                        shapes: &BTreeMap<ValueId, Shape>|
         -> Result<(), Refusal> {
            let kinds = args
                .iter()
                .map(|a| scalar(shapes, f, *a))
                .collect::<Result<Vec<_>, _>>()?;
            let slot = incoming
                .entry(to)
                .or_insert_with(|| vec![None; kinds.len()]);
            for (i, k) in kinds.into_iter().enumerate() {
                join(f, &mut slot[i], k)?;
            }
            reachable.insert(to);
            Ok(())
        };
        match &block.term {
            Terminator::Ret { value } => {
                let k = scalar(&shapes, f, *value)?;
                join(f, &mut ret, k)?;
            }
            Terminator::Jump { to, args } => edge(*to as usize, args, &shapes)?,
            Terminator::Branch {
                cond,
                then,
                otherwise,
            } => match scalar(&shapes, f, *cond)? {
                None => {}
                Some(Kind::Bool) if known.get(cond) == Some(&true) => {
                    edge(then.0 as usize, &then.1, &shapes)?
                }
                Some(Kind::Bool) if known.get(cond) == Some(&false) => {
                    edge(otherwise.0 as usize, &otherwise.1, &shapes)?;
                }
                Some(Kind::Bool) => {
                    edge(then.0 as usize, &then.1, &shapes)?;
                    edge(otherwise.0 as usize, &otherwise.1, &shapes)?;
                }
                Some(Kind::Int | Kind::Char) => edge(then.0 as usize, &then.1, &shapes)?,
                Some(Kind::Nil) => edge(otherwise.0 as usize, &otherwise.1, &shapes)?,
            },
            other => return Err(refuse(f, format!("the terminator {other:?}"))),
        }
    }
    Ok(Analysis {
        order,
        shapes,
        reads,
        indexed,
        reachable,
        ret,
        callees,
    })
}

struct Plan<'m> {
    functions: BTreeMap<&'m str, &'m Function>,
    analyses: BTreeMap<Instance, Analysis>,
}

fn plan<'m>(modules: &'m [Module], zone: &Zone, root: &Instance) -> Result<Plan<'m>, Refusal> {
    let functions: BTreeMap<&str, &Function> = modules
        .iter()
        .flat_map(|m| m.functions.iter())
        .map(|f| (f.name.as_str(), f))
        .collect();
    let mut rets: BTreeMap<Instance, Option<Kind>> = BTreeMap::from([(root.clone(), None)]);
    let mut analyses = BTreeMap::new();
    for _ in 0..64 {
        let mut changed = false;
        analyses.clear();
        for instance in rets.keys().cloned().collect::<Vec<_>>() {
            let f = functions
                .get(instance.0.as_str())
                .ok_or_else(|| Refusal(format!("no function {}", instance.0)))?;
            let a = analyze(f, &instance.1, &rets, zone)?;
            for c in &a.callees {
                if !rets.contains_key(c) {
                    rets.insert(c.clone(), None);
                    changed = true;
                }
            }
            if rets[&instance] != a.ret {
                rets.insert(instance.clone(), a.ret);
                changed = true;
            }
            analyses.insert(instance, a);
        }
        if !changed {
            if let Some((i, _)) = rets.iter().find(|(_, k)| k.is_none()) {
                return Err(Refusal(format!("{} never returns a value", i.0)));
            }
            return Ok(Plan {
                functions,
                analyses,
            });
        }
    }
    Err(Refusal(format!("{}: the kinds did not settle", root.0)))
}

struct Unit {
    entry: usize,
    fault: usize,
    depth: usize,
    arity: usize,
    ret: Kind,
    lock: Mutex<()>,
}

pub struct HeaplessJit {
    modules: Vec<Module>,
    zone: Zone,
    units: Mutex<HashMap<Instance, Result<Arc<Unit>, String>>>,
}

impl HeaplessJit {
    #[must_use]
    pub fn new(modules: Vec<Module>) -> Self {
        let zone = heapless::zone(&modules);
        Self {
            modules,
            zone,
            units: Mutex::new(HashMap::new()),
        }
    }

    #[must_use]
    pub fn zone(&self) -> &Zone {
        &self.zone
    }

    #[must_use]
    pub fn resolve(&self, name: &str) -> Option<&str> {
        let suffix = format!("/{name}");
        self.zone
            .members
            .iter()
            .find(|m| m.as_str() == name)
            .or_else(|| self.zone.members.iter().find(|m| m.ends_with(&suffix)))
            .map(String::as_str)
    }

    pub fn call(&self, function: &str, args: &[Word]) -> Answer {
        let args: Vec<Arg<'_>> = args.iter().map(|w| Arg::Word(*w)).collect();
        self.call_with(function, &args)
    }

    /// `function` on `args`, a string among them laid out as its code points
    /// for this call only: the instance is specialised on each string's
    /// length, as a list's is.
    pub fn call_with(&self, function: &str, args: &[Arg<'_>]) -> Answer {
        if !self.zone.admits(function) {
            return Answer::Refused(Refusal(format!("{function} is outside the heapless zone")));
        }
        let mut params = Vec::with_capacity(args.len());
        for a in args {
            params.push(match a {
                Arg::Word(w) => Param::Scalar(w.kind()),
                Arg::Text(t) => match i64::try_from(t.chars().count()) {
                    Ok(len) => Param::Text { len },
                    Err(_) => return Answer::Refused(Refusal("a string too long".into())),
                },
            });
        }
        let instance: Instance = (function.to_string(), params);
        let unit = {
            let Ok(mut units) = self.units.lock() else {
                return Answer::Refused(Refusal("the unit cache is poisoned".into()));
            };
            units
                .entry(instance.clone())
                .or_insert_with(|| {
                    compile(&self.modules, &self.zone, &instance)
                        .map(Arc::new)
                        .map_err(|r| r.0)
                })
                .clone()
        };
        match unit {
            Err(why) => Answer::Refused(Refusal(why)),
            Ok(unit) => run(&unit, args),
        }
    }
}

fn run(unit: &Unit, args: &[Arg<'_>]) -> Answer {
    let Ok(_held) = unit.lock.lock() else {
        return Answer::Refused(Refusal("the unit is poisoned".into()));
    };
    if args.len() != unit.arity {
        return Answer::Refused(Refusal(format!(
            "{} arguments for arity {}",
            args.len(),
            unit.arity
        )));
    }
    let texts: Vec<Vec<i64>> = args
        .iter()
        .map(|a| match a {
            Arg::Text(t) => t.chars().map(|c| i64::from(u32::from(c))).collect(),
            Arg::Word(_) => Vec::new(),
        })
        .collect();
    let bits: Vec<i64> = args
        .iter()
        .zip(&texts)
        .map(|(a, text)| match a {
            Arg::Word(w) => w.bits(),
            Arg::Text(_) => text.as_ptr() as i64,
        })
        .collect();
    let (out, fault) = unsafe {
        let fault = unit.fault as *mut i64;
        let depth = unit.depth as *mut i64;
        fault.write(0);
        depth.write(0);
        let f: extern "C" fn(*const i64) -> i64 = std::mem::transmute(unit.entry);
        let out = f(bits.as_ptr());
        (out, fault.read())
    };
    match Fault::from_code(fault) {
        Some(fault) => Answer::Declined(fault),
        None => Answer::Native(Word::of(unit.ret, out)),
    }
}

struct Cells {
    fault: cranelift_codegen::ir::Value,
    depth: cranelift_codegen::ir::Value,
}

fn compile(modules: &[Module], zone: &Zone, root: &Instance) -> Result<Unit, Refusal> {
    let plan = plan(modules, zone, root)?;
    let err = |e: &dyn std::fmt::Display| Refusal(e.to_string());
    let mut flags = settings::builder();
    flags.set("opt_level", "speed").map_err(|e| err(&e))?;
    let isa = cranelift_native::builder()
        .map_err(|e| err(&e))?
        .finish(settings::Flags::new(flags))
        .map_err(|e| err(&e))?;
    let mut module = JITModule::new(JITBuilder::with_isa(
        isa,
        cranelift_module::default_libcall_names(),
    ));
    let cell = |module: &mut JITModule| -> Result<DataId, Refusal> {
        let id = module
            .declare_anonymous_data(true, false)
            .map_err(|e| err(&e))?;
        let mut desc = DataDescription::new();
        desc.define_zeroinit(8);
        module.define_data(id, &desc).map_err(|e| err(&e))?;
        Ok(id)
    };
    let fault_id = cell(&mut module)?;
    let depth_id = cell(&mut module)?;
    let mut ids: BTreeMap<&Instance, FuncId> = BTreeMap::new();
    for (n, instance) in plan.analyses.keys().enumerate() {
        let mut sig = module.make_signature();
        sig.params
            .extend(instance.1.iter().map(|_| AbiParam::new(types::I64)));
        sig.returns.push(AbiParam::new(types::I64));
        let id = module
            .declare_function(&format!("i{n}"), Linkage::Local, &sig)
            .map_err(|e| err(&e))?;
        ids.insert(instance, id);
    }
    let mut ctx = module.make_context();
    let mut fctx = FunctionBuilderContext::new();
    for (instance, analysis) in &plan.analyses {
        let f = plan.functions[instance.0.as_str()];
        ctx.func.signature = module
            .declarations()
            .get_function_decl(ids[instance])
            .signature
            .clone();
        {
            let fault_gv = module.declare_data_in_func(fault_id, &mut ctx.func);
            let depth_gv = module.declare_data_in_func(depth_id, &mut ctx.func);
            let mut refs = BTreeMap::new();
            for c in &analysis.callees {
                refs.insert(
                    c.clone(),
                    module.declare_func_in_func(ids[c], &mut ctx.func),
                );
            }
            let fb = FunctionBuilder::new(&mut ctx.func, &mut fctx);
            emit(fb, f, analysis, &refs, fault_gv, depth_gv)?;
        }
        module
            .define_function(ids[instance], &mut ctx)
            .map_err(|e| err(&e))?;
        module.clear_context(&mut ctx);
    }
    let mut sig = module.make_signature();
    sig.params.push(AbiParam::new(types::I64));
    sig.returns.push(AbiParam::new(types::I64));
    let entry = module
        .declare_function("entry", Linkage::Export, &sig)
        .map_err(|e| err(&e))?;
    ctx.func.signature = sig;
    {
        let callee = module.declare_func_in_func(ids[root], &mut ctx.func);
        let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fctx);
        let b = fb.create_block();
        fb.append_block_params_for_function_params(b);
        fb.switch_to_block(b);
        fb.seal_block(b);
        let ptr = fb.block_params(b)[0];
        let args: Vec<_> = (0..root.1.len())
            .map(|i| {
                fb.ins()
                    .load(types::I64, MemFlags::trusted(), ptr, (8 * i) as i32)
            })
            .collect();
        let call = fb.ins().call(callee, &args);
        let out = fb.inst_results(call)[0];
        fb.ins().return_(&[out]);
        fb.finalize();
    }
    module
        .define_function(entry, &mut ctx)
        .map_err(|e| err(&e))?;
    module.clear_context(&mut ctx);
    module.finalize_definitions().map_err(|e| err(&e))?;
    let unit = Unit {
        entry: module.get_finalized_function(entry) as usize,
        fault: module.get_finalized_data(fault_id).0 as usize,
        depth: module.get_finalized_data(depth_id).0 as usize,
        arity: root.1.len(),
        ret: plan.analyses[root]
            .ret
            .ok_or_else(|| Refusal(format!("{} never returns", root.0)))?,
        lock: Mutex::new(()),
    };
    Box::leak(Box::new(module));
    Ok(unit)
}

fn emit(
    mut fb: FunctionBuilder,
    f: &Function,
    a: &Analysis,
    refs: &BTreeMap<Instance, cranelift_codegen::ir::FuncRef>,
    fault_gv: cranelift_codegen::ir::GlobalValue,
    depth_gv: cranelift_codegen::ir::GlobalValue,
) -> Result<(), Refusal> {
    let prologue = fb.create_block();
    fb.append_block_params_for_function_params(prologue);
    fb.switch_to_block(prologue);
    let blocks: Vec<_> = f.blocks.iter().map(|_| fb.create_block()).collect();
    let bail = fb.create_block();
    fb.append_block_param(bail, types::I64);
    for (bi, block) in f.blocks.iter().enumerate() {
        for _ in &block.param_values {
            fb.append_block_param(blocks[bi], types::I64);
        }
    }
    let cells = Cells {
        fault: fb.ins().global_value(types::I64, fault_gv),
        depth: fb.ins().global_value(types::I64, depth_gv),
    };
    let entry_params = fb.block_params(prologue).to_vec();
    let d = fb
        .ins()
        .load(types::I64, MemFlags::trusted(), cells.depth, 0);
    let d1 = fb.ins().iadd_imm(d, 1);
    fb.ins().store(MemFlags::trusted(), d1, cells.depth, 0);
    let deep = fb.ins().icmp_imm(IntCC::SignedGreaterThan, d1, DEPTH);
    let code = fb.ins().iconst(types::I64, Fault::Depth.code());
    let pass: Vec<BlockArg> = entry_params.iter().map(|v| BlockArg::Value(*v)).collect();
    fb.ins()
        .brif(deep, bail, &[BlockArg::Value(code)], blocks[0], &pass);

    let mut regs: BTreeMap<ValueId, cranelift_codegen::ir::Value> = BTreeMap::new();
    let rest: Vec<usize> = (0..f.blocks.len())
        .filter(|b| !a.order.contains(b))
        .collect();
    for &bi in a.order.iter().chain(rest.iter()) {
        let block = &f.blocks[bi];
        fb.switch_to_block(blocks[bi]);
        if !a.reachable.contains(&bi) {
            fb.ins().trap(TrapCode::unwrap_user(1));
            continue;
        }
        for (i, v) in block.param_values.iter().enumerate() {
            regs.insert(*v, fb.block_params(blocks[bi])[i]);
        }
        for inst in &block.insts {
            lower(&mut fb, f, a, refs, &cells, bail, &mut regs, inst)?;
        }
        let args_of = |regs: &BTreeMap<ValueId, cranelift_codegen::ir::Value>,
                       vs: &[ValueId]|
         -> Result<Vec<BlockArg>, Refusal> {
            vs.iter()
                .map(|v| {
                    regs.get(v)
                        .copied()
                        .map(BlockArg::Value)
                        .ok_or_else(|| refuse(f, format!("v{v} has no register")))
                })
                .collect()
        };
        match &block.term {
            Terminator::Ret { value } => {
                let v = reg(&regs, f, *value)?;
                let d = fb
                    .ins()
                    .load(types::I64, MemFlags::trusted(), cells.depth, 0);
                let d0 = fb.ins().iadd_imm(d, -1);
                fb.ins().store(MemFlags::trusted(), d0, cells.depth, 0);
                fb.ins().return_(&[v]);
            }
            Terminator::Jump { to, args } => {
                let vals = args_of(&regs, args)?;
                fb.ins().jump(blocks[*to as usize], &vals);
            }
            Terminator::Branch {
                cond,
                then,
                otherwise,
            } => {
                let t = args_of(&regs, &then.1)?;
                let o = args_of(&regs, &otherwise.1)?;
                match a.shapes.get(cond) {
                    Some(Shape::Scalar(Kind::Bool)) => {
                        let c = reg(&regs, f, *cond)?;
                        fb.ins().brif(
                            c,
                            blocks[then.0 as usize],
                            &t,
                            blocks[otherwise.0 as usize],
                            &o,
                        );
                    }
                    Some(Shape::Scalar(Kind::Int | Kind::Char)) => {
                        fb.ins().jump(blocks[then.0 as usize], &t);
                    }
                    Some(Shape::Scalar(Kind::Nil)) => {
                        fb.ins().jump(blocks[otherwise.0 as usize], &o);
                    }
                    _ => return Err(refuse(f, format!("the condition v{cond} has no kind"))),
                }
            }
            other => return Err(refuse(f, format!("the terminator {other:?}"))),
        }
    }
    fb.switch_to_block(bail);
    let code = fb.block_params(bail)[0];
    fb.ins().store(MemFlags::trusted(), code, cells.fault, 0);
    let zero = fb.ins().iconst(types::I64, 0);
    fb.ins().return_(&[zero]);
    fb.seal_all_blocks();
    fb.finalize();
    Ok(())
}

fn reg(
    regs: &BTreeMap<ValueId, cranelift_codegen::ir::Value>,
    f: &Function,
    v: ValueId,
) -> Result<cranelift_codegen::ir::Value, Refusal> {
    regs.get(&v)
        .copied()
        .ok_or_else(|| refuse(f, format!("v{v} has no register")))
}

fn kind(a: &Analysis, v: ValueId) -> Option<Kind> {
    match a.shapes.get(&v) {
        Some(Shape::Scalar(k)) => Some(*k),
        _ => None,
    }
}

fn guard(
    fb: &mut FunctionBuilder,
    bail: cranelift_codegen::ir::Block,
    bad: cranelift_codegen::ir::Value,
    fault: Fault,
) {
    let code = fb.ins().iconst(types::I64, fault.code());
    let next = fb.create_block();
    fb.ins()
        .brif(bad, bail, &[BlockArg::Value(code)], next, &[]);
    fb.switch_to_block(next);
}

#[allow(clippy::too_many_arguments)]
fn lower(
    fb: &mut FunctionBuilder,
    f: &Function,
    a: &Analysis,
    refs: &BTreeMap<Instance, cranelift_codegen::ir::FuncRef>,
    cells: &Cells,
    bail: cranelift_codegen::ir::Block,
    regs: &mut BTreeMap<ValueId, cranelift_codegen::ir::Value>,
    inst: &Inst,
) -> Result<(), Refusal> {
    let flag = |fb: &mut FunctionBuilder, cc: IntCC, x, y| {
        let c = fb.ins().icmp(cc, x, y);
        fb.ins().uextend(types::I64, c)
    };
    match inst {
        Inst::Const { to, value, .. } => {
            let Some((_, bits)) = constant(value) else {
                return Err(refuse(f, format!("the constant {value:?}")));
            };
            let v = fb.ins().iconst(types::I64, bits);
            regs.insert(*to, v);
        }
        Inst::Map { .. } | Inst::MakeRecord { .. } => {}
        Inst::List { to, items, .. } => {
            if a.indexed.contains(to) {
                let bytes =
                    u32::try_from(8 * items.len()).map_err(|_| refuse(f, "a list too long"))?;
                let slot = fb.create_sized_stack_slot(StackSlotData::new(
                    StackSlotKind::ExplicitSlot,
                    bytes,
                    3,
                ));
                for (i, v) in items.iter().enumerate() {
                    let x = reg(regs, f, *v)?;
                    let at = i32::try_from(8 * i).map_err(|_| refuse(f, "a list too long"))?;
                    fb.ins().stack_store(x, slot, at);
                }
                let base = fb.ins().stack_addr(types::I64, slot, 0);
                regs.insert(*to, base);
            }
        }
        Inst::Call { to, .. } if a.reads.contains_key(to) => {
            let v = match a.reads[to] {
                Read::Item(v) | Read::Alias(v) => reg(regs, f, v)?,
                Read::Nil => fb.ins().iconst(types::I64, 0),
                Read::Length(n) => fb.ins().iconst(types::I64, n),
                Read::At { list, at } => {
                    let base = reg(regs, f, list)?;
                    let off = i32::try_from(8 * at).map_err(|_| refuse(f, "a list too long"))?;
                    fb.ins().load(types::I64, MemFlags::trusted(), base, off)
                }
                Read::Indexed { list, len } => {
                    let Inst::Call { args, .. } = inst else {
                        return Err(refuse(f, "a list read that is not a call"));
                    };
                    let i = reg(regs, f, args[0])?;
                    let out = fb.ins().icmp_imm(IntCC::UnsignedGreaterThanOrEqual, i, len);
                    guard(fb, bail, out, Fault::Index);
                    let base = reg(regs, f, list)?;
                    let off = fb.ins().imul_imm(i, 8);
                    let at = fb.ins().iadd(base, off);
                    fb.ins().load(types::I64, MemFlags::trusted(), at, 0)
                }
            };
            regs.insert(*to, v);
        }
        Inst::FieldGet { to, of, field, .. } if field == "nil?" => {
            let v = fb
                .ins()
                .iconst(types::I64, i64::from(kind(a, *of) == Some(Kind::Nil)));
            regs.insert(*to, v);
        }
        Inst::FieldGet { to, of, field, .. } => {
            let Some(Shape::Record(fields)) = a.shapes.get(of) else {
                return Err(refuse(f, format!("the field {field} of v{of}")));
            };
            let src = fields
                .iter()
                .find(|(n, _)| n == field)
                .map(|(_, v)| *v)
                .ok_or_else(|| refuse(f, format!("no field {field}")))?;
            let v = reg(regs, f, src)?;
            regs.insert(*to, v);
        }
        Inst::Call {
            to,
            callee: Callee::Fun(g),
            args,
            ..
        } => {
            let kinds: Vec<Param> = args
                .iter()
                .map(|v| {
                    param_of(&a.shapes, f, *v)?
                        .ok_or_else(|| refuse(f, format!("v{v} has no kind")))
                })
                .collect::<Result<_, _>>()?;
            let callee = refs
                .get(&(g.clone(), kinds))
                .copied()
                .ok_or_else(|| refuse(f, format!("{g} has no compiled instance")))?;
            let vals = args
                .iter()
                .map(|v| reg(regs, f, *v))
                .collect::<Result<Vec<_>, _>>()?;
            let call = fb.ins().call(callee, &vals);
            let out = fb.inst_results(call)[0];
            let fault = fb
                .ins()
                .load(types::I64, MemFlags::trusted(), cells.fault, 0);
            let next = fb.create_block();
            fb.ins()
                .brif(fault, bail, &[BlockArg::Value(fault)], next, &[]);
            fb.switch_to_block(next);
            regs.insert(*to, out);
        }
        Inst::Call {
            to,
            callee: Callee::Builtin(name),
            args,
            ..
        } => {
            let vals = args
                .iter()
                .map(|v| reg(regs, f, *v))
                .collect::<Result<Vec<_>, _>>()?;
            let kinds: Vec<Option<Kind>> = args.iter().map(|v| kind(a, *v)).collect();
            let v = match name.as_str() {
                "+" | "-" | "*" => {
                    let (x, y) = (vals[0], vals[1]);
                    let (v, of) = match name.as_str() {
                        "+" => fb.ins().sadd_overflow(x, y),
                        "-" => fb.ins().ssub_overflow(x, y),
                        _ => fb.ins().smul_overflow(x, y),
                    };
                    guard(fb, bail, of, Fault::Overflow);
                    v
                }
                "mod" => {
                    let (x, y) = (vals[0], vals[1]);
                    let zero = fb.ins().icmp_imm(IntCC::Equal, y, 0);
                    guard(fb, bail, zero, Fault::DivisionByZero);
                    let min = fb.ins().icmp_imm(IntCC::Equal, x, i64::MIN);
                    let neg1 = fb.ins().icmp_imm(IntCC::Equal, y, -1);
                    let both = fb.ins().band(min, neg1);
                    guard(fb, bail, both, Fault::Overflow);
                    let r = fb.ins().srem(x, y);
                    let up = fb.ins().iadd(r, y);
                    let down = fb.ins().isub(r, y);
                    let yneg = fb.ins().icmp_imm(IntCC::SignedLessThan, y, 0);
                    let adj = fb.ins().select(yneg, down, up);
                    let rneg = fb.ins().icmp_imm(IntCC::SignedLessThan, r, 0);
                    fb.ins().select(rneg, adj, r)
                }
                "abs" => {
                    let x = vals[0];
                    let min = fb.ins().icmp_imm(IntCC::Equal, x, i64::MIN);
                    guard(fb, bail, min, Fault::Overflow);
                    let n = fb.ins().ineg(x);
                    let neg = fb.ins().icmp_imm(IntCC::SignedLessThan, x, 0);
                    fb.ins().select(neg, n, x)
                }
                "min" | "max" => {
                    let (x, y) = (vals[0], vals[1]);
                    let lt = fb.ins().icmp(IntCC::SignedLessThan, x, y);
                    if name == "min" {
                        fb.ins().select(lt, x, y)
                    } else {
                        fb.ins().select(lt, y, x)
                    }
                }
                "<" => flag(fb, IntCC::SignedLessThan, vals[0], vals[1]),
                ">" => flag(fb, IntCC::SignedGreaterThan, vals[0], vals[1]),
                "<=" => flag(fb, IntCC::SignedLessThanOrEqual, vals[0], vals[1]),
                ">=" => flag(fb, IntCC::SignedGreaterThanOrEqual, vals[0], vals[1]),
                "equal?" => match (kinds[0], kinds[1]) {
                    (Some(Kind::Nil), Some(Kind::Nil)) => fb.ins().iconst(types::I64, 1),
                    (Some(x), Some(y)) if x == y => flag(fb, IntCC::Equal, vals[0], vals[1]),
                    _ => fb.ins().iconst(types::I64, 0),
                },
                "not=" => match (kinds[0], kinds[1]) {
                    (Some(Kind::Nil), Some(Kind::Nil)) => fb.ins().iconst(types::I64, 0),
                    (Some(x), Some(y)) if x == y => flag(fb, IntCC::NotEqual, vals[0], vals[1]),
                    _ => fb.ins().iconst(types::I64, 1),
                },
                "not" => match kinds[0] {
                    Some(Kind::Bool) => fb.ins().bxor_imm(vals[0], 1),
                    Some(Kind::Int | Kind::Char) => fb.ins().iconst(types::I64, 0),
                    _ => fb.ins().iconst(types::I64, 1),
                },
                "nil?" => fb
                    .ins()
                    .iconst(types::I64, i64::from(kinds[0] == Some(Kind::Nil))),
                other => return Err(refuse(f, format!("the builtin `{other}`"))),
            };
            regs.insert(*to, v);
        }
        other => return Err(refuse(f, format!("the instruction {other:?}"))),
    }
    Ok(())
}
