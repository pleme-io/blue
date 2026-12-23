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
