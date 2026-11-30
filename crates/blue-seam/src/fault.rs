//! The seam's typed refusals. Every check the verifier and the layouter
//! perform names itself: a refused buffer says which check refused it,
//! never a bare error. The names are the spec's (`BLUE-SEAM.md` §4): the
//! fault battery asserts each row lands on its named refusal.

use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Layout(LayoutRefusal),
    Verify(VerifyRefusal),
    Marshal(MarshalRefusal),
    Budget(BudgetRefusal),
    Capability(CapabilityRefusal),
    Lifetime(LifetimeRefusal),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayoutRefusal {
    /// A relative offset no width reaches, even out-of-line at 4 bytes.
    Unreachable { slot: u64, target: u64 },
    /// An enum variant whose payload is not the fixed subset.
    EnumPayloadNotFixed { ty: String },
    /// An enum with no variants.
    EmptyEnum,
    /// An enum whose variant set exceeds the one tag byte.
    EnumTooLarge { variants: usize },
    /// A type the seam layout cannot represent.
    UnsupportedType { ty: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VerifyRefusal {
    /// A relative offset negative or resolving past the buffer's end.
    OobOffset { at: u64, rel: i64, end: u64 },
    /// A tag outside the variant set the type declares.
    BadTag { at: u64, tag: u64, expected: String },
    /// Two regions occupy the same bytes.
    Overlap { a: Interval, b: Interval },
    /// The bytes are not the canonical emission of what they parse to:
    /// nonzero padding, a backward or self-pointing offset (a cycle), a
    /// mispositioned slot, or trailing garbage.
    NonCanonical { at: u64, why: NonCanonical },
    /// A field or region at an offset its alignment forbids.
    BadAlignment { at: u64, align: u64 },
    /// A string region that is not valid UTF-8.
    BadUtf8 { at: u64 },
    /// A version tag the verifier does not know.
    BadVersion { tag: u8 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NonCanonical {
    ZeroOffset,
    Cyclic,
    NonzeroPadding,
    Mispositioned { expected: u64, found: u64 },
    TrailingGarbage { expected_end: u64, end: u64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Interval {
    pub start: u64,
    pub end: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarshalRefusal {
    /// A value does not match the type it is marshaled under.
    TypeMismatch { expected: String, found: String },
    /// A map entry's key is not a hashable scalar.
    UnhashableKey { found: String },
    /// A length or count beyond the format's u32 fields.
    TooLarge { what: String, size: u64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BudgetRefusal {
    TooDeep { depth: u32, max_depth: u32 },
    OutOfFuel { spent: u64, budget: u64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CapabilityRefusal {
    /// A capability absent from the vtable was called: unlinked, never
    /// stubbed (DUCKDB-DOOR discipline).
    Unlinked { capability: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LifetimeRefusal {
    /// A loan dropped while its grantor's allocation was not alive.
    GrantorGone,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Layout(r) => write!(f, "layout: {r}"),
            Self::Verify(r) => write!(f, "verify: {r}"),
            Self::Marshal(r) => write!(f, "marshal: {r}"),
            Self::Budget(r) => write!(f, "budget: {r}"),
            Self::Capability(r) => write!(f, "capability: {r}"),
            Self::Lifetime(r) => write!(f, "lifetime: {r}"),
        }
    }
}

impl fmt::Display for LayoutRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable { slot, target } => {
                write!(
                    f,
                    "unreachable: slot {slot} cannot reach target {target} in 4 bytes"
                )
            }
            Self::EnumPayloadNotFixed { ty } => {
                write!(f, "enum payload not fixed: {ty}")
            }
            Self::EmptyEnum => write!(f, "enum with no variants"),
            Self::EnumTooLarge { variants } => {
                write!(f, "enum too large: {variants} variants exceed one tag byte")
            }
            Self::UnsupportedType { ty } => write!(f, "unsupported seam type: {ty}"),
        }
    }
}

impl fmt::Display for VerifyRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OobOffset { at, rel, end } => {
                write!(f, "oob_offset: at {at} rel {rel} past end {end}")
            }
            Self::BadTag { at, tag, expected } => {
                write!(f, "bad_tag: at {at} tag {tag}, expected {expected}")
            }
            Self::Overlap { a, b } => {
                write!(
                    f,
                    "overlap: [{}, {}) and [{}, {})",
                    a.start, a.end, b.start, b.end
                )
            }
            Self::NonCanonical { at, why } => write!(f, "non_canonical: at {at} {why}"),
            Self::BadAlignment { at, align } => {
                write!(f, "bad_alignment: at {at}, wants {align}")
            }
            Self::BadUtf8 { at } => write!(f, "bad_utf8: at {at}"),
            Self::BadVersion { tag } => write!(f, "bad_version: {tag}"),
        }
    }
}

impl fmt::Display for NonCanonical {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroOffset => write!(f, "zero offset (cyclic)"),
            Self::Cyclic => write!(f, "cyclic region"),
            Self::NonzeroPadding => write!(f, "nonzero padding"),
            Self::Mispositioned { expected, found } => {
                write!(f, "mispositioned: expected {expected}, found {found}")
            }
            Self::TrailingGarbage { expected_end, end } => {
                write!(
                    f,
                    "trailing garbage: ends at {end}, structure ends at {expected_end}"
                )
            }
        }
    }
}

impl fmt::Display for MarshalRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TypeMismatch { expected, found } => {
                write!(f, "type mismatch: expected {expected}, found {found}")
            }
            Self::UnhashableKey { found } => write!(f, "unhashable map key: {found}"),
            Self::TooLarge { what, size } => write!(f, "too large: {what} is {size}"),
        }
    }
}

impl fmt::Display for BudgetRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooDeep { depth, max_depth } => {
                write!(f, "too deep: {depth} > {max_depth}")
            }
            Self::OutOfFuel { spent, budget } => write!(f, "out of fuel: {spent} > {budget}"),
        }
    }
}

impl fmt::Display for CapabilityRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unlinked { capability } => write!(f, "capability unlinked: {capability}"),
        }
    }
}

impl fmt::Display for LifetimeRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GrantorGone => write!(f, "grantor gone at loan drop"),
        }
    }
}

impl std::error::Error for Fault {}
