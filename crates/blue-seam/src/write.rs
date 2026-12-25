//! The layout engine and the canonical preorder writer.
//!
//! One deterministic layout rule (`BLUE-SEAM.md` §1.6): the buffer opens
//! with the version byte, then the root node's slot tree at its
//! type-computed offsets, then every variable region in preorder DFS
//! order of the node that owns it. Struct field offsets are computed from
//! the type alone — O(1) access after verification — except across an
//! inline enum, whose size is its active variant's bytes, not the
//! largest. Every variable node is a fixed 16-byte slot: tag byte, seven
//! zero bytes, a signed relative offset (1/2/4 bytes, from the offset's
//! own address at slot+8, readable as the 4-byte little-endian window
//! whatever width the layouter declared), and the 4-byte length or count
//! — so reach analysis picks widths for compiled consumers without the
//! byte format ever guessing, and a distance no width reaches is a typed
//! refusal, not a wider field.
//!
//! Emission is canonical: positive relative offsets, zero-filled padding,
//! no trailing garbage. The same value lays out to the same bytes, which
//! is what makes BLAKE3 hashing, signing and blue replay work without
//! re-encoding.

use std::cmp::Ordering;
use std::sync::Arc;

use tatara_lisp_eval::value::MapKey;
use tatara_lisp_eval::Value;

use crate::fault::{Fault, LayoutRefusal, MarshalRefusal};
use crate::fuel::SeamBudget;
use crate::schema::{Schema, SHIPPING};
use crate::ty::{
    align_up, payload_align, Scalar, SeamType, ENUM_ALIGN, LEN_WIDTH, NODE_HEADER, NODE_SIZE,
    NODE_SLOT_ALIGN, TAG_BOOL, TAG_BYTES, TAG_FLOAT, TAG_INT, TAG_KEYWORD, TAG_LIST, TAG_MAP,
    TAG_NIL, TAG_STR, TAG_SYMBOL,
};

pub const REL_WIDTHS: [u8; 3] = [1, 2, 4];

pub const REL_MAX: [i64; 3] = [127, 32_767, 2_147_483_647];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NodeOut {
    pub slot_pos: u64,
    pub tag: u8,
    pub width: u8,
    pub rel: i64,
    pub target: u64,
    pub len: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    pub total: u64,
    pub root: u64,
    pub nodes: Vec<NodeOut>,
}

struct Pending {
    node: usize,
    ty: SeamType,
    value: Value,
}

struct Emit<'a> {
    schema: &'static Schema,
    buf: Vec<u8>,
    layout: Layout,
    budget: &'a mut SeamBudget,
}

pub fn reach_width(rel: i64) -> Result<u8, Fault> {
    for (w, max) in REL_WIDTHS.iter().zip(REL_MAX.iter()) {
        if *max >= rel {
            return Ok(*w);
        }
    }
    Err(Fault::Layout(LayoutRefusal::Unreachable {
        slot: 0,
        target: 0,
    }))
}

pub fn to_flat(
    ty: &SeamType,
    value: &Value,
    budget: &mut SeamBudget,
) -> Result<(Vec<u8>, Layout), Fault> {
    to_flat_in(ty, value, budget, SHIPPING.emitting())
}

/// `value` as a buffer of `schema`'s version, each node under the one
/// tag that version keeps live for its layout.
pub fn to_flat_in(
    ty: &SeamType,
    value: &Value,
    budget: &mut SeamBudget,
    schema: &'static Schema,
) -> Result<(Vec<u8>, Layout), Fault> {
    ty.validate()?;
    budget.enter()?;
    let out = plan(value, budget).and_then(|()| emit_root(ty, value, budget, schema));
    budget.exit();
    out
}

fn plan(value: &Value, budget: &SeamBudget) -> Result<(), Fault> {
    let mut work = vec![value];
    while let Some(v) = work.pop() {
        budget.spend(1)?;
        match v {
            Value::List(l) => work.extend(l.iter()),
            Value::Map(m) => {
                for (_, item) in m.iter() {
                    budget.spend(1)?;
                    work.push(item);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn emit_root(
    ty: &SeamType,
    value: &Value,
    budget: &mut SeamBudget,
    schema: &'static Schema,
) -> Result<(Vec<u8>, Layout), Fault> {
    let mut ctx = Emit {
        schema,
        buf: Vec::new(),
        layout: Layout::default(),
        budget,
    };
    ctx.buf.push(schema.version);
    let mut pendings = Vec::new();
    let root = align_up(1, ty.align()?.max(1));
    match ty.scalar() {
        Some(s) => {
            zero_fill(&mut ctx.buf, root);
            write_scalar(&mut ctx.buf, root, s, value)?;
        }
        None => match ty {
            SeamType::Struct(_) => {
                emit_struct(&mut ctx, ty, value, &mut pendings)?;
            }
            SeamType::FixedArray { .. } => {
                emit_fixed_array(&mut ctx, ty, value, &mut pendings)?;
            }
            SeamType::Enum(variants) => {
                emit_enum(&mut ctx, variants, value)?;
            }
            _ => {
                let (node, _) = emit_variable_slot(&mut ctx, ty, value, &mut pendings)?;
                pendings.push(node);
            }
        },
    }
    ctx.layout.root = root;
    for pending in pendings {
        place_extent(&mut ctx, pending)?;
    }
    ctx.layout.total = ctx.buf.len() as u64;
    Ok((ctx.buf, ctx.layout))
}

fn zero_fill(buf: &mut Vec<u8>, to: u64) {
    if to > buf.len() as u64 {
        buf.resize(to as usize, 0);
    }
}

fn write_scalar(buf: &mut Vec<u8>, at: u64, s: Scalar, value: &Value) -> Result<(), Fault> {
    let bytes = scalar_bytes(s, value)?;
    let end = (at + bytes.len() as u64) as usize;
    zero_fill(buf, end as u64);
    buf[at as usize..end].copy_from_slice(&bytes);
    Ok(())
}

fn scalar_bytes(s: Scalar, value: &Value) -> Result<Vec<u8>, Fault> {
    let mismatch = |expected: String| {
        Fault::Marshal(MarshalRefusal::TypeMismatch {
            expected,
            found: shown(value),
        })
    };
    Ok(match s {
        Scalar::U8 => vec![u8_of(value).ok_or_else(|| mismatch("u8".into()))?],
        Scalar::U16 => (u16::try_from(int_of(value).ok_or_else(|| mismatch("u16".into()))?)
            .map_err(|_| mismatch("u16".into()))?)
        .to_le_bytes()
        .to_vec(),
        Scalar::U32 => (u32::try_from(int_of(value).ok_or_else(|| mismatch("u32".into()))?)
            .map_err(|_| mismatch("u32".into()))?)
        .to_le_bytes()
        .to_vec(),
        Scalar::U64 => (u64::try_from(int_of(value).ok_or_else(|| mismatch("u64".into()))?)
            .map_err(|_| mismatch("u64".into()))?)
        .to_le_bytes()
        .to_vec(),
        Scalar::I8 => (i8::try_from(int_of(value).ok_or_else(|| mismatch("i8".into()))?)
            .map_err(|_| mismatch("i8".into()))?)
        .to_le_bytes()
        .to_vec(),
        Scalar::I16 => (i16::try_from(int_of(value).ok_or_else(|| mismatch("i16".into()))?)
            .map_err(|_| mismatch("i16".into()))?)
        .to_le_bytes()
        .to_vec(),
        Scalar::I32 => (i32::try_from(int_of(value).ok_or_else(|| mismatch("i32".into()))?)
            .map_err(|_| mismatch("i32".into()))?)
        .to_le_bytes()
        .to_vec(),
        Scalar::I64 => int_of(value)
            .ok_or_else(|| mismatch("i64".into()))?
            .to_le_bytes()
            .to_vec(),
        Scalar::F32 => (float_of(value).ok_or_else(|| mismatch("f32".into()))? as f32)
            .to_le_bytes()
            .to_vec(),
        Scalar::F64 => float_of(value)
            .ok_or_else(|| mismatch("f64".into()))?
            .to_le_bytes()
            .to_vec(),
        Scalar::Bool => vec![match value {
            Value::Bool(true) => 1,
            Value::Bool(false) => 0,
            _ => return Err(mismatch("bool".into())),
        }],
    })
}

fn int_of(value: &Value) -> Option<i64> {
    match value {
        Value::Int(n) => Some(*n),
        _ => None,
    }
}

fn float_of(value: &Value) -> Option<f64> {
    match value {
        Value::Float(f) => Some(*f),
        _ => None,
    }
}

fn u8_of(value: &Value) -> Option<u8> {
    u8::try_from(int_of(value)?).ok()
}

fn emit_struct(
    ctx: &mut Emit,
    ty: &SeamType,
    value: &Value,
    pendings: &mut Vec<Pending>,
) -> Result<u64, Fault> {
    let fields = struct_fields(ty, value)?;
    let align = ty.align()?;
    let base = align_up(ctx.buf.len() as u64, align.max(1));
    zero_fill(&mut ctx.buf, base);
    let mut cur = base;
    for f in fields {
        let fv = map_get(value, &f.name)?;
        cur = emit_field(ctx, &f.ty, fv, cur, pendings)?;
    }
    Ok(cur)
}

fn struct_fields<'a>(
    ty: &'a SeamType,
    value: &Value,
) -> Result<&'a [crate::ty::StructField], Fault> {
    match ty {
        SeamType::Struct(fields) => Ok(fields),
        _ => Err(Fault::Marshal(MarshalRefusal::TypeMismatch {
            expected: ty.to_string(),
            found: shown(value),
        })),
    }
}

fn emit_field(
    ctx: &mut Emit,
    ty: &SeamType,
    value: &Value,
    cur: u64,
    pendings: &mut Vec<Pending>,
) -> Result<u64, Fault> {
    match ty.scalar() {
        Some(s) => {
            let at = align_up(cur, s.align());
            zero_fill(&mut ctx.buf, at);
            write_scalar(&mut ctx.buf, at, s, value)?;
            Ok(at + s.size())
        }
        None => match ty {
            SeamType::Struct(_) => emit_struct(ctx, ty, value, pendings),
            SeamType::FixedArray { .. } => emit_fixed_array(ctx, ty, value, pendings),
            SeamType::Enum(variants) => emit_enum(ctx, variants, value),
            _ if ty.is_variable_node() => {
                let (pending, end) = emit_variable_slot(ctx, ty, value, pendings)?;
                pendings.push(pending);
                Ok(end)
            }
            _ => Err(Fault::Marshal(MarshalRefusal::TypeMismatch {
                expected: ty.to_string(),
                found: shown(value),
            })),
        },
    }
}

fn emit_fixed_array(
    ctx: &mut Emit,
    ty: &SeamType,
    value: &Value,
    pendings: &mut Vec<Pending>,
) -> Result<u64, Fault> {
    let SeamType::FixedArray { elem, len } = ty else {
        return Err(Fault::Marshal(MarshalRefusal::TypeMismatch {
            expected: ty.to_string(),
            found: shown(value),
        }));
    };
    let items = list_items(value, *len as usize)?;
    let align = elem.align()?;
    let base = align_up(ctx.buf.len() as u64, align.max(1));
    zero_fill(&mut ctx.buf, base);
    let stride = elem
        .fixed_size()
        .ok_or_else(|| too_large("fixed array element stride", 0))?;
    let mut cur = base;
    for item in &items {
        match elem.scalar() {
            Some(s) => {
                cur = align_up(cur, s.align());
                zero_fill(&mut ctx.buf, cur);
                write_scalar(&mut ctx.buf, cur, s, item)?;
                cur += s.size();
            }
            None if elem.is_variable_node() => {
                let (pending, end) = emit_variable_slot(ctx, elem, item, pendings)?;
                pendings.push(pending);
                cur = end;
            }
            None if matches!(&**elem, SeamType::Struct(_)) => {
                let end = emit_struct(ctx, elem, item, pendings)?;
                cur = end;
            }
            None => {
                return Err(Fault::Marshal(MarshalRefusal::TypeMismatch {
                    expected: elem.to_string(),
                    found: shown(item),
                }))
            }
        }
        let elem_end = base + align_up(cur - base, stride);
        zero_fill(&mut ctx.buf, elem_end);
        cur = elem_end;
    }
    Ok(cur)
}

fn list_items(value: &Value, expect: usize) -> Result<Vec<Value>, Fault> {
    let Value::List(l) = value else {
        return Err(Fault::Marshal(MarshalRefusal::TypeMismatch {
            expected: "list".to_string(),
            found: shown(value),
        }));
    };
    let items: Vec<Value> = l.iter().cloned().collect();
    if items.len() != expect {
        return Err(Fault::Marshal(MarshalRefusal::TypeMismatch {
            expected: format!("list of {expect}"),
            found: format!("list of {}", items.len()),
        }));
    }
    Ok(items)
}

fn emit_enum(ctx: &mut Emit, variants: &[crate::ty::Variant], value: &Value) -> Result<u64, Fault> {
    let idx = variants
        .iter()
        .position(|v| variant_matches(&v.ty, value))
        .ok_or_else(|| {
            Fault::Marshal(MarshalRefusal::TypeMismatch {
                expected: "enum variant".to_string(),
                found: shown(value),
            })
        })?;
    let payload = &variants[idx].ty;
    let pa = payload_align(payload)?;
    let base = align_up(ctx.buf.len() as u64, ENUM_ALIGN);
    zero_fill(&mut ctx.buf, base);
    ctx.buf.push(idx as u8);
    let pat = align_up(base + 1, pa.max(1));
    zero_fill(&mut ctx.buf, pat);
    match payload.scalar() {
        Some(s) => {
            write_scalar(&mut ctx.buf, pat, s, value)?;
        }
        None => {
            let fields = struct_fields(payload, value)?;
            let mut cur = pat;
            for f in fields {
                let s = f.ty.scalar().ok_or_else(|| {
                    Fault::Layout(LayoutRefusal::EnumPayloadNotFixed {
                        ty: f.ty.to_string(),
                    })
                })?;
                let fv = map_get(value, &f.name)?;
                cur = align_up(cur, s.align());
                zero_fill(&mut ctx.buf, cur);
                write_scalar(&mut ctx.buf, cur, s, fv)?;
                cur += s.size();
            }
        }
    }
    Ok(ctx.buf.len() as u64)
}

fn map_get<'a>(value: &'a Value, name: &str) -> Result<&'a Value, Fault> {
    let Value::Map(m) = value else {
        return Err(Fault::Marshal(MarshalRefusal::TypeMismatch {
            expected: format!("record with field {name}"),
            found: shown(value),
        }));
    };
    m.get(&MapKey::Keyword(Arc::from(name.to_string())))
        .ok_or_else(|| {
            Fault::Marshal(MarshalRefusal::TypeMismatch {
                expected: format!("field {name}"),
                found: "absent".to_string(),
            })
        })
}

fn variant_matches(ty: &SeamType, value: &Value) -> bool {
    match ty {
        SeamType::Struct(fields) => {
            let Value::Map(m) = value else {
                return false;
            };
            fields
                .iter()
                .all(|f| m.get(&MapKey::Keyword(Arc::from(f.name.clone()))).is_some())
        }
        other => type_matches(other, value),
    }
}

fn type_matches(ty: &SeamType, value: &Value) -> bool {
    matches!(
        (ty, value),
        (
            SeamType::U8
                | SeamType::U16
                | SeamType::U32
                | SeamType::U64
                | SeamType::I8
                | SeamType::I16
                | SeamType::I32
                | SeamType::I64,
            Value::Int(_)
        ) | (SeamType::F32 | SeamType::F64, Value::Float(_))
            | (SeamType::Bool, Value::Bool(_))
    )
}

fn emit_variable_slot(
    ctx: &mut Emit,
    ty: &SeamType,
    value: &Value,
    _pendings: &mut Vec<Pending>,
) -> Result<(Pending, u64), Fault> {
    let at = align_up(ctx.buf.len() as u64, NODE_SLOT_ALIGN);
    zero_fill(&mut ctx.buf, at + NODE_SIZE);
    let tag = variable_tag(ty, value)?;
    let layout =
        crate::schema::Layout::of_code(tag).ok_or_else(|| mismatch(ty.to_string(), value))?;
    ctx.buf[at as usize] = ctx.schema.wire(layout).ok_or_else(|| {
        Fault::Layout(LayoutRefusal::UnsupportedType {
            ty: format!("{} in seam version {}", layout.name(), ctx.schema.version),
        })
    })?;
    let node = ctx.layout.nodes.len();
    let mut pending_ty = ty.clone();
    let mut len = 0u32;
    match tag {
        TAG_STR | TAG_BYTES | TAG_KEYWORD | TAG_SYMBOL => {
            let payload = payload_of(value, tag)?;
            len = u32::try_from(payload.len())
                .map_err(|_| too_large("string length", payload.len() as u64))?;
            pending_ty = string_ty_of_tag(tag);
        }
        TAG_LIST => {
            let Value::List(l) = value else {
                return Err(mismatch(ty.to_string(), value));
            };
            len = u32::try_from(l.len()).map_err(|_| too_large("list count", l.len() as u64))?;
            pending_ty = match ty {
                SeamType::List(elem) => SeamType::List(elem.clone()),
                _ => SeamType::List(Box::new(SeamType::Value)),
            };
        }
        TAG_MAP => {
            let Value::Map(m) = value else {
                return Err(mismatch(ty.to_string(), value));
            };
            len = u32::try_from(m.len()).map_err(|_| too_large("map count", m.len() as u64))?;
            pending_ty = SeamType::Value;
        }
        TAG_NIL => {}
        TAG_BOOL | TAG_INT | TAG_FLOAT => {
            write_value_payload(&mut ctx.buf, at + NODE_HEADER, tag, value)?;
        }
        _ => return Err(mismatch(ty.to_string(), value)),
    }
    if !matches!(tag, TAG_NIL | TAG_BOOL | TAG_INT | TAG_FLOAT) {
        let len_at = (at + NODE_HEADER + LEN_WIDTH) as usize;
        ctx.buf[len_at..len_at + 4].copy_from_slice(&len.to_le_bytes());
    }
    ctx.layout.nodes.push(NodeOut {
        slot_pos: at,
        tag,
        width: 4,
        rel: 0,
        target: 0,
        len,
    });
    let pending = Pending {
        node,
        ty: pending_ty,
        value: value.clone(),
    };
    Ok((pending, at + NODE_SIZE))
}

fn write_value_payload(buf: &mut [u8], at: u64, tag: u8, value: &Value) -> Result<(), Fault> {
    let bytes = match tag {
        TAG_BOOL => vec![match value {
            Value::Bool(true) => 1,
            Value::Bool(false) => 0,
            _ => return Err(mismatch("bool".into(), value)),
        }],
        TAG_INT => match value {
            Value::Int(n) => n.to_le_bytes().to_vec(),
            _ => return Err(mismatch("int".into(), value)),
        },
        TAG_FLOAT => match value {
            Value::Float(f) => f.to_le_bytes().to_vec(),
            _ => return Err(mismatch("float".into(), value)),
        },
        _ => return Err(mismatch(format!("tag {tag}"), value)),
    };
    let end = at as usize + bytes.len();
    buf[at as usize..end].copy_from_slice(&bytes);
    Ok(())
}

fn variable_tag(ty: &SeamType, value: &Value) -> Result<u8, Fault> {
    use crate::ty as t;
    Ok(match ty {
        SeamType::Str => t::TAG_STR,
        SeamType::Bytes => t::TAG_BYTES,
        SeamType::Keyword => t::TAG_KEYWORD,
        SeamType::Symbol => t::TAG_SYMBOL,
        SeamType::List(_) => t::TAG_LIST,
        SeamType::Value => match value {
            Value::Nil => t::TAG_NIL,
            Value::Bool(_) => t::TAG_BOOL,
            Value::Int(_) => t::TAG_INT,
            Value::Float(_) => t::TAG_FLOAT,
            Value::Str(_) => t::TAG_STR,
            Value::Symbol(_) => t::TAG_SYMBOL,
            Value::Keyword(_) => t::TAG_KEYWORD,
            Value::List(_) => t::TAG_LIST,
            Value::Map(_) => t::TAG_MAP,
            _ => return Err(mismatch("value".into(), value)),
        },
        _ => return Err(mismatch(ty.to_string(), value)),
    })
}

fn string_ty_of_tag(tag: u8) -> SeamType {
    match tag {
        TAG_BYTES => SeamType::Bytes,
        TAG_KEYWORD => SeamType::Keyword,
        TAG_SYMBOL => SeamType::Symbol,
        _ => SeamType::Str,
    }
}

fn payload_of(value: &Value, tag: u8) -> Result<Vec<u8>, Fault> {
    let s = match value {
        Value::Str(s) if tag == TAG_STR || tag == TAG_BYTES => s,
        Value::Symbol(s) if tag == TAG_SYMBOL => s,
        Value::Keyword(s) if tag == TAG_KEYWORD => s,
        _ => return Err(mismatch(format!("tag {tag}"), value)),
    };
    Ok(s.as_bytes().to_vec())
}

fn too_large(what: &str, size: u64) -> Fault {
    Fault::Marshal(MarshalRefusal::TooLarge {
        what: what.to_string(),
        size,
    })
}

fn mismatch(expected: String, value: &Value) -> Fault {
    Fault::Marshal(MarshalRefusal::TypeMismatch {
        expected,
        found: shown(value),
    })
}

fn place_extent(ctx: &mut Emit, pending: Pending) -> Result<(), Fault> {
    ctx.budget.enter()?;
    let out = place_extent_inner(ctx, pending);
    ctx.budget.exit();
    out
}

fn place_extent_inner(ctx: &mut Emit, pending: Pending) -> Result<(), Fault> {
    let slot_rel_at = ctx.layout.nodes[pending.node].slot_pos + NODE_HEADER;
    match &pending.ty {
        SeamType::Str | SeamType::Bytes | SeamType::Keyword | SeamType::Symbol => {
            let payload = payload_of(&pending.value, ctx.layout.nodes[pending.node].tag)?;
            let target = ctx.buf.len() as u64;
            ctx.buf.extend_from_slice(&payload);
            patch_rel(ctx, pending.node, slot_rel_at, target)?;
        }
        SeamType::List(elem) => {
            let target = align_up(ctx.buf.len() as u64, NODE_SLOT_ALIGN);
            zero_fill(&mut ctx.buf, target);
            let items = match &pending.value {
                Value::List(l) => l.iter().cloned().collect::<Vec<_>>(),
                _ => return Err(mismatch("list".into(), &pending.value)),
            };
            let mut elem_pendings = Vec::new();
            if let Some(s) = elem.scalar() {
                let mut cur = target;
                for item in &items {
                    cur = align_up(cur, s.align());
                    zero_fill(&mut ctx.buf, cur);
                    write_scalar(&mut ctx.buf, cur, s, item)?;
                    cur += s.size();
                }
            } else if elem.is_variable_node() {
                for item in &items {
                    let (p, _) = emit_variable_slot(ctx, elem, item, &mut elem_pendings)?;
                    elem_pendings.push(p);
                }
            } else if matches!(&**elem, SeamType::Struct(_)) {
                let stride = elem
                    .fixed_size()
                    .ok_or_else(|| too_large("list element stride", 0))?;
                for item in &items {
                    let end = emit_struct(ctx, elem, item, &mut elem_pendings)?;
                    zero_fill(&mut ctx.buf, target + align_up(end - target, stride));
                }
            } else {
                return Err(mismatch(elem.to_string(), &pending.value));
            }
            patch_rel(ctx, pending.node, slot_rel_at, target)?;
            for p in elem_pendings {
                place_extent(ctx, p)?;
            }
        }
        SeamType::Value => match ctx.layout.nodes[pending.node].tag {
            TAG_LIST => {
                let elem = SeamType::Value;
                let target = align_up(ctx.buf.len() as u64, NODE_SLOT_ALIGN);
                zero_fill(&mut ctx.buf, target);
                let items = match &pending.value {
                    Value::List(l) => l.iter().cloned().collect::<Vec<_>>(),
                    _ => return Err(mismatch("list".into(), &pending.value)),
                };
                let mut elem_pendings = Vec::new();
                for item in &items {
                    let (p, _) = emit_variable_slot(ctx, &elem, item, &mut elem_pendings)?;
                    elem_pendings.push(p);
                }
                patch_rel(ctx, pending.node, slot_rel_at, target)?;
                for p in elem_pendings {
                    place_extent(ctx, p)?;
                }
            }
            TAG_MAP => {
                let target = align_up(ctx.buf.len() as u64, NODE_SLOT_ALIGN);
                zero_fill(&mut ctx.buf, target);
                let entries = map_entries_sorted(&pending.value)?;
                let mut pair_pendings = Vec::new();
                for (k, v) in &entries {
                    let (kp, _k_end) =
                        emit_variable_slot(ctx, &SeamType::Value, k, &mut pair_pendings)?;
                    pair_pendings.push(kp);
                    let (vp, _v_end) =
                        emit_variable_slot(ctx, &SeamType::Value, v, &mut pair_pendings)?;
                    pair_pendings.push(vp);
                }
                patch_rel(ctx, pending.node, slot_rel_at, target)?;
                for p in pair_pendings {
                    place_extent(ctx, p)?;
                }
            }
            TAG_STR | TAG_BYTES | TAG_KEYWORD | TAG_SYMBOL => {
                let payload = payload_of(&pending.value, ctx.layout.nodes[pending.node].tag)?;
                let t = ctx.buf.len() as u64;
                ctx.buf.extend_from_slice(&payload);
                patch_rel(ctx, pending.node, slot_rel_at, t)?;
            }
            _ => {}
        },
        _ => return Err(mismatch(pending.ty.to_string(), &pending.value)),
    }
    Ok(())
}

fn patch_rel(ctx: &mut Emit, node: usize, slot_rel_at: u64, target: u64) -> Result<(), Fault> {
    let rel = target as i64 - slot_rel_at as i64;
    let width = reach_width(rel)?;
    let n = &mut ctx.layout.nodes[node];
    n.rel = rel;
    n.target = target;
    n.width = width;
    let at = slot_rel_at as usize;
    ctx.buf[at..at + 4].copy_from_slice(&(rel as i32).to_le_bytes());
    Ok(())
}

fn map_entries_sorted(value: &Value) -> Result<Vec<(Value, Value)>, Fault> {
    let Value::Map(m) = value else {
        return Err(mismatch("map".into(), value));
    };
    let mut entries: Vec<(MapKey, Value)> = m.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    entries.sort_by(|a, b| canonical_key_cmp(&a.0, &b.0));
    Ok(entries
        .into_iter()
        .map(|(k, v)| (k.to_value(), v))
        .collect())
}

fn key_rank(k: &MapKey) -> u8 {
    match k {
        MapKey::Nil => 0,
        MapKey::Bool(_) => 1,
        MapKey::Int(_) => 2,
        MapKey::Float(_) => 3,
        MapKey::Str(_) => 4,
        MapKey::Symbol(_) => 5,
        MapKey::Keyword(_) => 6,
    }
}

pub fn canonical_key_cmp(a: &MapKey, b: &MapKey) -> Ordering {
    let (ra, rb) = (key_rank(a), key_rank(b));
    if ra != rb {
        return ra.cmp(&rb);
    }
    match (a, b) {
        (MapKey::Bool(x), MapKey::Bool(y)) => x.cmp(y),
        (MapKey::Int(x), MapKey::Int(y)) => x.cmp(y),
        (MapKey::Float(x), MapKey::Float(y)) => x.cmp(y),
        (MapKey::Str(x), MapKey::Str(y)) => x.cmp(y),
        (MapKey::Symbol(x), MapKey::Symbol(y)) => x.cmp(y),
        (MapKey::Keyword(x), MapKey::Keyword(y)) => x.cmp(y),
        _ => Ordering::Equal,
    }
}

pub fn shown(value: &Value) -> String {
    match value {
        Value::Closure(_) | Value::NativeFn(_) | Value::Foreign(_) => {
            "a function or host object".to_string()
        }
        other => format!("{other:?}"),
    }
}
