use crate::fault::Fault;
use crate::ty::{align_up, SeamType};

pub const REGISTER_BYTES: u64 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Path {
    Registers { words: u64 },
    Slice { bytes: u64 },
    Sized,
}

pub fn path_of(ty: &SeamType) -> Result<Path, Fault> {
    ty.validate()?;
    Ok(match (ty.is_tier0(), ty.fixed_size()) {
        (true, Some(n)) if n <= REGISTER_BYTES => Path::Registers {
            words: n.div_ceil(8).max(1),
        },
        (true, Some(_)) => Path::Slice {
            bytes: flat_bytes(ty)?,
        },
        _ => Path::Sized,
    })
}

pub fn flat_bytes(ty: &SeamType) -> Result<u64, Fault> {
    let size = ty.fixed_size().filter(|_| ty.is_tier0()).ok_or_else(|| {
        Fault::Layout(crate::fault::LayoutRefusal::UnsupportedType {
            ty: format!("{ty:?} is sized at runtime"),
        })
    })?;
    Ok(align_up(1, ty.align()?.max(1)) + written(ty, size)?)
}

fn written(ty: &SeamType, padded: u64) -> Result<u64, Fault> {
    let SeamType::Struct(fields) = ty else {
        return Ok(padded);
    };
    let mut cur = 0u64;
    for f in fields {
        cur = align_up(cur, f.ty.align()?);
        cur += f.ty.fixed_size().unwrap_or(0);
    }
    Ok(cur)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Crossing {
    pub register_words: u64,
    pub slice_bytes: u64,
    pub sized: u64,
}

pub fn crossing(params: &[SeamType], ret: &SeamType) -> Result<Crossing, Fault> {
    let mut c = Crossing::default();
    for ty in params.iter().chain(std::iter::once(ret)) {
        match path_of(ty)? {
            Path::Registers { words } => c.register_words += words,
            Path::Slice { bytes } => c.slice_bytes += bytes,
            Path::Sized => c.sized += 1,
        }
    }
    Ok(c)
}

impl std::fmt::Display for Path {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Path::Registers { words } => write!(f, "registers({words})"),
            Path::Slice { bytes } => write!(f, "slice({bytes} B)"),
            Path::Sized => f.write_str("sized"),
        }
    }
}
