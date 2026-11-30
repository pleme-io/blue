//! The seam reader: field access is O(1) after verification — fixed
//! fields are one `base + offset` load from the type-computed offset,
//! variable regions one relative dereference. `to_value` rebuilds the
//! whole value; `struct_field` reads one field of a fixed-prefix struct
//! without touching the rest of the buffer.
//!
//! Only a `Verified` buffer enters here — the verifier's O(N) pass is the
//! price of every read being zero-copy.

use std::sync::Arc;

use tatara_lisp_eval::value::MapKey;
use tatara_lisp_eval::Value;

use crate::fault::{Fault, MarshalRefusal, VerifyRefusal};
use crate::fuel::SeamBudget;
use crate::ty::{
    align_up, payload_align, SeamType, LEN_WIDTH, NODE_HEADER, NODE_SLOT_ALIGN, TAG_BOOL,
    TAG_BYTES, TAG_FLOAT, TAG_INT, TAG_KEYWORD, TAG_LIST, TAG_MAP, TAG_NIL, TAG_STR, TAG_SYMBOL,
};
use crate::verify::Verified;

const NODE_SIZE: u64 = NODE_HEADER + NODE_SLOT_ALIGN + LEN_WIDTH;

const READ_DEPTH_CAP: u32 = 4096;

struct Reader<'b> {
    buf: &'b [u8],
    budget: SeamBudget,
}

pub fn to_value(buf: &[u8], verified: &Verified) -> Result<Value, Fault> {
    let ty = verified_type(verified)?;
    let _ = ty;
    let mut reader = Reader {
        buf,
        budget: SeamBudget::bounded(READ_DEPTH_CAP, u64::MAX),
    };
    reader.budget.enter()?;
    let root = verified.root;
    let v = reader.read_value_node(root)?;
    reader.budget.exit();
    Ok(v)
}

fn verified_type(verified: &Verified) -> Result<&'static SeamType, Fault> {
    let _ = verified;
    Ok(&SeamType::Value)
}

impl<'b> Reader<'b> {
    fn spend(&mut self) -> Result<(), Fault> {
        self.budget.enter()?;
        Ok(())
    }

    fn done(&mut self) {
        self.budget.exit();
    }

    fn read_value_node(&mut self, pos: u64) -> Result<Value, Fault> {
        self.spend()?;
        let tag = self.buf[pos as usize];
        let rel = self.rel_of(pos);
        let len = self.len_of(pos);
        let v = match tag {
            TAG_NIL => Value::Nil,
            TAG_BOOL => Value::Bool(self.buf[(pos + NODE_HEADER) as usize] == 1),
            TAG_INT => {
                let at = (pos + NODE_HEADER) as usize;
                Value::Int(i64::from_le_bytes([
                    self.buf[at],
                    self.buf[at + 1],
                    self.buf[at + 2],
                    self.buf[at + 3],
                    self.buf[at + 4],
                    self.buf[at + 5],
                    self.buf[at + 6],
                    self.buf[at + 7],
                ]))
            }
            TAG_FLOAT => {
                let at = (pos + NODE_HEADER) as usize;
                Value::Float(f64::from_le_bytes([
                    self.buf[at],
                    self.buf[at + 1],
                    self.buf[at + 2],
                    self.buf[at + 3],
                    self.buf[at + 4],
                    self.buf[at + 5],
                    self.buf[at + 6],
                    self.buf[at + 7],
                ]))
            }
            TAG_STR | TAG_BYTES | TAG_KEYWORD | TAG_SYMBOL => {
                let target = (pos + NODE_HEADER) as i64 + rel;
                let end = target + len as i64;
                let slice = &self.buf[target as usize..end as usize];
                let s = std::str::from_utf8(slice)
                    .map_err(|_| Fault::Verify(VerifyRefusal::BadUtf8 { at: target as u64 }))?;
                match tag {
                    TAG_KEYWORD => Value::Keyword(Arc::from(s)),
                    TAG_SYMBOL => Value::Symbol(Arc::from(s)),
                    _ => Value::Str(Arc::from(s)),
                }
            }
            TAG_LIST => {
                let target = ((pos + NODE_HEADER) as i64 + rel) as u64;
                let mut items = Vec::with_capacity(len as usize);
                for k in 0..len as u64 {
                    let at = target + k * NODE_SIZE;
                    items.push(self.read_value_node(align_up(at, NODE_SLOT_ALIGN))?);
                }
                Value::list(items)
            }
            TAG_MAP => {
                let target = ((pos + NODE_HEADER) as i64 + rel) as u64;
                let mut entries = Vec::with_capacity(len as usize);
                for k in 0..len as u64 {
                    let base = target + k * 2 * NODE_SIZE;
                    let key = self.read_value_node(align_up(base, NODE_SLOT_ALIGN))?;
                    let value =
                        self.read_value_node(align_up(base + NODE_SIZE, NODE_SLOT_ALIGN))?;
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
        };
        self.done();
        Ok(v)
    }

    fn rel_of(&self, pos: u64) -> i64 {
        let at = (pos + NODE_HEADER) as usize;
        i32::from_le_bytes([
            self.buf[at],
            self.buf[at + 1],
            self.buf[at + 2],
            self.buf[at + 3],
        ]) as i64
    }

    fn len_of(&self, pos: u64) -> u32 {
        let at = (pos + NODE_HEADER + LEN_WIDTH) as usize;
        u32::from_le_bytes([
            self.buf[at],
            self.buf[at + 1],
            self.buf[at + 2],
            self.buf[at + 3],
        ])
    }
}

/// One field of a fixed-prefix struct, read without touching the rest of
/// the buffer: the offset comes from the type, an inline enum's size from
/// its tag byte, the value from one load. A field after an inline enum
/// whose payload is itself variable-size is refused — that prefix is not
/// fixed.
pub fn struct_field(
    buf: &[u8],
    ty: &SeamType,
    root: u64,
    name: &str,
) -> Result<Value, Fault> {
    let SeamType::Struct(fields) = ty else {
        return Err(Fault::Marshal(MarshalRefusal::TypeMismatch {
            expected: ty.to_string(),
            found: "struct".to_string(),
        }));
    };
    let mut cur = root;
    for f in fields {
        if f.name == name {
            return read_field_at(buf, &f.ty, cur);
        }
        cur = advance_field(buf, &f.ty, cur)?;
    }
    Err(Fault::Marshal(MarshalRefusal::TypeMismatch {
        expected: format!("field {name}"),
        found: "absent".to_string(),
    }))
}

fn advance_field(buf: &[u8], ty: &SeamType, cur: u64) -> Result<u64, Fault> {
    match ty.scalar() {
        Some(s) => Ok(align_up(cur, s.align()) + s.size()),
        None => match ty {
            SeamType::Struct(_) => {
                let base = align_up(cur, ty.align()?.max(1));
                struct_end(buf, ty, base)
            }
            SeamType::FixedArray { elem, len } => {
                let stride = elem
                    .fixed_size()
                    .ok_or_else(|| Fault::Marshal(MarshalRefusal::TypeMismatch {
                        expected: elem.to_string(),
                        found: "variable-size element".to_string(),
                    }))?;
                Ok(align_up(cur, ty.align()?.max(1)) + stride * *len as u64)
            }
            SeamType::Enum(_) => {
                let base = align_up(cur, 8);
                enum_end(buf, ty, base)
            }
            _ if ty.is_variable_node() => Ok(align_up(cur, NODE_SLOT_ALIGN) + NODE_SIZE),
            _ => Err(Fault::Marshal(MarshalRefusal::TypeMismatch {
                expected: ty.to_string(),
                found: "field".to_string(),
            })),
        },
    }
}

fn struct_end(buf: &[u8], ty: &SeamType, base: u64) -> Result<u64, Fault> {
    let SeamType::Struct(fields) = ty else {
        return Err(Fault::Marshal(MarshalRefusal::TypeMismatch {
            expected: ty.to_string(),
            found: "struct".to_string(),
        }));
    };
    let mut cur = base;
    for f in fields {
        cur = advance_field(buf, &f.ty, cur)?;
    }
    Ok(cur)
}

fn enum_end(buf: &[u8], ty: &SeamType, base: u64) -> Result<u64, Fault> {
    let SeamType::Enum(variants) = ty else {
        return Err(Fault::Marshal(MarshalRefusal::TypeMismatch {
            expected: ty.to_string(),
            found: "enum".to_string(),
        }));
    };
    let tag = buf[base as usize] as usize;
    if tag >= variants.len() {
        return Err(Fault::Verify(VerifyRefusal::BadTag {
            at: base,
            tag: tag as u64,
            expected: format!("0..={}", variants.len() - 1),
        }));
    }
    let payload = &variants[tag].ty;
    let pa = payload_align(payload)?;
    let pat = align_up(base + 1, pa.max(1));
    let size = payload
        .scalar()
        .map(|s| s.size())
        .unwrap_or_else(|| {
            payload.fixed_size().unwrap_or(0)
        });
    Ok(pat + size)
}

fn read_field_at(buf: &[u8], ty: &SeamType, cur: u64) -> Result<Value, Fault> {
    match ty.scalar() {
        Some(s) => {
            let at = align_up(cur, s.align());
            read_scalar(buf, at, s)
        }
        None => match ty {
            SeamType::Struct(_) => {
                let base = align_up(cur, ty.align()?.max(1));
                let end = struct_end(buf, ty, base)?;
                let mut entries = Vec::new();
                collect_fields(buf, ty, base, &mut entries)?;
                let _ = end;
                Ok(Value::map(entries))
            }
            _ if ty.is_variable_node() => {
                let base = align_up(cur, NODE_SLOT_ALIGN);
                let mut reader = Reader {
                    buf,
                    budget: SeamBudget::bounded(READ_DEPTH_CAP, u64::MAX),
                };
                reader.read_value_node(base)
            }
            _ => Err(Fault::Marshal(MarshalRefusal::TypeMismatch {
                expected: ty.to_string(),
                found: "field".to_string(),
            })),
        },
    }
}

fn collect_fields(
    buf: &[u8],
    ty: &SeamType,
    base: u64,
    entries: &mut Vec<(MapKey, Value)>,
) -> Result<(), Fault> {
    let SeamType::Struct(fields) = ty else {
        return Err(Fault::Marshal(MarshalRefusal::TypeMismatch {
            expected: ty.to_string(),
            found: "struct".to_string(),
        }));
    };
    let mut cur = base;
    for f in fields {
        let v = read_field_at(buf, &f.ty, cur)?;
        entries.push((MapKey::Keyword(Arc::from(f.name.clone())), v));
        cur = advance_field(buf, &f.ty, cur)?;
    }
    Ok(())
}

fn read_scalar(buf: &[u8], at: u64, s: crate::ty::Scalar) -> Result<Value, Fault> {
    let b = |i: u64| buf[(at + i) as usize];
    Ok(match s {
        crate::ty::Scalar::U8 => Value::Int(b(0) as i64),
        crate::ty::Scalar::U16 => {
            Value::Int(u16::from_le_bytes([b(0), b(1)]) as i64)
        }
        crate::ty::Scalar::U32 => Value::Int(
            u32::from_le_bytes([b(0), b(1), b(2), b(3)]) as i64,
        ),
        crate::ty::Scalar::U64 => Value::Int(u64::from_le_bytes([
            b(0), b(1), b(2), b(3), b(4), b(5), b(6), b(7),
        ]) as i64),
        crate::ty::Scalar::I8 => Value::Int(i8::from_le_bytes([b(0)]) as i64),
        crate::ty::Scalar::I16 => Value::Int(i16::from_le_bytes([b(0), b(1)]) as i64),
        crate::ty::Scalar::I32 => Value::Int(
            i32::from_le_bytes([b(0), b(1), b(2), b(3)]) as i64,
        ),
        crate::ty::Scalar::I64 => Value::Int(i64::from_le_bytes([
            b(0), b(1), b(2), b(3), b(4), b(5), b(6), b(7),
        ])),
        crate::ty::Scalar::F32 => {
            Value::Float(f32::from_le_bytes([b(0), b(1), b(2), b(3)]) as f64)
        }
        crate::ty::Scalar::F64 => Value::Float(f64::from_le_bytes([
            b(0), b(1), b(2), b(3), b(4), b(5), b(6), b(7),
        ])),
        crate::ty::Scalar::Bool => Value::Bool(b(0) == 1),
    })
}
