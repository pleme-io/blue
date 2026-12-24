#[test]
fn the_ir_bridge_maps_fixed_types_and_refuses_dyn_by_name() {
    use blue_lang_check::Ty;
    let t = blue_lang_ir::seam::seam_type_of_ty(&Ty::IntOf {
        signed: false,
        bits: 8,
    })
    .expect("u8");
    assert!(matches!(t, blue_seam::ty::SeamType::U8));
    let err = blue_lang_ir::seam::seam_type_of_ty(&Ty::Dyn).expect_err("dyn");
    assert!(format!("{err}").contains("unsupported seam type"), "{err}");
    let record = blue_lang_ir::RecordDef {
        name: "point".into(),
        key: "%root/point".into(),
        predicate: "%root/point?".into(),
        fields: vec![
            blue_lang_ir::FieldDef {
                name: "x".into(),
                ty: Ty::Int,
            },
            blue_lang_ir::FieldDef {
                name: "y".into(),
                ty: Ty::Float,
            },
        ],
    };
    let s = blue_lang_ir::seam::seam_type_of_record(&record).expect("record");
    assert!(matches!(s, blue_seam::ty::SeamType::Struct(_)), "{s:?}");
}

fn crossings_of(src: &str) -> Vec<blue_lang_ir::seam::Crossing> {
    use blue_lang_runtime::pipeline::{check_entry, Checking};
    use blue_lang_runtime::uses::{Entry, NoLoader};
    let checked = check_entry(Entry::anonymous(src), &NoLoader, None, Checking::Program)
        .expect("the program checks");
    assert!(checked.outcome.ok());
    blue_lang_ir::seam::crossings(&blue_lang_ir::lower(&checked).expect("the program lowers"))
}

#[test]
fn every_host_call_is_a_crossing_with_the_path_each_value_takes() {
    use blue_seam::cost::Path;
    let c =
        crossings_of("def main()\n  sleep_ms(5)\n  write_stdout(getenv(\"HOME\", \"x\"))\nend\n");
    let sleep = c
        .iter()
        .find(|x| x.callee == "sleep_ms")
        .expect("sleep_ms crosses");
    assert_eq!(sleep.seam, "host clock", "{sleep}");
    assert_eq!(sleep.args, vec![Path::Registers { words: 1 }], "{sleep}");
    let env = c
        .iter()
        .find(|x| x.callee == "getenv")
        .expect("getenv crosses");
    assert_eq!(env.seam, "host environment", "{env}");
    assert_eq!(env.args, vec![Path::Sized, Path::Sized], "{env}");
    assert_eq!(env.result, Path::Sized, "{env}");
    assert_eq!(
        env.to_string(),
        "%root/main → getenv (host environment): [sized, sized] → sized"
    );
}

#[test]
fn a_program_that_reaches_no_host_reports_no_crossing() {
    assert!(crossings_of("def main()\n  1 + 2\nend\n").is_empty());
}
