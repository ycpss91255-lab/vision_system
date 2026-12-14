use std::path::PathBuf;
use std::time::Duration;

use e2e_check::cli;
use e2e_check::e2e_core::OutputKind;
use e2e_check::{RunTarget, Topics};

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

const BASE: &[&str] = &[
    "--expected",
    "/data/expected.toml",
    "--timeout-secs",
    "30",
    "--pipeline",
    "pipeline_a",
    "--run-service",
    "/scheduler/run",
];

fn with_outputs(outputs: &[&str]) -> Vec<String> {
    let mut list = args(BASE);
    for output in outputs {
        list.push("--output".into());
        list.push(output.to_string());
    }
    list
}

fn full() -> Vec<String> {
    with_outputs(&[
        "mark_offset=/node_b/mark_offset",
        "object_pose=/node_a/poses",
    ])
}

#[test]
fn parses_expected_timeout_the_outputs_in_order_and_the_run_target() {
    let got = cli::parse(full()).expect("valid arguments");
    assert_eq!(
        got,
        cli::Args {
            expected: PathBuf::from("/data/expected.toml"),
            timeout: Duration::from_secs(30),
            topics: Topics(vec![
                (OutputKind::MarkOffset, "/node_b/mark_offset".into()),
                (OutputKind::ObjectPose, "/node_a/poses".into()),
            ]),
            run: RunTarget {
                service: "/scheduler/run".into(),
                pipeline: "pipeline_a".into(),
            },
        }
    );
}

#[test]
fn topics_give_the_topic_of_a_specified_output_and_nothing_for_others() {
    let got = cli::parse(full()).expect("valid arguments");
    assert_eq!(
        got.topics.get(OutputKind::MarkOffset),
        Some("/node_b/mark_offset")
    );
    assert_eq!(
        got.topics.get(OutputKind::ObjectPose),
        Some("/node_a/poses")
    );
    assert_eq!(got.topics.get(OutputKind::MaskComparison), None);
    assert_eq!(got.topics.get(OutputKind::PoseComparison), None);
}

#[test]
fn topics_list_their_kinds_in_command_line_order() {
    let got = cli::parse(full()).expect("valid arguments");
    assert_eq!(
        got.topics.kinds(),
        vec![OutputKind::MarkOffset, OutputKind::ObjectPose]
    );
}

#[test]
fn all_five_output_names_are_accepted() {
    let got = cli::parse(with_outputs(&[
        "pose_comparison=/t/e",
        "mask_comparison=/t/a",
        "object_geometry=/t/b",
        "object_pose=/t/c",
        "mark_offset=/t/d",
    ]))
    .expect("every output name is known");
    assert_eq!(
        got.topics,
        Topics(vec![
            (OutputKind::PoseComparison, "/t/e".into()),
            (OutputKind::MaskComparison, "/t/a".into()),
            (OutputKind::ObjectGeometry, "/t/b".into()),
            (OutputKind::ObjectPose, "/t/c".into()),
            (OutputKind::MarkOffset, "/t/d".into()),
        ])
    );
}

#[test]
fn a_single_output_is_enough() {
    let got = cli::parse(with_outputs(&["mark_offset=/t/d"])).expect("one output");
    assert_eq!(
        got.topics,
        Topics(vec![(OutputKind::MarkOffset, "/t/d".into())])
    );
}

#[test]
fn no_output_is_an_error_naming_the_option() {
    let err = cli::parse(with_outputs(&[])).expect_err("at least one output");
    assert!(err.contains("--output"), "{err}");
}

#[test]
fn a_repeated_output_name_is_an_error_naming_it() {
    let err = cli::parse(with_outputs(&[
        "mark_offset=/t/d",
        "object_pose=/t/c",
        "mark_offset=/t/other",
    ]))
    .expect_err("names must be unique");
    assert!(err.contains("mark_offset"), "{err}");
}

#[test]
fn an_unknown_output_name_is_an_error_naming_it() {
    let err = cli::parse(with_outputs(&["mark_offset=/t/d", "unknown_kind=/t/x"]))
        .expect_err("name must be known");
    assert!(err.contains("unknown_kind"), "{err}");
}

#[test]
fn an_output_without_a_topic_is_an_error_naming_the_option() {
    let err = cli::parse(with_outputs(&["mark_offset"])).expect_err("needs name=topic");
    assert!(err.contains("--output"), "{err}");
}

#[test]
fn the_old_topic_options_are_gone() {
    for option in [
        "--mask-comparison-topic",
        "--object-geometry-topic",
        "--object-pose-topic",
        "--pose-comparison-topic",
    ] {
        let mut list = full();
        list.push(option.into());
        list.push("/t/x".into());
        let err = cli::parse(list).expect_err("old option is unknown");
        assert!(err.contains(option), "{err}");
    }
}

#[test]
fn ros_args_are_left_to_ros() {
    let mut list = full();
    list.extend(args(&["--ros-args", "-r", "__node:=checker"]));
    assert!(cli::parse(list).is_ok());
}

#[test]
fn a_non_numeric_timeout_is_an_error() {
    let mut list = full();
    list[3] = "soon".into();
    let err = cli::parse(list).expect_err("timeout must be a number");
    assert!(err.contains("--timeout-secs"), "{err}");
}

fn without(option: &str) -> Vec<String> {
    full()
        .chunks(2)
        .filter(|kv| kv[0] != option)
        .flatten()
        .cloned()
        .collect()
}

#[test]
fn a_missing_expected_is_an_error_naming_it() {
    let err = cli::parse(without("--expected")).expect_err("expected is required");
    assert!(err.contains("--expected"), "{err}");
}

#[test]
fn a_missing_pipeline_is_an_error_naming_it() {
    let err = cli::parse(without("--pipeline")).expect_err("pipeline is required");
    assert!(err.contains("--pipeline"), "{err}");
}

#[test]
fn a_missing_run_service_is_an_error_naming_it() {
    let err = cli::parse(without("--run-service")).expect_err("run service is required");
    assert!(err.contains("--run-service"), "{err}");
}

#[test]
fn an_output_with_an_empty_topic_is_an_error_naming_the_option() {
    let err = cli::parse(with_outputs(&["object_pose=/t/c", "mark_offset="]))
        .expect_err("topic must not be empty");
    assert!(err.contains("--output"), "{err}");
}

#[test]
fn an_output_with_an_empty_name_is_an_error_naming_the_option() {
    let err =
        cli::parse(with_outputs(&["mark_offset=/t/d", "=/t"])).expect_err("name must not be empty");
    assert!(err.contains("--output"), "{err}");
}
