use std::path::PathBuf;

use e2e_image_publisher::cli::{parse, Args};

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

const REQUIRED: [&str; 8] = [
    "--input",
    "/data/frames",
    "--topic",
    "/cam/image",
    "--rate-hz",
    "2.5",
    "--frame-id",
    "cam_a",
];

#[test]
fn parses_required_options() {
    let parsed = parse(args(&REQUIRED)).unwrap();
    assert_eq!(
        parsed,
        Args {
            input: PathBuf::from("/data/frames"),
            topic: "/cam/image".into(),
            rate_hz: 2.5,
            frame_id: "cam_a".into(),
            camera_info: None,
            camera_info_topic: None,
        }
    );
}

#[test]
fn parses_camera_info_options() {
    let mut list = REQUIRED.to_vec();
    list.extend([
        "--camera-info",
        "/data/camera_info.yaml",
        "--camera-info-topic",
        "/cam/camera_info",
    ]);
    let parsed = parse(args(&list)).unwrap();
    assert_eq!(
        parsed.camera_info,
        Some(PathBuf::from("/data/camera_info.yaml"))
    );
    assert_eq!(
        parsed.camera_info_topic.as_deref(),
        Some("/cam/camera_info")
    );
}

#[test]
fn stops_at_ros_args() {
    let mut list = REQUIRED.to_vec();
    list.extend(["--ros-args", "-r", "__node:=other"]);
    assert!(parse(args(&list)).is_ok());
}

#[test]
fn names_each_missing_required_option() {
    for option in ["--input", "--topic", "--rate-hz", "--frame-id"] {
        let i = REQUIRED.iter().position(|o| *o == option).unwrap();
        let mut list = REQUIRED.to_vec();
        list.drain(i..i + 2);
        let err = parse(args(&list)).unwrap_err();
        assert!(err.contains(option), "{option}: {err}");
    }
}

#[test]
fn rejects_non_positive_or_non_numeric_rate() {
    for bad in ["0", "-1", "abc", "inf", "NaN"] {
        let mut list = REQUIRED.to_vec();
        list[5] = bad;
        let err = parse(args(&list)).unwrap_err();
        assert!(err.contains("--rate-hz"), "{bad}: {err}");
    }
}

#[test]
fn camera_info_requires_its_topic() {
    let mut list = REQUIRED.to_vec();
    list.extend(["--camera-info", "/data/camera_info.yaml"]);
    let err = parse(args(&list)).unwrap_err();
    assert!(err.contains("--camera-info-topic"), "{err}");
}

#[test]
fn rejects_unknown_option() {
    let mut list = REQUIRED.to_vec();
    list.extend(["--bogus", "x"]);
    let err = parse(args(&list)).unwrap_err();
    assert!(err.contains("--bogus"), "{err}");
}

#[test]
fn names_option_missing_its_value() {
    let err = parse(args(&["--input"])).unwrap_err();
    assert!(err.contains("--input"), "{err}");
}
