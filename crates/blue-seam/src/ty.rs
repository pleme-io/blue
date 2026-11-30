//! The seam's type grammar: the two-tier subset every backend agrees on.
//!
//! Tier 0 is the fixed subset — scalars, fixed arrays and fixed structs,
//! 16-byte base alignment, little-endian — readable by every backend
//! including eBPF and GPUs. Tier 1 adds the rich subset: relative-offset
//! strings, bytes, keywords, symbols, lists, maps and the universal
//! dynamic value. Tier 0 is a strict subset of Tier 1.

use std::fmt;

use crate::fault::{Fault, LayoutRefusal};

pub const VERSION: u8 = 1;

pub const TIER0_MAX_SCALAR_ALIGN: u64 = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SeamType {
    U8,
    U16,
    U32,
    U64,
    I8,
    I16,
    I32,
    I64,
    F32,
    F64,
    Bool,
    Str,
    Bytes,
    Keyword,
    Symbol,
    List(Box<SeamType>),
    FixedArray { elem: Box<SeamType>, len: u32 },
    Struct(Vec<StructField>),
    Enum(Vec<Variant>),
    Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StructField {
    pub name: String,
    pub ty: SeamType,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variant {
    pub name: String,
    pub ty: SeamType,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scalar {
    U8,
    U16,
    U32,
    U64,
    I8,
    I16,
    I32,
    I64,
    F32,
    F64,
    Bool,
}

impl Scalar {
    pub fn size(self) -> u64 {
        match self {
            Self::U8 | Self::I8 | Self::Bool => 1,
            Self::U16 | Self::I16 => 2,
            Self::U32 | Self::I32 | Self::F32 => 4,
            Self::U64 | Self::I64 | Self::F64 => 8,
        }
    }

    pub fn align(self) -> u64 {
        self.size()
    }
}

pub const TAG_NIL: u8 = 0;
pub const TAG_BOOL: u8 = 1;
pub const TAG_INT: u8 = 2;
pub const TAG_FLOAT: u8 = 3;
pub const TAG_STR: u8 = 4;
pub const TAG_BYTES: u8 = 5;
pub const TAG_KEYWORD: u8 = 6;
pub const TAG_SYMBOL: u8 = 7;
pub const TAG_LIST: u8 = 8;
pub const TAG_MAP: u8 = 9;

pub const NODE_HEADER: u64 = 8;
pub const NODE_SLOT_ALIGN: u64 = 8;
pub const LEN_WIDTH: u64 = 4;
pub const NODE_SIZE: u64 = NODE_HEADER + NODE_SLOT_ALIGN;
pub const ENUM_ALIGN: u64 = 8;

impl SeamType {
    pub fn scalar(&self) -> Option<Scalar> {
        Some(match self {
            Self::U8 => Scalar::U8,
            Self::U16 => Scalar::U16,
            Self::U32 => Scalar::U32,
            Self::U64 => Scalar::U64,
            Self::I8 => Scalar::I8,
            Self::I16 => Scalar::I16,
            Self::I32 => Scalar::I32,
            Self::I64 => Scalar::I64,
            Self::F32 => Scalar::F32,
            Self::F64 => Scalar::F64,
            Self::Bool => Scalar::Bool,
            _ => return None,
        })
    }

    pub fn tag(&self) -> Option<u8> {
        Some(match self {
            Self::Str => TAG_STR,
            Self::Bytes => TAG_BYTES,
            Self::Keyword => TAG_KEYWORD,
            Self::Symbol => TAG_SYMBOL,
            Self::List(_) => TAG_LIST,
            Self::Value => return None,
            _ => return None,
        })
    }

    pub fn is_variable_node(&self) -> bool {
        matches!(
            self,
            Self::Str | Self::Bytes | Self::Keyword | Self::Symbol | Self::List(_) | Self::Value
        )
    }

    pub fn is_tier0(&self) -> bool {
        match self {
            Self::U8
            | Self::U16
            | Self::U32
            | Self::U64
            | Self::I8
            | Self::I16
            | Self::I32
            | Self::I64
            | Self::F32
            | Self::F64
            | Self::Bool => true,
            Self::FixedArray { elem, .. } => elem.is_tier0(),
            Self::Struct(fields) => fields.iter().all(|f| f.ty.is_tier0()),
            _ => false,
        }
    }

    pub fn align(&self) -> Result<u64, Fault> {
        Ok(match self {
            Self::U8 | Self::I8 | Self::Bool => 1,
            Self::U16 | Self::I16 => 2,
            Self::U32 | Self::I32 | Self::F32 => 4,
            Self::U64 | Self::I64 | Self::F64 => 8,
            Self::Str
            | Self::Bytes
            | Self::Keyword
            | Self::Symbol
            | Self::List(_)
            | Self::Value => NODE_SLOT_ALIGN,
            Self::FixedArray { elem, .. } => elem.align()?,
            Self::Struct(fields) => fields
                .iter()
                .map(|f| f.ty.align())
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .max()
                .unwrap_or(1),
            Self::Enum(variants) => variants
                .iter()
                .map(|v| v.ty.align())
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .max()
                .unwrap_or(1)
                .max(ENUM_ALIGN),
        })
    }

    pub fn fixed_size(&self) -> Option<u64> {
        match self {
            Self::U8 | Self::I8 | Self::Bool => Some(1),
            Self::U16 | Self::I16 => Some(2),
            Self::U32 | Self::I32 | Self::F32 => Some(4),
            Self::U64 | Self::I64 | Self::F64 => Some(8),
            Self::Str
            | Self::Bytes
            | Self::Keyword
            | Self::Symbol
            | Self::List(_)
            | Self::Value => Some(NODE_SIZE),
            Self::FixedArray { elem, len } => {
                let es = elem.fixed_size()?;
                Some(es * *len as u64)
            }
            Self::Struct(fields) => {
                let mut cur = 0u64;
                let mut max_align = 1u64;
                for f in fields {
                    let a = f.ty.align().ok()?;
                    let s = f.ty.fixed_size()?;
                    cur = align_up(cur, a);
                    cur += s;
                    max_align = max_align.max(a);
                }
                Some(align_up(cur, max_align))
            }
            Self::Enum(_) => None,
        }
    }

    pub fn enum_payload_size(payload: &SeamType) -> Result<u64, Fault> {
        match payload.fixed_size() {
            Some(s) if payload.is_tier0() => Ok(s),
            _ => Err(Fault::Layout(LayoutRefusal::EnumPayloadNotFixed {
                ty: payload.to_string(),
            })),
        }
    }

    pub fn enum_node_size(&self) -> Result<u64, Fault> {
        let Self::Enum(variants) = self else {
            return Ok(0);
        };
        let mut max = 1u64;
        for v in variants {
            if matches!(v.ty, SeamType::Struct(_)) && !v.ty.is_tier0() {
                return Err(Fault::Layout(LayoutRefusal::EnumPayloadNotFixed {
                    ty: v.ty.to_string(),
                }));
            }
            let ps = SeamType::enum_payload_size(&v.ty)?;
            let pa = payload_align(&v.ty)?;
            max = max.max(align_up(1, pa) + ps);
        }
        Ok(max)
    }

    pub fn validate(&self) -> Result<(), Fault> {
        match self {
            Self::List(elem) => elem.validate(),
            Self::FixedArray { elem, .. } => elem.validate(),
            Self::Struct(fields) => {
                for f in fields {
                    f.ty.validate()?;
                }
                Ok(())
            }
            Self::Enum(variants) => {
                if variants.is_empty() {
                    return Err(Fault::Layout(LayoutRefusal::EmptyEnum));
                }
                if variants.len() > 256 {
                    return Err(Fault::Layout(LayoutRefusal::EnumTooLarge {
                        variants: variants.len(),
                    }));
                }
                for v in variants {
                    SeamType::enum_payload_size(&v.ty)?;
                }
                self.enum_node_size()?;
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

pub fn payload_align(ty: &SeamType) -> Result<u64, Fault> {
    Ok(match ty {
        SeamType::Struct(fields) => fields
            .iter()
            .map(|f| f.ty.align())
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .max()
            .unwrap_or(1),
        other => other.align()?,
    })
}

pub fn align_up(cur: u64, align: u64) -> u64 {
    if align == 0 {
        return cur;
    }
    cur.saturating_add(align - 1) / align * align
}

impl fmt::Display for SeamType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::U8 => write!(f, "u8"),
            Self::U16 => write!(f, "u16"),
            Self::U32 => write!(f, "u32"),
            Self::U64 => write!(f, "u64"),
            Self::I8 => write!(f, "i8"),
            Self::I16 => write!(f, "i16"),
            Self::I32 => write!(f, "i32"),
            Self::I64 => write!(f, "i64"),
            Self::F32 => write!(f, "f32"),
            Self::F64 => write!(f, "f64"),
            Self::Bool => write!(f, "bool"),
            Self::Str => write!(f, "str"),
            Self::Bytes => write!(f, "bytes"),
            Self::Keyword => write!(f, "keyword"),
            Self::Symbol => write!(f, "symbol"),
            Self::List(e) => write!(f, "list<{e}>"),
            Self::FixedArray { elem, len } => write!(f, "[{elem}; {len}]"),
            Self::Struct(fields) => {
                write!(f, "struct{{")?;
                for (i, field) in fields.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}: {}", field.name, field.ty)?;
                }
                write!(f, "}}")
            }
            Self::Enum(variants) => {
                write!(f, "enum{{")?;
                for (i, v) in variants.iter().enumerate() {
                    if i > 0 {
                        write!(f, " | ")?;
                    }
                    write!(f, "{}: {}", v.name, v.ty)?;
                }
                write!(f, "}}")
            }
            Self::Value => write!(f, "value"),
        }
    }
}
