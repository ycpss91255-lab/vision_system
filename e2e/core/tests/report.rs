use e2e_core::{check_with_report, Collected, Expected, MarkOffsetSummary, Output, OutputKind};

fn rows(collected: &Collected, expected: &str, output: OutputKind) -> Vec<String> {
    let mut rows = Vec::new();
    let expected = Expected::parse(expected).unwrap();
    let violations = check_with_report(collected, &expected, &[output], |row| rows.push(row));
    assert!(!violations.is_empty());
    rows
}

fn nothing() -> Collected {
    Collected {
        request_id: "req".into(),
        mask_comparison: None,
        object_geometry: None,
        object_pose: None,
        pose_comparison: None,
        mark_offset: None,
    }
}

const MARK: &str = r#"
[mark_offset]
status = 0

[mark_offset.marks.a]
dx = { value = 1.5, tol = 0.5 }

[mark_offset.marks.b]
"#;

const MARK_ROWS: [&str; 3] = [
    "mark_offset.status：未收到／0／0",
    "mark_offset.marks.a.dx：未收到／1.5／0.5",
    "mark_offset.marks.b：未收到／1／0",
];

const POSE: &str = "[pose_comparison]\ndistance = { value = 2.5, tol = 0.5 }\n";

const POSE_ROWS: [&str; 1] = ["pose_comparison.distance：未收到／2.5／0.5"];

#[test]
fn a_missing_mark_offset_still_lists_every_expected_item() {
    assert_eq!(rows(&nothing(), MARK, OutputKind::MarkOffset), MARK_ROWS);
}

#[test]
fn a_missing_mark_still_lists_its_expected_fields() {
    let mut collected = nothing();
    collected.mark_offset = Some(MarkOffsetSummary {
        request_id: "req".into(),
        status: 0,
        reason: String::new(),
        marks: Vec::new(),
    });
    assert_eq!(
        rows(&collected, MARK, OutputKind::MarkOffset),
        [
            "mark_offset.status：0／0／0",
            "mark_offset.marks.a.dx：未收到／1.5／0.5",
            "mark_offset.marks.b：0／1／0",
        ]
    );
}

#[test]
fn a_missing_output_still_lists_every_expected_field() {
    assert_eq!(
        rows(&nothing(), POSE, OutputKind::PoseComparison),
        POSE_ROWS
    );
}

#[test]
fn an_empty_output_still_lists_every_expected_field() {
    let mut collected = nothing();
    collected.pose_comparison = Some(Output {
        request_id: "req".into(),
        items: Vec::new(),
    });
    assert_eq!(
        rows(&collected, POSE, OutputKind::PoseComparison),
        POSE_ROWS
    );
}
