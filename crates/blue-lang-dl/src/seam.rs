#![allow(unsafe_code)]

use std::ffi::{c_void, CStr, CString};
use std::path::Path;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Handle(*mut c_void);

unsafe impl Send for Handle {}
unsafe impl Sync for Handle {}

pub(crate) fn open(path: Option<&Path>) -> Result<Handle, String> {
    let c = match path {
        Some(p) => Some(
            CString::new(p.as_os_str().as_encoded_bytes())
                .map_err(|_| "the path contains a NUL byte".to_string())?,
        ),
        None => None,
    };
    let raw = c.as_ref().map_or(std::ptr::null(), |c| c.as_ptr());
    let handle = unsafe { libc::dlopen(raw, libc::RTLD_NOW | libc::RTLD_LOCAL) };
    if handle.is_null() {
        return Err(last_error());
    }
    Ok(Handle(handle))
}

pub(crate) fn address(handle: Handle, name: &str) -> Option<*mut c_void> {
    let c = CString::new(name).ok()?;
    let p = unsafe { libc::dlsym(handle.0, c.as_ptr()) };
    (!p.is_null()).then_some(p)
}

pub(crate) unsafe fn cast<T: Copy>(address: *mut c_void) -> Option<T> {
    (std::mem::size_of::<T>() == std::mem::size_of::<*mut c_void>())
        .then(|| unsafe { std::mem::transmute_copy::<*mut c_void, T>(&address) })
}

fn last_error() -> String {
    let e = unsafe { libc::dlerror() };
    if e.is_null() {
        "dlopen failed".to_string()
    } else {
        unsafe { CStr::from_ptr(e) }.to_string_lossy().into_owned()
    }
}
