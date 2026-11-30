//! The IR type-hash handshake (`BLUE-SEAM.md` §4): BLAKE3 over the type
//! layout's canonical preorder serialization, truncated to 128 bits. Both
//! sides of a boundary compile from the same hash — a mismatch fails at
//! load time, never silently misreads.

use blake3::Hasher;

use crate::ty::SeamType;

pub const TYPE_HASH_LEN: usize = 16;

pub fn type_hash(ty: &SeamType) -> [u8; TYPE_HASH_LEN] {
    let mut hasher = Hasher::new();
    hash_type(ty, &mut hasher);
    let out = hasher.finalize();
    let mut hash = [0u8; TYPE_HASH_LEN];
    hash.copy_from_slice(&out.as_bytes()[..TYPE_HASH_LEN]);
    hash
}

fn hash_type(ty: &SeamType, hasher: &mut Hasher) {
    match ty {
        SeamType::U8 => {
            hasher.update(&[0, 0]);
        }
        SeamType::U16 => {
            hasher.update(&[0, 1]);
        }
        SeamType::U32 => {
            hasher.update(&[0, 2]);
        }
        SeamType::U64 => {
            hasher.update(&[0, 3]);
        }
        SeamType::I8 => {
            hasher.update(&[0, 4]);
        }
        SeamType::I16 => {
            hasher.update(&[0, 5]);
        }
        SeamType::I32 => {
            hasher.update(&[0, 6]);
        }
        SeamType::I64 => {
            hasher.update(&[0, 7]);
        }
        SeamType::F32 => {
            hasher.update(&[0, 8]);
        }
        SeamType::F64 => {
            hasher.update(&[0, 9]);
        }
        SeamType::Bool => {
            hasher.update(&[0, 10]);
        }
        SeamType::Str => {
            hasher.update(&[0, 11]);
        }
        SeamType::Bytes => {
            hasher.update(&[0, 12]);
        }
        SeamType::Keyword => {
            hasher.update(&[0, 13]);
        }
        SeamType::Symbol => {
            hasher.update(&[0, 14]);
        }
        SeamType::Value => {
            hasher.update(&[0, 15]);
        }
        SeamType::List(elem) => {
            hasher.update(&[1]);
            hash_type(elem, hasher);
        }
        SeamType::FixedArray { elem, len } => {
            hasher.update(&[2]);
            hash_type(elem, hasher);
            hasher.update(&len.to_le_bytes());
        }
        SeamType::Struct(fields) => {
            hasher.update(&[3]);
            hasher.update(&(fields.len() as u32).to_le_bytes());
            for f in fields {
                hash_str(&f.name, hasher);
                hash_type(&f.ty, hasher);
            }
        }
        SeamType::Enum(variants) => {
            hasher.update(&[4]);
            hasher.update(&(variants.len() as u32).to_le_bytes());
            for v in variants {
                hash_str(&v.name, hasher);
                hash_type(&v.ty, hasher);
            }
        }
    }
}

fn hash_str(s: &str, hasher: &mut Hasher) {
    hasher.update(&(s.len() as u32).to_le_bytes());
    hasher.update(s.as_bytes());
}
