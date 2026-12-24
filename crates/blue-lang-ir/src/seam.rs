//! The blue-ir bridge: a checked module's records, unions and field
//! types become the seam types the layout engine lays out. `Dyn` — a
//! type the checker did not pin — is refused by name, never guessed
//! (`BLUE-SEAM.md` §1: no usize, no guessing).

use blue_lang_check::Ty;
use blue_seam::fault::{Fault, LayoutRefusal};
use blue_seam::ty::{SeamType, StructField, Variant};

use crate::{Module, RecordDef, UnionDef};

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

fn arm_struct(fields: &[crate::FieldDef]) -> Result<SeamType, Fault> {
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

#[derive(Clone, Debug, PartialEq)]
pub struct Crossing {
    pub function: String,
    pub callee: String,
    pub seam: String,
    pub args: Vec<blue_seam::cost::Path>,
    pub result: blue_seam::cost::Path,
}

impl Crossing {
    #[must_use]
    pub fn cost(&self) -> String {
        let args: Vec<String> = self.args.iter().map(ToString::to_string).collect();
        format!("[{}] → {}", args.join(", "), self.result)
    }
}

impl std::fmt::Display for Crossing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} → {} ({}): {}",
            self.function,
            self.callee,
            self.seam,
            self.cost()
        )
    }
}

pub fn crossings(modules: &[Module]) -> Vec<Crossing> {
    let mut out = Vec::new();
    for function in modules.iter().flat_map(|m| &m.functions) {
        for inst in function.blocks.iter().flat_map(|b| &b.insts) {
            let crate::Inst::SeamCall {
                callee,
                args,
                ty,
                seam,
                ..
            } = inst
            else {
                continue;
            };
            out.push(Crossing {
                function: function.name.clone(),
                callee: match callee {
                    crate::Callee::Fun(k) | crate::Callee::Builtin(k) => k.clone(),
                    crate::Callee::Value(v) => format!("{v:?}"),
                },
                seam: match seam {
                    crate::SeamKind::Host { capability } => {
                        format!("host {}", capability.spelling())
                    }
                    crate::SeamKind::Posture { from, to } => format!("posture {from:?} to {to:?}"),
                    crate::SeamKind::Checked { .. } => "checked".to_string(),
                },
                args: args
                    .iter()
                    .map(|v| {
                        function
                            .types
                            .get(v)
                            .map_or(blue_seam::cost::Path::Sized, path_of)
                    })
                    .collect(),
                result: path_of(ty),
            });
        }
    }
    out
}

fn path_of(ty: &Ty) -> blue_seam::cost::Path {
    seam_type_of_ty(ty)
        .ok()
        .and_then(|s| blue_seam::cost::path_of(&s).ok())
        .unwrap_or(blue_seam::cost::Path::Sized)
}
