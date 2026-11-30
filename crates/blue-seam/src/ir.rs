//! The blue-ir bridge: a checked module's records, unions and field
//! types become the seam types the layout engine lays out. `Dyn` — a
//! type the checker did not pin — is refused by name, never guessed
//! (`BLUE-SEAM.md` §1: no usize, no guessing).

use blue_lang_check::Ty;
use blue_lang_ir::{Module, RecordDef, UnionDef};

use crate::fault::{Fault, LayoutRefusal};
use crate::ty::{SeamType, StructField, Variant};

pub fn seam_type_of_ty(ty: &Ty) -> Result<SeamType, Fault> {
    Ok(match ty {
        Ty::IntOf { signed, bits } => match (signed, bits) {
            (false, 8) => SeamType::U8,
            (false, 16) => SeamType::U16,
            (false, 32) => SeamType::U32,
            (false, 64) => SeamType::U64,
            (true, 8) => SeamType::I8,
            (true, 16) => SeamType::I16,
            (true, 32) => SeamType::I32,
            (true, 64) => SeamType::I64,
            _ => return Err(unsupported(ty)),
        },
        Ty::Int => SeamType::I64,
        Ty::Float => SeamType::F64,
        Ty::Str => SeamType::Str,
        Ty::Bool => SeamType::Bool,
        Ty::Sym => SeamType::Symbol,
        Ty::Nil => SeamType::Value,
        Ty::List(elem) => SeamType::List(Box::new(seam_type_of_ty(elem)?)),
        Ty::Map(_, _) => SeamType::Value,
        _ => return Err(unsupported(ty)),
    })
}

fn unsupported(ty: &Ty) -> Fault {
    Fault::Layout(LayoutRefusal::UnsupportedType {
        ty: format!("{ty:?}"),
    })
}

pub fn seam_type_of_record(record: &RecordDef) -> Result<SeamType, Fault> {
    let mut fields = Vec::with_capacity(record.fields.len());
    for f in &record.fields {
        fields.push(StructField {
            name: f.name.clone(),
            ty: seam_type_of_ty(&f.ty)?,
        });
    }
    Ok(SeamType::Struct(fields))
}

pub fn seam_type_of_union(union: &UnionDef) -> Result<SeamType, Fault> {
    let mut variants = Vec::with_capacity(union.arms.len());
    for arm in &union.arms {
        variants.push(Variant {
            name: arm.record.clone(),
            ty: arm_struct(&arm.fields)?,
        });
    }
    Ok(SeamType::Enum(variants))
}

fn arm_struct(fields: &[blue_lang_ir::FieldDef]) -> Result<SeamType, Fault> {
    let mut out = Vec::with_capacity(fields.len());
    for f in fields {
        out.push(StructField {
            name: f.name.clone(),
            ty: seam_type_of_ty(&f.ty)?,
        });
    }
    Ok(SeamType::Struct(out))
}

pub fn seam_type_of_module(module: &Module, ty: &Ty) -> Result<SeamType, Fault> {
    match ty {
        Ty::Record(name) => module
            .records
            .iter()
            .find(|r| r.name == *name)
            .ok_or_else(|| {
                Fault::Layout(LayoutRefusal::UnsupportedType {
                    ty: format!("record {name}"),
                })
            })
            .and_then(seam_type_of_record),
        Ty::Union(name, _) => module
            .unions
            .iter()
            .find(|u| u.name == *name)
            .ok_or_else(|| {
                Fault::Layout(LayoutRefusal::UnsupportedType {
                    ty: format!("union {name}"),
                })
            })
            .and_then(seam_type_of_union),
        other => seam_type_of_ty(other),
    }
}
