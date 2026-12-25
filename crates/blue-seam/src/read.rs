//! The seam reader: field access is O(1) after verification — fixed
//! fields are one `base + offset` load from the type-computed offset,
//! variable regions one relative dereference. `to_value` rebuilds the
//! whole value; `struct_field` reads one field of a fixed-prefix struct
//! without touching the rest of the buffer.
//!
//! Only a `Verified` buffer enters here — the verifier's O(N) pass is the
//! price of every read being zero-copy. Every load is still bounds-checked:
//! a buffer that skipped the verifier reads as a typed fault, never a panic.

use std::sync::Arc;

use tatara_lisp_eval::value::MapKey;
use tatara_lisp_eval::Value;

use crate::fault::{Fault, MarshalRefusal, VerifyRefusal};
use crate::fuel::SeamBudget;
use crate::ty::{
    align_up, payload_align, Scalar, SeamType, ENUM_ALIGN, LEN_WIDTH, NODE_HEADER, NODE_SIZE,
    NODE_SLOT_ALIGN, TAG_BOOL, TAG_BYTES, TAG_FLOAT, TAG_INT, TAG_KEYWORD, TAG_LIST, TAG_MAP,
    TAG_NIL, TAG_STR, TAG_SYMBOL,
};
use crate::schema::{Catalogue, Schema, SHIPPING};
use crate::verify::Verified;

const READ_DEPTH_CAP: u32 = 1024;

static VALUE_TY: SeamType = SeamType::Value;

pub fn to_value(buf: &[u8], verified: &Verified) -> Result<Value, Fault> {
    to_value_of(buf, &SeamType::Value, verified)
}

pub fn to_value_of(buf: &[u8], ty: &SeamType, verified: &Verified) -> Result<Value, Fault> {
    to_value_in(buf, ty, verified, &SHIPPING)
}

pub fn to_value_in(
    buf: &[u8],
    ty: &SeamType,
    verified: &Verified,
    catalogue: &Catalogue,
) -> Result<Value, Fault> {
    let mut reader = Reader::new(buf, crate::verify::schema_of(buf, catalogue)?);
    let (value, _) = reader.read_at(ty, verified.root)?;
    Ok(value)
}

/// One field of a fixed-prefix struct, read without touching the rest of
/// the buffer: the offset comes from the type, an inline enum's size from
/// its tag byte, the value from one load.
pub fn struct_field(buf: &[u8], ty: &SeamType, root: u64, name: &str) -> Result<Value, Fault> {
    let SeamType::Struct(fields) = ty else {
        return Err(mismatch(ty.to_string(), "struct"));
    };
    let mut reader = Reader::new(buf, crate::verify::schema_of(buf, &SHIPPING)?);
    let mut cur = align_up(root, ty.align()?.max(1));
    for f in fields {
        if f.name == name {
            return reader.read_at(&f.ty, cur).map(|(v, _)| v);
        }
        cur = reader.end_of(&f.ty, cur)?;
    }
    Err(mismatch(format!("field {name}"), "absent"))
}

struct Reader<'b> {
    buf: &'b [u8],
    schema: &'static Schema,
    budget: SeamBudget,
}

impl<'b> Reader<'b> {
    fn new(buf: &'b [u8], schema: &'static Schema) -> Self {
        Self {
            buf,
            schema,
            budget: SeamBudget::bounded(READ_DEPTH_CAP, u64::MAX),
        }
    }

    fn slice(&self, at: u64, len: u64) -> Result<&'b [u8], Fault> {
        let end = at.checked_add(len).filter(|e| *e <= self.buf.len() as u64);
        match end {
            Some(end) => Ok(&self.buf[at as usize..end as usize]),
            None => Err(oob(at, len as i64, self.buf.len())),
        }
    }

    fn byte(&self, at: u64) -> Result<u8, Fault> {
        Ok(self.slice(at, 1)?[0])
    }

    fn array<const N: usize>(&self, at: u64) -> Result<[u8; N], Fault> {
        let mut out = [0u8; N];
        out.copy_from_slice(self.slice(at, N as u64)?);
        Ok(out)
    }

    fn read_at(&mut self, ty: &SeamType, cur: u64) -> Result<(Value, u64), Fault> {
        if let Some(s) = ty.scalar() {
            let at = align_up(cur, s.align());
            return Ok((self.scalar(at, s)?, at + s.size()));
        }
        self.budget.enter()?;
        let out = self.read_composite(ty, cur);
        self.budget.exit();
        out
    }

    fn read_composite(&mut self, ty: &SeamType, cur: u64) -> Result<(Value, u64), Fault> {
        match ty {
            SeamType::Struct(fields) => {
                let mut at = align_up(cur, ty.align()?.max(1));
                let mut entries = Vec::with_capacity(fields.len());
                for f in fields {
                    let (v, end) = self.read_at(&f.ty, at)?;
                    entries.push((MapKey::Keyword(Arc::from(f.name.as_str())), v));
                    at = end;
                }
                Ok((Value::map(entries), at))
            }
            SeamType::FixedArray { elem, len } => {
                let base = align_up(cur, ty.align()?.max(1));
                let stride = elem
                    .fixed_size()
                    .ok_or_else(|| mismatch(elem.to_string(), "variable-size element"))?;
                let total = stride.saturating_mul(*len as u64);
                self.slice(base, total)?;
                let mut items = Vec::with_capacity(*len as usize);
                for k in 0..*len as u64 {
                    items.push(self.read_at(elem, base + k * stride)?.0);
                }
                Ok((Value::list(items), base + total))
            }
            SeamType::Enum(_) => {
                let base = align_up(cur, ENUM_ALIGN);
                let (payload, pat) = self.enum_payload(ty, base)?;
                let (v, end) = self.read_at(payload, pat)?;
                Ok((v, end))
            }
            _ if ty.is_variable_node() => {
                let pos = align_up(cur, NODE_SLOT_ALIGN);
                Ok((self.node(ty, pos)?, pos + NODE_SIZE))
            }
            _ => Err(mismatch(ty.to_string(), "field")),
        }
    }

    fn end_of(&self, ty: &SeamType, cur: u64) -> Result<u64, Fault> {
        if let Some(s) = ty.scalar() {
            return Ok(align_up(cur, s.align()).saturating_add(s.size()));
        }
        match ty {
            SeamType::Struct(fields) => {
                let mut at = align_up(cur, ty.align()?.max(1));
                for f in fields {
                    at = self.end_of(&f.ty, at)?;
                }
                Ok(at)
            }
            SeamType::FixedArray { elem, len } => {
                let stride = elem
                    .fixed_size()
                    .ok_or_else(|| mismatch(elem.to_string(), "variable-size element"))?;
                Ok(align_up(cur, ty.align()?.max(1))
                    .saturating_add(stride.saturating_mul(*len as u64)))
            }
            SeamType::Enum(_) => {
                let (payload, pat) = self.enum_payload(ty, align_up(cur, ENUM_ALIGN))?;
                self.end_of(payload, pat)
            }
            _ if ty.is_variable_node() => {
                Ok(align_up(cur, NODE_SLOT_ALIGN).saturating_add(NODE_SIZE))
            }
            _ => Err(mismatch(ty.to_string(), "field")),
        }
    }

    fn enum_payload<'t>(&self, ty: &'t SeamType, base: u64) -> Result<(&'t SeamType, u64), Fault> {
        let SeamType::Enum(variants) = ty else {
            return Err(mismatch(ty.to_string(), "enum"));
        };
        let tag = self.byte(base)? as usize;
        let variant = variants.get(tag).ok_or_else(|| {
            Fault::Verify(VerifyRefusal::BadTag {
                at: base,
                tag: tag as u64,
                expected: format!("0..={}", variants.len().saturating_sub(1)),
            })
        })?;
        let pa = payload_align(&variant.ty)?;
        Ok((&variant.ty, align_up(base + 1, pa.max(1))))
    }

    fn node(&mut self, ty: &SeamType, pos: u64) -> Result<Value, Fault> {
        let raw = self.byte(pos)?;
        let tag = self
            .schema
            .layout_of(raw)
            .ok_or_else(|| {
                Fault::Verify(VerifyRefusal::BadTag {
                    at: pos,
                    tag: raw as u64,
                    expected: self.schema.readable(),
                })
            })?
            .code();
        let slot = pos + NODE_HEADER;
        Ok(match tag {
            TAG_NIL => Value::Nil,
            TAG_BOOL => Value::Bool(self.byte(slot)? == 1),
            TAG_INT => Value::Int(i64::from_le_bytes(self.array(slot)?)),
            TAG_FLOAT => Value::Float(f64::from_le_bytes(self.array(slot)?)),
            TAG_STR | TAG_BYTES | TAG_KEYWORD | TAG_SYMBOL => {
                let (target, len) = self.extent(pos)?;
                let bytes = self.slice(target, len)?;
                let s = std::str::from_utf8(bytes)
                    .map_err(|_| Fault::Verify(VerifyRefusal::BadUtf8 { at: target }))?;
                match tag {
                    TAG_KEYWORD => Value::Keyword(Arc::from(s)),
                    TAG_SYMBOL => Value::Symbol(Arc::from(s)),
                    _ => Value::Str(Arc::from(s)),
                }
            }
            TAG_LIST => {
                let elem = match ty {
                    SeamType::List(e) => &**e,
                    _ => &VALUE_TY,
                };
                let stride = elem
                    .fixed_size()
                    .ok_or_else(|| mismatch(elem.to_string(), "variable-size element"))?;
                let (target, count) = self.extent(pos)?;
                self.slice(target, stride.saturating_mul(count))?;
                let mut items = Vec::with_capacity(count as usize);
                for k in 0..count {
                    items.push(self.read_at(elem, target + k * stride)?.0);
                }
                Value::list(items)
            }
            TAG_MAP => {
                let (target, count) = self.extent(pos)?;
                self.slice(target, (2 * NODE_SIZE).saturating_mul(count))?;
                let mut entries = Vec::with_capacity(count as usize);
                for k in 0..count {
                    let at = target + k * 2 * NODE_SIZE;
                    let key = self.read_at(&VALUE_TY, at)?.0;
                    let value = self.read_at(&VALUE_TY, at + NODE_SIZE)?.0;
                    let mk = MapKey::from_value(&key).ok_or_else(|| {
                        Fault::Marshal(MarshalRefusal::UnhashableKey {
                            found: format!("{key:?}"),
                        })
                    })?;
                    entries.push((mk, value));
                }
                Value::map(entries)
            }
            _ => {
                return Err(Fault::Verify(VerifyRefusal::BadTag {
                    at: pos,
                    tag: tag as u64,
                    expected: format!("0..={TAG_MAP}"),
                }))
            }
        })
    }

    fn extent(&self, pos: u64) -> Result<(u64, u64), Fault> {
        let slot = pos + NODE_HEADER;
        let rel = i32::from_le_bytes(self.array(slot)?) as i64;
        let len = u32::from_le_bytes(self.array(slot + LEN_WIDTH)?) as u64;
        let target = (slot as i64)
            .checked_add(rel)
            .filter(|t| *t >= 0)
            .ok_or_else(|| oob(slot, rel, self.buf.len()))?;
        Ok((target as u64, len))
    }

    fn scalar(&self, at: u64, s: Scalar) -> Result<Value, Fault> {
        Ok(match s {
            Scalar::U8 => Value::Int(self.byte(at)? as i64),
            Scalar::U16 => Value::Int(u16::from_le_bytes(self.array(at)?) as i64),
            Scalar::U32 => Value::Int(u32::from_le_bytes(self.array(at)?) as i64),
            Scalar::U64 => Value::Int(u64::from_le_bytes(self.array(at)?) as i64),
            Scalar::I8 => Value::Int(i8::from_le_bytes(self.array(at)?) as i64),
            Scalar::I16 => Value::Int(i16::from_le_bytes(self.array(at)?) as i64),
            Scalar::I32 => Value::Int(i32::from_le_bytes(self.array(at)?) as i64),
            Scalar::I64 => Value::Int(i64::from_le_bytes(self.array(at)?)),
            Scalar::F32 => Value::Float(f32::from_le_bytes(self.array(at)?) as f64),
            Scalar::F64 => Value::Float(f64::from_le_bytes(self.array(at)?)),
            Scalar::Bool => Value::Bool(self.byte(at)? == 1),
        })
    }
}

fn oob(at: u64, rel: i64, len: usize) -> Fault {
    Fault::Verify(VerifyRefusal::OobOffset {
        at,
        rel,
        end: len as u64,
    })
}

fn mismatch(expected: String, found: &str) -> Fault {
    Fault::Marshal(MarshalRefusal::TypeMismatch {
        expected,
        found: found.to_string(),
    })
}
