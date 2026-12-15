mod common;

use common::*;
use e2e_core::*;

const ONLY_MARK: &[OutputKind] = &[OutputKind::MarkOffset];

fn two_marks() -> Option<MarkOffsetSummary> {
    mark_offset("r1", 0, vec![mark("mark_a", 0.01), mark("mark_b", 0.03)])
}

#[test]
fn a_matching_mark_offset_passes() {
    let e = mark_expected(
        Some(0),
        vec![
            mc("mark_a", "dx", 0.01, 0.002),
            mc("mark_b", "dx", 0.03, 0.002),
            mc("mark_b", "feature_row_px", 240.0, 0.0),
        ],
    );
    assert_eq!(
        check_requested(&mark_only(two_marks()), &e, ONLY_MARK),
        vec![]
    );
}

#[test]
fn unrequested_line_outputs_missing_is_not_a_violation() {
    assert_eq!(
        check_requested(&mark_only(two_marks()), &Expected::default(), ONLY_MARK),
        vec![]
    );
}

#[test]
fn a_status_mismatch_is_a_violation() {
    let c = mark_only(mark_offset("r1", 2, vec![mark("mark_a", 0.01)]));
    assert_eq!(
        check_requested(&c, &mark_expected(Some(0), vec![]), ONLY_MARK),
        vec![Violation::StatusMismatch {
            expected: 0,
            actual: 2,
            reason: "synthetic reason".into(),
        }]
    );
}

#[test]
fn status_is_not_checked_when_not_expected() {
    let c = mark_only(mark_offset("r1", 5, vec![mark("mark_a", 0.01)]));
    assert_eq!(
        check_requested(&c, &mark_expected(None, vec![]), ONLY_MARK),
        vec![]
    );
}

#[test]
fn an_expected_prompt_name_absent_from_marks_is_a_violation() {
    let e = mark_expected(None, vec![mc("mark_c", "dx", 0.0, 0.1)]);
    assert_eq!(
        check_requested(&mark_only(two_marks()), &e, ONLY_MARK),
        vec![Violation::MarkMissing {
            prompt_name: "mark_c".into()
        }]
    );
}

#[test]
fn an_absent_prompt_name_is_reported_once_for_several_fields() {
    let e = mark_expected(
        None,
        vec![mc("mark_c", "dx", 0.0, 0.1), mc("mark_c", "dy", 0.0, 0.1)],
    );
    assert_eq!(
        check_requested(&mark_only(two_marks()), &e, ONLY_MARK),
        vec![Violation::MarkMissing {
            prompt_name: "mark_c".into()
        }]
    );
}

#[test]
fn a_mark_field_outside_tolerance_names_prompt_and_field() {
    let e = mark_expected(None, vec![mc("mark_b", "dx", 0.01, 0.002)]);
    assert_eq!(
        check_requested(&mark_only(two_marks()), &e, ONLY_MARK),
        vec![Violation::MarkOutOfTolerance {
            prompt_name: "mark_b".into(),
            field: "dx".into(),
            actual: 0.03,
            expected: 0.01,
            tol: 0.002,
        }]
    );
}

#[test]
fn a_mark_value_on_the_tolerance_boundary_passes() {
    let e = mark_expected(None, vec![mc("mark_a", "feature_col_px", 316.0, 4.0)]);
    assert_eq!(
        check_requested(&mark_only(two_marks()), &e, ONLY_MARK),
        vec![]
    );
}

#[test]
fn each_mark_field_is_compared() {
    let a = mark("mark_a", 0.01);
    for (field, actual) in [
        ("dx", a.dx),
        ("dy", a.dy),
        ("dz", a.dz),
        ("scale_m_per_px", a.scale_m_per_px),
        ("feature_row_px", a.feature_row_px),
        ("feature_col_px", a.feature_col_px),
    ] {
        let e = mark_expected(None, vec![mc("mark_a", field, actual + 10.0, 1.0)]);
        assert_eq!(
            check_requested(&mark_only(two_marks()), &e, ONLY_MARK),
            vec![Violation::MarkOutOfTolerance {
                prompt_name: "mark_a".into(),
                field: field.into(),
                actual,
                expected: actual + 10.0,
                tol: 1.0,
            }],
            "{field}"
        );
    }
}

#[test]
fn a_nan_mark_field_is_a_violation() {
    let c = mark_only(mark_offset("r1", 0, vec![mark("mark_a", f64::NAN)]));
    let e = mark_expected(None, vec![mc("mark_a", "dx", 0.01, 0.002)]);
    assert_eq!(
        check_requested(&c, &e, ONLY_MARK),
        vec![Violation::MarkNotANumber {
            prompt_name: "mark_a".into(),
            field: "dx".into(),
        }]
    );
}

#[test]
fn a_minus_one_mark_field_is_a_violation_even_with_large_tolerance() {
    let c = mark_only(mark_offset("r1", 0, vec![mark("mark_a", -1.0)]));
    let e = mark_expected(None, vec![mc("mark_a", "dx", 0.0, 100.0)]);
    assert_eq!(
        check_requested(&c, &e, ONLY_MARK),
        vec![Violation::MarkNotANumber {
            prompt_name: "mark_a".into(),
            field: "dx".into(),
        }]
    );
}

#[test]
fn a_requested_mark_offset_not_received_is_missing() {
    assert_eq!(
        check_requested(&mark_only(None), &mark_expected(Some(0), vec![]), ONLY_MARK),
        vec![Violation::Missing {
            output: OutputKind::MarkOffset
        }]
    );
}

#[test]
fn a_mark_offset_with_another_request_id_is_a_violation() {
    let c = mark_only(mark_offset("r0", 0, vec![mark("mark_a", 0.01)]));
    assert_eq!(
        check_requested(&c, &mark_expected(Some(0), vec![]), ONLY_MARK),
        vec![Violation::RequestIdMismatch {
            output: OutputKind::MarkOffset,
            expected: "r1".into(),
            actual: "r0".into(),
        }]
    );
}

#[test]
fn an_empty_request_id_is_a_violation_for_mark_offset_too() {
    let mut c = mark_only(mark_offset("", 0, vec![mark("mark_a", 0.01)]));
    c.request_id = String::new();
    assert_eq!(
        check_requested(&c, &Expected::default(), ONLY_MARK),
        vec![Violation::EmptyRequestId]
    );
}

#[test]
fn line_outputs_requested_alone_ignore_a_missing_mark_offset() {
    assert_eq!(
        check_requested(&collected_ok(), &expected(), FOUR_LINE_OUTPUTS),
        vec![]
    );
}

#[test]
fn a_requested_line_output_missing_is_still_reported() {
    let mut c = mark_only(two_marks());
    c.pose_comparison = None;
    assert_eq!(
        check_requested(
            &c,
            &Expected::default(),
            &[OutputKind::MarkOffset, OutputKind::PoseComparison]
        ),
        vec![Violation::Missing {
            output: OutputKind::PoseComparison
        }]
    );
}

#[test]
fn requesting_the_four_line_outputs_reports_a_missing_one() {
    let mut c = collected_ok();
    c.object_pose = None;
    assert_eq!(
        check_requested(&c, &Expected::default(), FOUR_LINE_OUTPUTS),
        vec![Violation::Missing {
            output: OutputKind::ObjectPose
        }]
    );
}

fn assert_message_contains(v: Violation, parts: &[&str]) {
    let msg = v.to_string();
    for part in parts {
        assert!(msg.contains(part), "{part:?} not in {msg:?}");
    }
}

#[test]
fn status_mismatch_message_names_status_values_and_reason() {
    assert_message_contains(
        Violation::StatusMismatch {
            expected: 0,
            actual: 7,
            reason: "synthetic reason".into(),
        },
        &["mark_offset", "status", "0", "7", "synthetic reason"],
    );
}

#[test]
fn mark_missing_message_names_prompt_name() {
    assert_message_contains(
        Violation::MarkMissing {
            prompt_name: "mark_c".into(),
        },
        &["mark_offset", "mark_c"],
    );
}

#[test]
fn mark_out_of_tolerance_message_names_prompt_field_and_numbers() {
    assert_message_contains(
        Violation::MarkOutOfTolerance {
            prompt_name: "mark_b".into(),
            field: "scale_m_per_px".into(),
            actual: 0.75,
            expected: 0.5,
            tol: 0.125,
        },
        &[
            "mark_offset",
            "mark_b",
            "scale_m_per_px",
            "0.75",
            "0.5",
            "0.125",
        ],
    );
}

#[test]
fn mark_nan_message_names_prompt_and_field() {
    assert_message_contains(
        Violation::MarkNotANumber {
            prompt_name: "mark_a".into(),
            field: "feature_row_px".into(),
        },
        &["mark_offset", "mark_a", "feature_row_px", "NaN"],
    );
}

#[test]
fn missing_mark_offset_message_names_it() {
    assert_message_contains(
        Violation::Missing {
            output: OutputKind::MarkOffset,
        },
        &["mark_offset"],
    );
}

#[test]
fn a_line_output_checked_but_not_requested_is_a_violation() {
    let mut e = mark_expected(Some(0), vec![]);
    e.checks = vec![fc(OutputKind::PoseComparison, "distance", 0.05, 0.005)];
    assert_eq!(
        check_requested(&mark_only(two_marks()), &e, ONLY_MARK),
        vec![Violation::UnrequestedCheck {
            output: OutputKind::PoseComparison
        }]
    );
}

#[test]
fn an_unrequested_check_is_reported_once_per_output() {
    let e = Expected {
        checks: vec![
            fc(OutputKind::MaskComparison, "centroid_distance", 12.0, 1.0),
            fc(
                OutputKind::MaskComparison,
                "non_overlap_pixels",
                340.0,
                10.0,
            ),
        ],
        ..Expected::default()
    };
    assert_eq!(
        check_requested(&mark_only(two_marks()), &e, ONLY_MARK),
        vec![Violation::UnrequestedCheck {
            output: OutputKind::MaskComparison
        }]
    );
}

#[test]
fn a_mark_offset_status_checked_but_not_requested_is_a_violation() {
    let mut e = expected();
    e.mark_offset.status = Some(0);
    assert_eq!(
        check_requested(&collected_ok(), &e, FOUR_LINE_OUTPUTS),
        vec![Violation::UnrequestedCheck {
            output: OutputKind::MarkOffset
        }]
    );
}

#[test]
fn a_mark_checked_but_mark_offset_not_requested_is_a_violation() {
    let mut e = expected();
    e.mark_offset.marks = vec![mc("mark_a", "dx", 0.01, 0.002)];
    assert_eq!(
        check_requested(&collected_ok(), &e, FOUR_LINE_OUTPUTS),
        vec![Violation::UnrequestedCheck {
            output: OutputKind::MarkOffset
        }]
    );
}

#[test]
fn unrequested_check_message_names_the_output() {
    assert_message_contains(
        Violation::UnrequestedCheck {
            output: OutputKind::PoseComparison,
        },
        &["pose_comparison", "not requested"],
    );
}

#[test]
fn a_duplicated_checked_prompt_name_is_a_violation() {
    let c = mark_only(mark_offset(
        "r1",
        0,
        vec![
            mark("mark_a", 0.01),
            mark("mark_a", 0.01),
            mark("mark_b", 0.03),
        ],
    ));
    let e = mark_expected(
        None,
        vec![
            mc("mark_a", "dx", 0.01, 0.002),
            mc("mark_a", "dy", -0.02, 0.002),
        ],
    );
    assert_eq!(
        check_requested(&c, &e, ONLY_MARK),
        vec![Violation::DuplicateMark {
            prompt_name: "mark_a".into()
        }]
    );
}

#[test]
fn a_duplicated_prompt_name_that_is_not_checked_passes() {
    let c = mark_only(mark_offset(
        "r1",
        0,
        vec![
            mark("mark_a", 0.01),
            mark("mark_a", 0.5),
            mark("mark_b", 0.03),
        ],
    ));
    let e = mark_expected(Some(0), vec![mc("mark_b", "dx", 0.03, 0.002)]);
    assert_eq!(check_requested(&c, &e, ONLY_MARK), vec![]);
}

#[test]
fn duplicate_mark_message_names_prompt_name() {
    assert_message_contains(
        Violation::DuplicateMark {
            prompt_name: "mark_a".into(),
        },
        &["mark_offset", "mark_a"],
    );
}

#[test]
fn an_unrequested_line_output_with_another_request_id_is_ignored() {
    let mut c = mark_only(two_marks());
    c.pose_comparison = out("r0", vec![pose_cmp(0.05)]);
    assert_eq!(
        check_requested(&c, &mark_expected(Some(0), vec![]), ONLY_MARK),
        vec![]
    );
}

#[test]
fn an_unrequested_mark_offset_with_another_request_id_is_ignored() {
    let mut c = collected_ok();
    c.mark_offset = mark_offset("r0", 9, vec![mark("mark_a", 0.01)]);
    assert_eq!(check_requested(&c, &expected(), FOUR_LINE_OUTPUTS), vec![]);
}

fn parsed(text: &str) -> Expected {
    Expected::parse(&format!("[mark_offset]\nstatus = 0\n{text}")).expect("valid expected.toml")
}

#[test]
fn a_mark_without_fields_that_is_absent_is_missing() {
    let e = parsed("[mark_offset.marks.mark_c]\n");
    assert_eq!(
        check_requested(&mark_only(two_marks()), &e, ONLY_MARK),
        vec![Violation::MarkMissing {
            prompt_name: "mark_c".into()
        }]
    );
}

#[test]
fn a_mark_without_fields_that_is_duplicated_is_a_violation() {
    let c = mark_only(mark_offset(
        "r1",
        0,
        vec![mark("mark_a", 0.01), mark("mark_a", 0.5)],
    ));
    assert_eq!(
        check_requested(&c, &parsed("[mark_offset.marks.mark_a]\n"), ONLY_MARK),
        vec![Violation::DuplicateMark {
            prompt_name: "mark_a".into()
        }]
    );
}

#[test]
fn a_mark_without_fields_that_is_present_once_passes() {
    assert_eq!(
        check_requested(
            &mark_only(two_marks()),
            &parsed("[mark_offset.marks.mark_a]\n"),
            ONLY_MARK
        ),
        vec![]
    );
}

#[test]
fn a_mark_without_fields_next_to_checked_marks_is_still_checked() {
    let e = parsed(
        "[mark_offset.marks.mark_a]\ndx = { value = 0.01, tol = 0.002 }\n\n[mark_offset.marks.mark_c]\n",
    );
    assert_eq!(
        check_requested(&mark_only(two_marks()), &e, ONLY_MARK),
        vec![Violation::MarkMissing {
            prompt_name: "mark_c".into()
        }]
    );
}

#[test]
fn a_mark_without_fields_but_mark_offset_not_requested_is_a_violation() {
    assert_eq!(
        check_requested(
            &collected_ok(),
            &parsed("[mark_offset.marks.mark_a]\n"),
            FOUR_LINE_OUTPUTS
        ),
        vec![Violation::UnrequestedCheck {
            output: OutputKind::MarkOffset
        }]
    );
}

#[test]
fn a_request_id_mismatch_hides_a_status_mismatch() {
    let c = mark_only(mark_offset("r0", 2, vec![mark("mark_a", 0.01)]));
    assert_eq!(
        check_requested(&c, &mark_expected(Some(0), vec![]), ONLY_MARK),
        vec![Violation::RequestIdMismatch {
            output: OutputKind::MarkOffset,
            expected: "r1".into(),
            actual: "r0".into(),
        }]
    );
}

#[test]
fn an_empty_request_list_reports_nothing_missing() {
    assert_eq!(
        check_requested(&mark_only(None), &Expected::default(), &[]),
        vec![]
    );
}
