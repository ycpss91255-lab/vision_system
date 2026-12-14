mod common;

use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use common::*;

const BIN: &str = env!("CARGO_BIN_EXE_prompt_publisher");

fn run(args: &[&OsStr]) -> Output {
    Command::new(BIN)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("run prompt_publisher")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn with_config(config: &Path, rest: &[&str]) -> Output {
    let mut args = vec![OsStr::new("--config"), config.as_os_str()];
    args.extend(rest.iter().map(OsStr::new));
    run(&args)
}

#[test]
fn a_missing_config_file_exits_with_two() {
    let dir = scratch("exit_missing_config");
    let output = with_config(&dir.join("absent.toml"), &[]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
}

#[test]
fn an_unknown_option_exits_with_two_naming_it() {
    let output = run(&[OsStr::new("--bogus")]);
    assert_eq!(output.status.code(), Some(2), "{:?}", output.status);
    assert!(stderr(&output).contains("--bogus"), "{}", stderr(&output));
}

#[test]
fn a_duplicate_name_exits_with_two_naming_it() {
    let dir = scratch("exit_duplicate_name");
    let a = fixture(&dir, "mark_a", "/pp_exit/mark_a", 2, 2, 1);
    let b = fixture(&dir, "mark_b", "/pp_exit/mark_b", 2, 2, 2);
    let config = dir.join("prompts.toml");
    write_config(
        &config,
        &[
            entry(&a),
            Entry {
                name: "mark_a",
                ..entry(&b)
            },
        ],
    );

    let output = with_config(&config, &[]);
    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(stderr(&output).contains("mark_a"), "{}", stderr(&output));
}

#[test]
fn a_ros_initialisation_error_exits_with_one() {
    let dir = scratch("exit_ros_error");
    let a = fixture(&dir, "mark_a", "/pp_exit/mark_a", 2, 2, 1);
    let config = dir.join("prompts.toml");
    write_config(&config, &[entry(&a)]);

    let output = with_config(&config, &["--ros-args", "-r"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
}

#[test]
fn an_invalid_topic_exits_with_two_naming_prompt_and_topic() {
    let dir = scratch("exit_invalid_topic");
    let a = fixture(&dir, "mark_a", "/pp_exit/mark_a", 2, 2, 1);
    let b = fixture(&dir, "mark_b", "/pp_exit/bad topic", 2, 2, 2);
    let config = dir.join("prompts.toml");
    write_config(&config, &[entry(&a), entry(&b)]);

    let output = with_config(&config, &[]);
    let text = stderr(&output);
    assert_eq!(output.status.code(), Some(2), "{text}");
    assert!(text.contains("mark_b"), "{text}");
    assert!(text.contains("/pp_exit/bad topic"), "{text}");
}
