//! The capability context structure and its refusal path
//! (`BLUE-SEAM.md` §4, DUCKDB-DOOR discipline): every zone receives ONLY
//! the function pointers for capabilities granted by `--allow` and the
//! Bluefile — a disallowed capability is absent from the vtable and
//! unlinked, so calling it is a typed refusal naming the capability, not
//! a null deref.
//!
//! The STRUCTURE and the refusal path are Phase 2; the actual wiring —
//! which capabilities a zone's Bluefile grants and where the pointers
//! come from — is Phase 5.

use crate::fault::{CapabilityRefusal, Fault};

pub struct CapabilityEntry {
    pub name: String,
    pub thunk: usize,
}

#[derive(Default)]
pub struct CapContext {
    entries: Vec<CapabilityEntry>,
}

impl CapContext {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn grant(mut self, name: &str, thunk: usize) -> Self {
        self.entries.push(CapabilityEntry {
            name: name.to_string(),
            thunk,
        });
        self
    }

    pub fn granted(&self, name: &str) -> bool {
        self.entries.iter().any(|e| e.name == name)
    }

    pub fn thunk_of(&self, name: &str) -> Result<usize, Fault> {
        self.entries
            .iter()
            .find(|e| e.name == name)
            .map(|e| e.thunk)
            .ok_or_else(|| {
                Fault::Capability(CapabilityRefusal::Unlinked {
                    capability: name.to_string(),
                })
            })
    }

    pub fn linked(&self) -> Vec<&str> {
        self.entries.iter().map(|e| e.name.as_str()).collect()
    }
}
