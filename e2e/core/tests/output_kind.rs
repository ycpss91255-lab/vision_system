use e2e_core::OutputKind;

#[test]
fn from_name_maps_every_output_name_to_its_kind() {
    for (name, kind) in [
        ("mask_comparison", OutputKind::MaskComparison),
        ("object_geometry", OutputKind::ObjectGeometry),
        ("object_pose", OutputKind::ObjectPose),
        ("pose_comparison", OutputKind::PoseComparison),
        ("mark_offset", OutputKind::MarkOffset),
    ] {
        assert_eq!(OutputKind::from_name(name), Some(kind), "{name}");
        assert_eq!(kind.name(), name);
    }
}

#[test]
fn from_name_returns_none_for_an_unknown_name() {
    for name in [
        "unknown_kind",
        "",
        "MarkOffset",
        "mark-offset",
        " mark_offset",
    ] {
        assert_eq!(OutputKind::from_name(name), None, "{name:?}");
    }
}
