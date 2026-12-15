mod common;

use common::*;
use e2e_core::*;

#[test]
fn all_four_outputs_with_the_same_request_id_pass() {
    assert_eq!(
        check_requested(&collected_ok(), &expected(), FOUR_LINE_OUTPUTS),
        vec![]
    );
}

#[test]
fn one_output_with_another_request_id_is_named() {
    let mut c = collected_ok();
    c.object_pose = out("r0", vec![pose()]);
    assert_eq!(
        check_requested(&c, &expected(), FOUR_LINE_OUTPUTS),
        vec![Violation::RequestIdMismatch {
            output: OutputKind::ObjectPose,
            expected: "r1".into(),
            actual: "r0".into(),
        }]
    );
}

#[test]
fn a_missing_output_is_a_violation() {
    let mut c = collected_ok();
    c.object_geometry = None;
    assert_eq!(
        check_requested(&c, &expected(), FOUR_LINE_OUTPUTS),
        vec![Violation::Missing {
            output: OutputKind::ObjectGeometry
        }]
    );
}

#[test]
fn a_missing_output_is_reported_even_without_checks_for_it() {
    let mut c = collected_ok();
    c.pose_comparison = None;
    assert_eq!(
        check_requested(&c, &Expected::default(), FOUR_LINE_OUTPUTS),
        vec![Violation::Missing {
            output: OutputKind::PoseComparison
        }]
    );
}

#[test]
fn centroid_distance_outside_tolerance_names_field_actual_expected_tol() {
    let mut c = collected_ok();
    c.mask_comparison = out("r1", vec![mask(14.0, 340)]);
    assert_eq!(
        check_requested(&c, &expected(), FOUR_LINE_OUTPUTS),
        vec![Violation::OutOfTolerance {
            output: OutputKind::MaskComparison,
            index: 0,
            field: "centroid_distance".into(),
            actual: 14.0,
            expected: 12.0,
            tol: 1.0,
        }]
    );
}

#[test]
fn non_overlap_pixels_outside_tolerance_is_a_violation() {
    let mut c = collected_ok();
    c.mask_comparison = out("r1", vec![mask(12.0, 351)]);
    assert_eq!(
        check_requested(&c, &expected(), FOUR_LINE_OUTPUTS),
        vec![Violation::OutOfTolerance {
            output: OutputKind::MaskComparison,
            index: 0,
            field: "non_overlap_pixels".into(),
            actual: 351.0,
            expected: 340.0,
            tol: 10.0,
        }]
    );
}

#[test]
fn pose_comparison_distance_outside_tolerance_is_a_violation() {
    let mut c = collected_ok();
    c.pose_comparison = out("r1", vec![pose_cmp(0.06)]);
    assert_eq!(
        check_requested(&c, &expected(), FOUR_LINE_OUTPUTS),
        vec![Violation::OutOfTolerance {
            output: OutputKind::PoseComparison,
            index: 0,
            field: "distance".into(),
            actual: 0.06,
            expected: 0.05,
            tol: 0.005,
        }]
    );
}

#[test]
fn values_on_the_tolerance_boundary_pass() {
    let mut c = collected_ok();
    c.mask_comparison = out("r1", vec![mask(13.0, 330)]);
    assert_eq!(check_requested(&c, &expected(), FOUR_LINE_OUTPUTS), vec![]);
}

#[test]
fn every_element_of_the_array_is_checked() {
    let mut c = collected_ok();
    c.mask_comparison = out("r1", vec![mask(12.0, 340), mask(12.5, 900)]);
    assert_eq!(
        check_requested(&c, &expected(), FOUR_LINE_OUTPUTS),
        vec![Violation::OutOfTolerance {
            output: OutputKind::MaskComparison,
            index: 1,
            field: "non_overlap_pixels".into(),
            actual: 900.0,
            expected: 340.0,
            tol: 10.0,
        }]
    );
}

#[test]
fn nan_is_a_violation() {
    let mut c = collected_ok();
    c.mask_comparison = out("r1", vec![mask(f64::NAN, 340)]);
    assert_eq!(
        check_requested(&c, &expected(), FOUR_LINE_OUTPUTS),
        vec![Violation::NotANumber {
            output: OutputKind::MaskComparison,
            index: 0,
            field: "centroid_distance".into(),
        }]
    );
}

#[test]
fn minus_one_pixel_counts_are_uncomputed_even_with_large_tolerance() {
    let mut c = collected_ok();
    let mut item = mask(12.0, -1);
    item.overlap_pixels = -1;
    c.mask_comparison = out("r1", vec![item]);
    let output = OutputKind::MaskComparison;
    let e = Expected {
        checks: vec![
            fc(output, "overlap_pixels", 1000.0, 10000.0),
            fc(output, "non_overlap_pixels", 340.0, 10000.0),
        ],
        ..Expected::default()
    };
    assert_eq!(
        check_requested(&c, &e, FOUR_LINE_OUTPUTS),
        vec![
            Violation::NotANumber {
                output,
                index: 0,
                field: "overlap_pixels".into(),
            },
            Violation::NotANumber {
                output,
                index: 0,
                field: "non_overlap_pixels".into(),
            },
        ]
    );
}

#[test]
fn an_empty_array_with_checks_is_a_violation() {
    let mut c = collected_ok();
    c.pose_comparison = out("r1", vec![]);
    assert_eq!(
        check_requested(&c, &expected(), FOUR_LINE_OUTPUTS),
        vec![Violation::Empty {
            output: OutputKind::PoseComparison
        }]
    );
}

#[test]
fn out_of_tolerance_message_names_output_field_and_numbers() {
    let v = Violation::OutOfTolerance {
        output: OutputKind::MaskComparison,
        index: 0,
        field: "centroid_distance".into(),
        actual: 14.5,
        expected: 12.25,
        tol: 1.5,
    };
    let msg = v.to_string();
    for part in [
        "mask_comparison",
        "centroid_distance",
        "14.5",
        "12.25",
        "1.5",
    ] {
        assert!(msg.contains(part), "{part:?} not in {msg:?}");
    }
}

#[test]
fn an_empty_request_id_is_a_violation() {
    let c = Collected {
        request_id: String::new(),
        mask_comparison: out("", vec![mask(12.0, 340)]),
        object_geometry: out("", vec![geometry()]),
        object_pose: out("", vec![pose()]),
        pose_comparison: out("", vec![pose_cmp(0.05)]),
        mark_offset: None,
    };
    assert_eq!(
        check_requested(&c, &expected(), FOUR_LINE_OUTPUTS),
        vec![Violation::EmptyRequestId]
    );
}

#[test]
fn empty_request_id_message_names_request_id() {
    let msg = Violation::EmptyRequestId.to_string();
    assert!(msg.contains("request_id"), "{msg}");
}
