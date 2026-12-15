mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use common::*;
use e2e_check::e2e_core::OutputKind;
use e2e_check::rclrs::*;
use ros_env::pipeline_scheduler_msgs::srv::{Run, Run_Request, Run_Response};

fn fake_system(prefix: &str, request_id: &'static str) -> Background {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let prefix = prefix.to_string();
    let handle = thread::spawn(move || {
        let context = Context::default_from_env().expect("fake system context");
        let mut executor = context.create_basic_executor();
        let node = executor
            .create_node(format!("{prefix}_fake_system").as_str())
            .expect("fake system node");
        let publishers = Publishers::new(&node, &prefix, &[OutputKind::MarkOffset]);
        let _service = node
            .create_service::<Run, _>(
                format!("/{prefix}/run").as_str(),
                move |_request: Run_Request| Run_Response {
                    request_id: request_id.into(),
                    accepted: true,
                    reason: String::new(),
                },
            )
            .unwrap();
        while !flag.load(Ordering::SeqCst) {
            publishers.publish(OutputKind::MarkOffset, request_id, 0.0);
            for e in executor.spin(SpinOptions::default().timeout(Duration::from_millis(100))) {
                assert!(e.is_timeout() || e.is_take_failed(), "fake system: {e:?}");
            }
        }
    });
    Background {
        stop,
        handle: Some(handle),
    }
}

fn expected_file(name: &str, text: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.toml"));
    std::fs::write(&path, text).expect("write expected.toml");
    path
}

fn run_binary(prefix: &str, expected: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_e2e_check"))
        .args([
            "--expected",
            expected.to_str().unwrap(),
            "--timeout-secs",
            "20",
            "--output",
            &format!("mark_offset={}", topic(prefix, OutputKind::MarkOffset)),
            "--pipeline",
            "pipeline_a",
            "--run-service",
            &format!("/{prefix}/run"),
            "--ros-args",
            "-r",
            &format!("__node:={prefix}_checker"),
        ])
        .output()
        .expect("run e2e_check")
}

#[test]
fn only_the_specified_output_is_required_when_checking() {
    let prefix = "e2e_bin_pass";
    let _system = fake_system(prefix, "req-p");
    let expected = expected_file(
        prefix,
        "[mark_offset]\nstatus = 0\n\n[mark_offset.marks.mark_a]\ndx = { value = 0.01, tol = 0.002 }\n",
    );

    let out = run_binary(prefix, &expected);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);

    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(stdout.contains("req-p"), "{stdout}");
}

#[test]
fn passing_checks_print_each_actual_expected_and_tolerance() {
    let prefix = "e2e_bin_report";
    let _system = fake_system(prefix, "req-report");
    let expected = expected_file(
        prefix,
        r#"
[mark_offset]
status = 0

[mark_offset.marks.mark_a]
dx = { value = 0.011, tol = 0.002 }
dy = { value = -0.019, tol = 0.003 }

[mark_offset.marks.mark_b]
dx = { value = -0.49, tol = 0.025 }
"#,
    );

    let out = run_binary(prefix, &expected);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    for (item, values) in [
        ("mark_offset.status", [0.0, 0.0, 0.0]),
        ("mark_offset.marks.mark_a.dx", [0.01, 0.011, 0.002]),
        ("mark_offset.marks.mark_a.dy", [-0.02, -0.019, 0.003]),
        ("mark_offset.marks.mark_b.dx", [-0.5, -0.49, 0.025]),
    ] {
        let row = stdout
            .lines()
            .find_map(|line| line.split_once(item))
            .unwrap_or_else(|| panic!("missing {item} in {stdout}"));
        let numbers: Vec<f64> = row
            .1
            .split(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
            .filter_map(|s| s.parse().ok())
            .collect();
        assert_eq!(numbers, values, "{item} in {stdout}");
    }
}

#[test]
fn a_run_without_results_still_lists_every_expected_item() {
    let prefix = "e2e_bin_silent";
    let expected = expected_file(prefix, "[mark_offset]\nstatus = 0\n");

    let out = run_binary(prefix, &expected);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "stdout:\n{stdout}");
    assert!(
        stdout.contains("mark_offset.status：未收到／0／0"),
        "{stdout}"
    );
}

#[test]
fn a_mark_offset_violation_fails_without_reporting_unrequested_outputs() {
    let prefix = "e2e_bin_fail";
    let _system = fake_system(prefix, "req-f");
    let expected = expected_file(prefix, "[mark_offset]\nstatus = 1\n");

    let out = run_binary(prefix, &expected);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);

    assert_eq!(
        out.status.code(),
        Some(1),
        "stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(stdout.contains("status"), "{stdout}");
    assert!(stdout.contains("reason_a"), "{stdout}");
    for unrequested in [
        "mask_comparison",
        "object_geometry",
        "object_pose",
        "pose_comparison",
    ] {
        assert!(!stdout.contains(unrequested), "{stdout}");
    }
    assert!(stderr.contains("1 violation"), "{stderr}");
}

#[test]
fn an_output_error_exits_with_two_naming_the_option() {
    let expected = expected_file("e2e_bin_bad_output", "[mark_offset]\nstatus = 0\n");
    let out = Command::new(env!("CARGO_BIN_EXE_e2e_check"))
        .args([
            "--expected",
            expected.to_str().unwrap(),
            "--timeout-secs",
            "1",
            "--output",
            "unknown_kind=/e2e_bin_bad_output/x",
            "--pipeline",
            "pipeline_a",
            "--run-service",
            "/e2e_bin_bad_output/run",
        ])
        .output()
        .expect("run e2e_check");
    let stderr = String::from_utf8_lossy(&out.stderr);

    assert_eq!(out.status.code(), Some(2), "stderr:\n{stderr}");
    assert!(stderr.contains("--output"), "{stderr}");
}

#[test]
fn checking_an_output_that_was_not_specified_fails() {
    let prefix = "e2e_bin_unrequested";
    let _system = fake_system(prefix, "req-u");
    let expected = expected_file(
        prefix,
        "[mark_offset]\nstatus = 0\n\n[object_pose]\nposition_x = { value = 0.1, tol = 0.01 }\n",
    );

    let out = run_binary(prefix, &expected);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);

    assert_eq!(
        out.status.code(),
        Some(1),
        "stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(stdout.contains("object_pose"), "{stdout}");
    assert!(stdout.contains("not requested"), "{stdout}");
    assert!(stderr.contains("1 violation"), "{stderr}");
}

#[test]
fn two_outputs_on_the_same_topic_exit_with_two_naming_the_topic() {
    let expected = expected_file("e2e_bin_same_topic", "[mark_offset]\nstatus = 0\n");
    let out = Command::new(env!("CARGO_BIN_EXE_e2e_check"))
        .args([
            "--expected",
            expected.to_str().unwrap(),
            "--timeout-secs",
            "1",
            "--output",
            "object_pose=/e2e_bin_same_topic/shared",
            "--output",
            "mark_offset=/e2e_bin_same_topic/shared",
            "--pipeline",
            "pipeline_a",
            "--run-service",
            "/e2e_bin_same_topic/run",
        ])
        .output()
        .expect("run e2e_check");
    let stderr = String::from_utf8_lossy(&out.stderr);

    assert_eq!(out.status.code(), Some(2), "stderr:\n{stderr}");
    assert!(stderr.contains("--output"), "{stderr}");
    assert!(stderr.contains("/e2e_bin_same_topic/shared"), "{stderr}");
}
