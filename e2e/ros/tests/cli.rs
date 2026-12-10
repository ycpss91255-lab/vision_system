use std::path::PathBuf;
use std::time::Duration;

use e2e_check::cli;
use e2e_check::e2e_core::OutputKind;
use e2e_check::{RunTarget, Topics};

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

const FULL: &[&str] = &[
    "--expected",
    "/data/expected.toml",
    "--timeout-secs",
    "30",
    "--mask-comparison-topic",
    "/vision/mask_compare/output/comparisons",
    "--object-geometry-topic",
    "/vision/vision_depth/output/geometries",
    "--object-pose-topic",
    "/vision/object_pose/output/poses",
    "--pose-comparison-topic",
    "/vision/pose_compare/output/comparisons",
    "--pipeline",
    "vision_v1",
    "--run-service",
    "/pipeline_scheduler/run",
];

#[test]
fn parses_expected_timeout_the_four_topics_and_the_run_target() {
    let got = cli::parse(args(FULL)).expect("valid arguments");
    assert_eq!(
        got,
        cli::Args {
            expected: PathBuf::from("/data/expected.toml"),
            timeout: Duration::from_secs(30),
            topics: Topics {
                mask_comparison: "/vision/mask_compare/output/comparisons".into(),
                object_geometry: "/vision/vision_depth/output/geometries".into(),
                object_pose: "/vision/object_pose/output/poses".into(),
                pose_comparison: "/vision/pose_compare/output/comparisons".into(),
            },
            run: RunTarget {
                service: "/pipeline_scheduler/run".into(),
                pipeline: "vision_v1".into(),
            },
        }
    );
    assert_eq!(
        got.topics.get(OutputKind::ObjectPose),
        "/vision/object_pose/output/poses"
    );
}

#[test]
fn ros_args_are_left_to_ros() {
    let mut list = args(FULL);
    list.extend(args(&["--ros-args", "-r", "__node:=checker"]));
    assert!(cli::parse(list).is_ok());
}

#[test]
fn a_missing_topic_option_is_an_error_naming_it() {
    let list: Vec<String> = args(FULL)
        .chunks(2)
        .filter(|kv| kv[0] != "--object-pose-topic")
        .flatten()
        .cloned()
        .collect();
    let err = cli::parse(list).expect_err("topic is required");
    assert!(err.contains("--object-pose-topic"), "{err}");
}

#[test]
fn a_non_numeric_timeout_is_an_error() {
    let mut list = args(FULL);
    list[3] = "soon".into();
    let err = cli::parse(list).expect_err("timeout must be a number");
    assert!(err.contains("--timeout-secs"), "{err}");
}

fn without(option: &str) -> Vec<String> {
    args(FULL)
        .chunks(2)
        .filter(|kv| kv[0] != option)
        .flatten()
        .cloned()
        .collect()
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
