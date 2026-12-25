//! `blue-seam` — the canonical flat ABI of the stacked backends plan
//! (Phase 2, `docs/BACKENDS-PLAN.md`; the law is `docs/BLUE-SEAM.md`).
//!
//! Two tiers over one byte format:
//!
//! - **The layout engine** ([`ty`], [`write`]): type → Layout — size,
//!   align, field offsets, offset widths. Reach analysis picks the
//!   relative-offset width (1/2/4 bytes, signed, from the offset's own
//!   address); a distance no width reaches is a typed refusal, never a
//!   guess. Emission is the canonical preorder: positive relative
//!   offsets, zero-filled padding, no trailing garbage — the same value
//!   lays out to the same bytes.
//! - **The verifier** ([`verify`]): one ITERATIVE O(N) worklist over the
//!   type graph — alignment, relative-offset bounds, enum tags, UTF-8,
//!   an interval sweep for overlap, acyclicity — with the canonical-form
//!   check joined for signed buffers. Every refusal names its check
//!   (`oob_offset`, `bad_tag`, `overlap`, `non_canonical`, `bad_alignment`,
//!   `bad_utf8`, `bad_version`).
//! - **The read** ([`read`]): field access O(1) post-verification; a
//!   fixed-prefix struct's field is one `base + offset` load.
//! - **The marshalers** ([`marshal`]): Sexp↔SeamBuf both directions at
//!   the B0 boundary; the canonical emission makes the round-trip
//!   byte-stable (S1).
//! - **Ownership** ([`ownership`]): `SeamSlice` (borrowed loan),
//!   `OwnedSeamBuf` (owned transfer), `SeamCursor` (in-place out); the
//!   loan-drop invariant asserted in debug builds (`BLUE-SEAM.md` §7.5).
//! - **Budget** ([`fuel`]): the seam-depth tracker and the fuel counter —
//!   a runaway callee cannot starve the host.
//! - **Capabilities** ([`capability`]): the cap_ctx vtable structure and
//!   its refusal path — disallowed capabilities are unlinked, not stubbed
//!   (the actual wiring is Phase 5).
//! - **The type-hash handshake** ([`hash`]): BLAKE3 over the type's
//!   canonical preorder, 128-bit truncated — a mismatch fails at load.
//! - **The IR bridge** ([`ir`]): blue-ir records, unions and field types
//!   become seam types; `Dyn` is refused by name.

pub mod capability;
pub mod cost;
pub mod fault;
pub mod fuel;
pub mod hash;
pub mod marshal;
pub mod ownership;
pub mod read;
pub mod schema;
pub mod ty;
pub mod verify;
pub mod write;

pub use fault::Fault;
pub use fuel::SeamBudget;
pub use ownership::{Grantor, OwnedSeamBuf, SeamCursor, SeamSlice};
pub use schema::{Catalogue, Schema, OVERLAP_FIXTURE, SHIPPING};
pub use ty::SeamType;
pub use verify::{verify, verify_in, verify_signed, verify_signed_in, Verified};
pub use write::{to_flat, to_flat_in, Layout};

pub fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn hex_decode(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 2);
    let bytes = text.as_bytes();
    for pair in bytes.chunks(2) {
        let hi = hex_val(pair[0])?;
        let lo = hex_val(pair[1])?;
        out.push(hi * 16 + lo);
    }
    Some(out)
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
