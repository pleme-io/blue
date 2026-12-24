use std::path::Path;

use blue_lang_dl::{Library, LoadError};

#[test]
fn the_process_exports_libc_and_a_function_found_there_runs() {
    let process = Library::process().expect("the process loads");
    assert!(process.exports("strlen"));
    let strlen: extern "C" fn(*const std::ffi::c_char) -> usize =
        unsafe { process.symbol("strlen") }.expect("strlen");
    assert_eq!(strlen(c"seam".as_ptr()), 4);
}

#[test]
fn an_absent_library_is_an_open_error_that_names_its_path() {
    let path = Path::new("/nonexistent/blue-lang-dl/libabsent.so");
    match Library::open(path) {
        Err(LoadError::Open { path: p, reason }) => {
            assert_eq!(p, path);
            assert!(!reason.is_empty());
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_absent_symbol_is_a_symbol_error_and_not_a_null_pointer() {
    let process = Library::process().expect("the process loads");
    assert!(!process.exports("blue_lang_dl_no_such_symbol"));
    let got = unsafe { process.symbol::<extern "C" fn()>("blue_lang_dl_no_such_symbol") };
    assert!(
        matches!(got, Err(LoadError::Symbol { symbol, .. }) if symbol == "blue_lang_dl_no_such_symbol")
    );
}

#[test]
fn a_type_that_is_not_pointer_sized_is_refused() {
    let process = Library::process().expect("the process loads");
    assert!(matches!(
        unsafe { process.symbol::<[u64; 2]>("strlen") },
        Err(LoadError::Symbol { .. })
    ));
}

#[test]
fn exactly_one_module_may_use_unsafe_and_it_is_the_seam() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let lib = std::fs::read_to_string(src.join("lib.rs")).expect("lib.rs");
    let seam = std::fs::read_to_string(src.join("seam.rs")).expect("seam.rs");
    assert!(lib.contains("#![deny(unsafe_code)]"));
    assert_eq!(
        lib.matches("allow(unsafe_code)").count(),
        1,
        "only `symbol`, whose contract is the caller's"
    );
    assert_eq!(seam.matches("allow(unsafe_code)").count(), 1);
    let manifest =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
            .expect("Cargo.toml");
    for linked in ["-sys", "bindgen", "libloading", "cc ="] {
        assert!(!manifest.contains(linked), "the crate depends on {linked}");
    }
}
