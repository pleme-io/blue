//! The one way blue loads a native library: libc's `dlopen` and `dlsym`, the
//! lowest ABI, with no binding crate and nothing compiled or linked at build
//! time. A library or a symbol that is absent is a typed [`LoadError`], so a
//! caller falls back instead of failing to start.
//!
//! A [`Library`] is never unloaded: the code and data it maps may be reached
//! from any thread for as long as the process lives.

#![deny(unsafe_code)]

mod seam;

use std::path::{Path, PathBuf};

/// Why a library or one of its symbols could not be had.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LoadError {
    #[error("{path}: {reason}")]
    Open { path: PathBuf, reason: String },
    #[error("{path} does not export `{symbol}`")]
    Symbol { path: PathBuf, symbol: String },
}

/// A loaded native library.
#[derive(Debug)]
pub struct Library {
    handle: seam::Handle,
    path: PathBuf,
}

impl Library {
    /// Load the library at `path`, resolving every symbol now.
    pub fn open(path: &Path) -> Result<Library, LoadError> {
        let handle = seam::open(Some(path)).map_err(|reason| LoadError::Open {
            path: path.to_path_buf(),
            reason,
        })?;
        Ok(Library {
            handle,
            path: path.to_path_buf(),
        })
    }

    /// The running process and every library it has loaded.
    pub fn process() -> Result<Library, LoadError> {
        let path = PathBuf::from("<process>");
        let handle = seam::open(None).map_err(|reason| LoadError::Open {
            path: path.clone(),
            reason,
        })?;
        Ok(Library { handle, path })
    }

    /// Where the library was loaded from.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Whether the library exports `name`.
    pub fn exports(&self, name: &str) -> bool {
        seam::address(self.handle, name).is_some()
    }

    /// The symbol `name` as a `T`, a function pointer or a data pointer of the
    /// symbol's own type.
    ///
    /// # Safety
    ///
    /// `T` must be the type the library defines `name` with; this cannot be
    /// checked past its size, which must be a pointer's.
    #[allow(unsafe_code)]
    pub unsafe fn symbol<T: Copy>(&self, name: &str) -> Result<T, LoadError> {
        let missing = || LoadError::Symbol {
            path: self.path.clone(),
            symbol: name.to_string(),
        };
        let address = seam::address(self.handle, name).ok_or_else(missing)?;
        unsafe { seam::cast(address) }.ok_or_else(missing)
    }
}
