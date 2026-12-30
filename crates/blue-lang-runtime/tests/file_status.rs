#![cfg(all(feature = "host", unix))]

use tatara_lisp_eval::Value;

#[test]
fn a_link_is_followed_unless_asked_and_the_mode_is_the_permission_bits() {
    let dir = std::env::temp_dir().join(format!("blue-status-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    let file = dir.join("a");
    std::fs::write(&file, "abc").expect("a file");
    std::fs::set_permissions(
        &file,
        std::os::unix::fs::PermissionsExt::from_mode(0o4751),
    )
    .expect("its bits");
    std::os::unix::fs::symlink(&file, dir.join("l")).expect("a link");
    let src = format!(
        "a = file_status(\"{0}/l\")\nb = file_status(\"{0}/l\", false)\n\"#{{a.kind}} #{{a.size}} #{{a.mode}} #{{a.inode == b.inode}} #{{b.kind}}\"",
        dir.display()
    );
    let got = blue_lang_runtime::run(&src);
    let refused = blue_lang_runtime::run(&format!("file_status(\"{}\", 1)", dir.display()));
    std::fs::remove_dir_all(&dir).expect("the folder goes");
    match got.expect("runs").value {
        Value::Str(s) => assert_eq!(&*s, "file 3 2537 false link"),
        other => panic!("{other:?}"),
    }
    let why = refused.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(why.contains("follow is true or false"), "{why}");
}
