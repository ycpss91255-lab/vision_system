mod common;

use common::{mark_expected, mc};
use e2e_core::*;

fn parse_err(text: &str) -> String {
    match Expected::parse(text) {
        Ok(e) => panic!("expected a parse error, got {e:?}"),
        Err(e) => e.to_string(),
    }
}

fn sorted_marks(mut e: Expected) -> Expected {
    e.mark_offset
        .marks
        .sort_by(|a, b| (&a.prompt_name, &a.field).cmp(&(&b.prompt_name, &b.field)));
    e
}

#[test]
fn mark_offset_name_is_its_expected_toml_section() {
    assert_eq!(OutputKind::MarkOffset.name(), "mark_offset");
}

#[test]
fn parses_status_and_mark_checks() {
    let text = r#"
[mark_offset]
status = 0

[mark_offset.marks.mark_a]
dx = { value = 0.01, tol = 0.002 }
dy = { value = -0.02, tol = 0.002 }

[mark_offset.marks.mark_b]
feature_col_px = { value = 320, tol = 4 }
"#;
    let got = Expected::parse(text).expect("valid expected.toml");
    assert_eq!(
        sorted_marks(got),
        mark_expected(
            Some(0),
            vec![
                mc("mark_a", "dx", 0.01, 0.002),
                mc("mark_a", "dy", -0.02, 0.002),
                mc("mark_b", "feature_col_px", 320.0, 4.0),
            ]
        )
    );
}

#[test]
fn every_mark_field_is_accepted() {
    let text = r#"
[mark_offset]
status = 0

[mark_offset.marks.mark_a]
dx = { value = 0.01, tol = 0.001 }
dy = { value = 0.02, tol = 0.001 }
dz = { value = 0.03, tol = 0.001 }
scale_m_per_px = { value = 0.0005, tol = 0.0001 }
feature_row_px = { value = 240, tol = 2 }
feature_col_px = { value = 320, tol = 2 }
"#;
    let got = Expected::parse(text).expect("valid expected.toml");
    assert_eq!(got.mark_offset.status, Some(0));
    assert_eq!(got.mark_offset.marks.len(), 6);
    assert!(got.checks.is_empty());
}

#[test]
fn status_alone_is_valid() {
    let got = Expected::parse("[mark_offset]\nstatus = 3\n").expect("valid expected.toml");
    assert_eq!(got, mark_expected(Some(3), vec![]));
}

#[test]
fn mark_offset_and_line_sections_can_coexist() {
    let text = r#"
[pose_comparison]
distance = { value = 0.05, tol = 0.005 }

[mark_offset]
status = 0
"#;
    let got = Expected::parse(text).expect("valid expected.toml");
    assert_eq!(
        got.checks,
        vec![common::fc(
            OutputKind::PoseComparison,
            "distance",
            0.05,
            0.005
        )]
    );
    assert_eq!(got.mark_offset.status, Some(0));
}

#[test]
fn a_float_status_is_an_error() {
    let msg = parse_err("[mark_offset]\nstatus = 0.0\n");
    assert!(msg.contains("status"), "{msg}");
}

#[test]
fn a_string_status_is_an_error() {
    let msg = parse_err("[mark_offset]\nstatus = \"ok\"\n");
    assert!(msg.contains("status"), "{msg}");
}

#[test]
fn an_unknown_key_in_mark_offset_is_an_error() {
    let msg = parse_err("[mark_offset]\nreason = \"x\"\n");
    assert!(msg.contains("reason"), "{msg}");
}

#[test]
fn marks_must_be_a_table_of_tables() {
    let msg = parse_err("[mark_offset]\nmarks = 1\n");
    assert!(msg.contains("marks"), "{msg}");
}

#[test]
fn an_unknown_mark_field_is_an_error_naming_prompt_and_field() {
    let msg = parse_err("[mark_offset.marks.mark_a]\ndistance = { value = 0.01, tol = 0.001 }\n");
    assert!(msg.contains("mark_a"), "{msg}");
    assert!(msg.contains("distance"), "{msg}");
}

#[test]
fn an_unknown_key_in_a_mark_check_is_an_error() {
    let msg = parse_err("[mark_offset.marks.mark_a]\ndx = { value = 0.01, tolerance = 0.001 }\n");
    assert!(msg.contains("tolerance"), "{msg}");
}

#[test]
fn a_missing_tol_in_a_mark_check_is_an_error() {
    let msg = parse_err("[mark_offset.marks.mark_a]\ndx = { value = 0.01 }\n");
    assert!(msg.contains("tol"), "{msg}");
}

#[test]
fn a_bare_number_mark_check_is_an_error() {
    let msg = parse_err("[mark_offset.marks.mark_a]\ndx = 0.01\n");
    assert!(msg.contains("dx"), "{msg}");
}

#[test]
fn a_negative_tol_in_a_mark_check_is_an_error() {
    let msg = parse_err("[mark_offset.marks.mark_a]\ndx = { value = 0.01, tol = -0.001 }\n");
    assert!(msg.contains("mark_a"), "{msg}");
    assert!(msg.contains("tol"), "{msg}");
}

fn assert_mark_non_finite_rejected(spec: &str) {
    let msg = parse_err(&format!("[mark_offset.marks.mark_b]\ndy = {spec}\n"));
    assert!(msg.contains("mark_b"), "{spec}: {msg}");
    assert!(msg.contains("dy"), "{spec}: {msg}");
}

#[test]
fn a_non_finite_mark_value_is_an_error() {
    assert_mark_non_finite_rejected("{ value = inf, tol = 0.01 }");
    assert_mark_non_finite_rejected("{ value = -inf, tol = 0.01 }");
    assert_mark_non_finite_rejected("{ value = nan, tol = 0.01 }");
}

#[test]
fn a_non_finite_mark_tol_is_an_error() {
    assert_mark_non_finite_rejected("{ value = 0.01, tol = inf }");
    assert_mark_non_finite_rejected("{ value = 0.01, tol = nan }");
}

#[test]
fn a_non_numeric_mark_value_is_an_error() {
    let msg = parse_err("[mark_offset.marks.mark_a]\ndx = { value = \"near\", tol = 0.01 }\n");
    assert!(msg.contains("dx"), "{msg}");
}

#[test]
fn status_255_is_the_largest_valid_status() {
    let got = Expected::parse("[mark_offset]\nstatus = 255\n").expect("valid expected.toml");
    assert_eq!(got.mark_offset.status, Some(255));
}

#[test]
fn a_status_above_255_is_an_error() {
    let msg = parse_err("[mark_offset]\nstatus = 256\n");
    assert!(msg.contains("status"), "{msg}");
}

#[test]
fn a_negative_status_is_an_error() {
    let msg = parse_err("[mark_offset]\nstatus = -1\n");
    assert!(msg.contains("status"), "{msg}");
}

#[test]
fn minus_one_as_expected_mark_value_is_an_error_naming_the_field() {
    for literal in ["-1", "-1.0"] {
        let text = format!(
            "[mark_offset]\nstatus = 0\n[mark_offset.marks.mark_a]\ndx = {{ value = {literal}, tol = 1 }}\n"
        );
        let msg = parse_err(&text);
        assert!(msg.contains("mark_offset.marks.mark_a.dx"), "{msg}");
    }
}

#[test]
fn an_empty_mark_offset_is_an_error_naming_status() {
    let msg = parse_err("[mark_offset]\n");
    assert!(msg.contains("mark_offset.status"), "{msg}");
}

#[test]
fn marks_without_status_are_an_error_naming_status() {
    let msg = parse_err("[mark_offset.marks.mark_a]\ndx = { value = 0.01, tol = 0.002 }\n");
    assert!(msg.contains("mark_offset.status"), "{msg}");
}

#[test]
fn a_mark_offset_that_is_not_a_table_is_an_error() {
    let msg = parse_err("mark_offset = 1\n");
    assert!(msg.contains("mark_offset"), "{msg}");
}

#[test]
fn a_mark_that_is_not_a_table_is_an_error_naming_prompt() {
    let msg = parse_err("[mark_offset.marks]\nmark_a = 1\n");
    assert!(msg.contains("mark_a"), "{msg}");
}
