mod common;

use common::fc;
use e2e_core::*;

fn sorted(mut e: Expected) -> Vec<FieldCheck> {
    e.checks
        .sort_by(|a, b| (a.output, &a.field).cmp(&(b.output, &b.field)));
    e.checks
}

#[test]
fn parses_mask_and_pose_comparison_sections() {
    let text = r#"
[mask_comparison]
centroid_distance = { value = 12.0, tol = 1.0 }
non_overlap_pixels = { value = 340, tol = 10 }

[pose_comparison]
distance = { value = 0.05, tol = 0.005 }
"#;
    let got = Expected::parse(text).expect("valid expected.toml");
    assert_eq!(
        sorted(got),
        vec![
            fc(OutputKind::MaskComparison, "centroid_distance", 12.0, 1.0),
            fc(
                OutputKind::MaskComparison,
                "non_overlap_pixels",
                340.0,
                10.0
            ),
            fc(OutputKind::PoseComparison, "distance", 0.05, 0.005),
        ]
    );
}

#[test]
fn parses_object_geometry_and_object_pose_sections() {
    let text = r#"
[object_geometry]
centroid_z = { value = 0.8, tol = 0.01 }

[object_pose]
position_x = { value = 0.1, tol = 0.01 }
"#;
    let got = Expected::parse(text).expect("valid expected.toml");
    assert_eq!(
        sorted(got),
        vec![
            fc(OutputKind::ObjectGeometry, "centroid_z", 0.8, 0.01),
            fc(OutputKind::ObjectPose, "position_x", 0.1, 0.01),
        ]
    );
}

#[test]
fn an_empty_file_has_no_checks() {
    assert_eq!(
        Expected::parse("").expect("empty is valid"),
        Expected::default()
    );
}

fn parse_err(text: &str) -> String {
    match Expected::parse(text) {
        Ok(e) => panic!("expected a parse error, got {e:?}"),
        Err(e) => e.to_string(),
    }
}

#[test]
fn an_unknown_field_is_an_error_naming_it() {
    let msg = parse_err("[mask_comparison]\ncentroid_distanse = { value = 1.0, tol = 0.1 }\n");
    assert!(msg.contains("centroid_distanse"), "{msg}");
}

#[test]
fn a_field_of_another_output_is_an_error() {
    let msg = parse_err("[mask_comparison]\ndistance = { value = 1.0, tol = 0.1 }\n");
    assert!(msg.contains("distance"), "{msg}");
}

#[test]
fn an_unknown_section_is_an_error_naming_it() {
    let msg = parse_err("[mask_compare]\ncentroid_distance = { value = 1.0, tol = 0.1 }\n");
    assert!(msg.contains("mask_compare"), "{msg}");
}

#[test]
fn a_missing_tol_is_an_error() {
    let msg = parse_err("[pose_comparison]\ndistance = { value = 0.05 }\n");
    assert!(msg.contains("tol"), "{msg}");
}

#[test]
fn an_unknown_key_in_a_check_is_an_error() {
    let msg = parse_err("[pose_comparison]\ndistance = { value = 0.05, tolerance = 0.01 }\n");
    assert!(msg.contains("tolerance"), "{msg}");
}

#[test]
fn a_bare_number_instead_of_value_and_tol_is_an_error() {
    let msg = parse_err("[pose_comparison]\ndistance = 0.05\n");
    assert!(msg.contains("distance"), "{msg}");
}

#[test]
fn minus_one_as_expected_overlap_pixels_is_an_error() {
    parse_err("[mask_comparison]\noverlap_pixels = { value = -1, tol = 10 }\n");
}

#[test]
fn minus_one_as_expected_non_overlap_pixels_is_an_error() {
    parse_err("[mask_comparison]\nnon_overlap_pixels = { value = -1, tol = 10 }\n");
}

#[test]
fn minus_one_point_zero_as_expected_value_is_an_error_naming_the_field() {
    let msg = parse_err("[mask_comparison]\noverlap_pixels = { value = -1.0, tol = 10 }\n");
    assert!(msg.contains("mask_comparison.overlap_pixels"), "{msg}");
}

#[test]
fn a_negative_tol_is_an_error() {
    let msg = parse_err("[pose_comparison]\ndistance = { value = 0.05, tol = -0.01 }\n");
    assert!(msg.contains("tol"), "{msg}");
}

#[test]
fn a_non_numeric_value_is_an_error() {
    let msg = parse_err("[pose_comparison]\ndistance = { value = \"near\", tol = 0.01 }\n");
    assert!(msg.contains("distance"), "{msg}");
}

#[test]
fn malformed_toml_is_an_error() {
    parse_err("[mask_comparison\ncentroid_distance = { value = 1.0, tol = 0.1 }\n");
}

fn assert_non_finite_rejected(check: &str) {
    let msg = parse_err(&format!("[pose_comparison]\ndistance = {check}\n"));
    assert!(msg.contains("pose_comparison"), "{check}: {msg}");
    assert!(msg.contains("distance"), "{check}: {msg}");
}

#[test]
fn an_infinite_tol_is_an_error() {
    assert_non_finite_rejected("{ value = 0.05, tol = inf }");
}

#[test]
fn a_nan_tol_is_an_error() {
    assert_non_finite_rejected("{ value = 0.05, tol = nan }");
}

#[test]
fn an_infinite_value_is_an_error() {
    assert_non_finite_rejected("{ value = inf, tol = 0.01 }");
}

#[test]
fn a_negative_infinite_value_is_an_error() {
    assert_non_finite_rejected("{ value = -inf, tol = 0.01 }");
}

#[test]
fn a_nan_value_is_an_error() {
    assert_non_finite_rejected("{ value = nan, tol = 0.01 }");
}
