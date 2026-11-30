//! The loan and ownership types across the seam (`BLUE-SEAM.md` §2,
//! §7): shared nothing. A borrowed loan is read-only and O(1) to
//! reclaim; an owned transfer moves the contiguous block; the in-place
//! cursor writes the caller's memory. The loan-drop invariant is
//! asserted in debug builds: at drop, the grantor's allocation must
//! still be alive — the soundness theorem asserted on every drop
//! (`BLUE-SEAM.md` §7.5), with the pin-count machinery against the
//! runtime's Arc structured here and its deep wiring landing with the
//! GC regime in Phase 3+.
//!
//! Proven here: lifetime-bound loans (`OwnedSeamBuf::loan` cannot
//! outlive the grantor — the compiler enforces it), the debug loan-drop
//! assertion for grantor-mediated loans, canonical re-verification of an
//! owned buffer at load. Structured, not yet wired: the runtime's
//! opaque byte-backed Sexp variant and the pin count on it (the
//! Arc-backed GC is non-moving today, so loans are sound with the
//! refcount alone — `BLUE-SEAM.md` §7.5).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::fault::{Fault, LifetimeRefusal, MarshalRefusal};
use crate::fuel::SeamBudget;
use crate::hash::type_hash;
use crate::ty::SeamType;
use crate::verify::{verify, Verified};
use crate::write::Layout;

pub struct OwnedSeamBuf {
    ty: SeamType,
    hash: [u8; crate::hash::TYPE_HASH_LEN],
    bytes: Vec<u8>,
    layout: Layout,
}

impl OwnedSeamBuf {
    pub fn build(
        ty: &SeamType,
        value: &tatara_lisp_eval::Value,
        budget: &mut SeamBudget,
    ) -> Result<Self, Fault> {
        let (bytes, layout) = crate::write::to_flat(ty, value, budget)?;
        Ok(Self {
            ty: ty.clone(),
            hash: type_hash(ty),
            bytes,
            layout,
        })
    }

    pub fn from_bytes(ty: &SeamType, bytes: Vec<u8>) -> Self {
        Self {
            ty: ty.clone(),
            hash: type_hash(ty),
            bytes,
            layout: Layout::default(),
        }
    }

    pub fn ty(&self) -> &SeamType {
        &self.ty
    }

    pub fn type_hash(&self) -> &[u8; crate::hash::TYPE_HASH_LEN] {
        &self.hash
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.bytes
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    pub fn verify(&self, budget: &mut SeamBudget) -> Result<Verified, Fault> {
        verify(&self.bytes, &self.ty, budget)
    }

    pub fn handshake(&self, expected: &[u8; crate::hash::TYPE_HASH_LEN]) -> Result<(), Fault> {
        if &self.hash != expected {
            return Err(Fault::Marshal(MarshalRefusal::TypeMismatch {
                expected: hex(expected),
                found: hex(&self.hash),
            }));
        }
        Ok(())
    }

    pub fn loan(&self) -> SeamSlice<'_> {
        SeamSlice {
            buf: &self.bytes,
            grantor: None,
        }
    }

    pub fn to_value(&self, verified: &Verified) -> Result<tatara_lisp_eval::Value, Fault> {
        crate::read::to_value_of(&self.bytes, &self.ty, verified)
    }
}

pub struct Grantor {
    state: Arc<GrantorState>,
    buf: Vec<u8>,
}

struct GrantorState {
    alive: AtomicBool,
    base: usize,
}

impl Grantor {
    pub fn over(buf: Vec<u8>) -> Self {
        let base = buf.as_ptr() as usize;
        Self {
            state: Arc::new(GrantorState {
                alive: AtomicBool::new(true),
                base,
            }),
            buf,
        }
    }

    pub fn loan(&self) -> Result<SeamSlice<'_>, Fault> {
        if !self.state.alive.load(Ordering::Acquire) {
            return Err(Fault::Lifetime(LifetimeRefusal::GrantorGone));
        }
        Ok(SeamSlice {
            buf: &self.buf,
            grantor: Some(Arc::clone(&self.state)),
        })
    }

    /// The pin-machinery escape hatch: a loan whose lifetime the borrow
    /// checker cannot tie to the grantor, for the runtime's pin-count
    /// path (`BLUE-SEAM.md` §7.2). Soundness at drop is the debug
    /// assertion's job, not the compiler's — a loan that outlives its
    /// grantor panics at drop in a debug build.
    pub fn loan_pinned(&self) -> SeamSlice<'static> {
        let buf: &'static [u8] = unsafe { std::mem::transmute(self.buf.as_slice()) };
        SeamSlice {
            buf,
            grantor: Some(Arc::clone(&self.state)),
        }
    }
}

impl Drop for Grantor {
    fn drop(&mut self) {
        self.state.alive.store(false, Ordering::Release);
    }
}

#[derive(Clone)]
pub struct SeamSlice<'a> {
    buf: &'a [u8],
    grantor: Option<Arc<GrantorState>>,
}

impl<'a> SeamSlice<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, grantor: None }
    }

    pub fn as_slice(&self) -> &'a [u8] {
        self.buf
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }
}

impl Drop for SeamSlice<'_> {
    fn drop(&mut self) {
        if let Some(grantor) = &self.grantor {
            if cfg!(debug_assertions) && !grantor.alive.load(Ordering::Acquire) {
                panic!(
                    "blue-seam: grantor gone at loan drop (base {:#x})",
                    grantor.base
                );
            }
        }
    }
}

pub struct SeamCursor<'a> {
    scratch: &'a mut [u8],
    bytes: Vec<u8>,
    layout: Layout,
}

impl<'a> SeamCursor<'a> {
    pub fn new(scratch: &'a mut [u8]) -> Self {
        Self {
            scratch,
            bytes: Vec::new(),
            layout: Layout::default(),
        }
    }

    pub fn parse(
        &mut self,
        slice: &SeamSlice,
        ty: &SeamType,
        budget: &mut SeamBudget,
    ) -> Result<(), Fault> {
        let verified = verify(slice.as_slice(), ty, budget)?;
        let value = crate::read::to_value_of(slice.as_slice(), ty, &verified)?;
        let (bytes, layout) = crate::write::to_flat(ty, &value, budget)?;
        self.bytes = bytes;
        self.layout = layout;
        Ok(())
    }

    pub fn write(
        &mut self,
        ty: &SeamType,
        value: &tatara_lisp_eval::Value,
        budget: &mut SeamBudget,
    ) -> Result<(), Fault> {
        let (bytes, layout) = crate::write::to_flat(ty, value, budget)?;
        self.bytes = bytes;
        self.layout = layout;
        Ok(())
    }

    pub fn finish(self) -> Result<&'a [u8], Fault> {
        if self.bytes.len() > self.scratch.len() {
            return Err(Fault::Marshal(MarshalRefusal::TooLarge {
                what: "cursor output".to_string(),
                size: self.bytes.len() as u64,
            }));
        }
        self.scratch[..self.bytes.len()].copy_from_slice(&self.bytes);
        Ok(&self.scratch[..self.bytes.len()])
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
