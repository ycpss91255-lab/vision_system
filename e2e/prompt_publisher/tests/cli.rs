use std::path::PathBuf;

use prompt_publisher::cli;

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn parses_the_config_path() {
    let got = cli::parse(args(&["--config", "/data/prompts.toml"])).expect("valid arguments");
    assert_eq!(
        got,
        cli::Args {
            config: PathBuf::from("/data/prompts.toml"),
        }
    );
}

#[test]
fn ros_args_are_left_to_ros() {
    let got = cli::parse(args(&[
        "--config",
        "/data/prompts.toml",
        "--ros-args",
        "-r",
        "__node:=prompts",
    ]))
    .expect("ROS arguments are ignored");
    assert_eq!(got.config, PathBuf::from("/data/prompts.toml"));
}

#[test]
fn a_missing_config_option_is_an_error_naming_it() {
    let err = cli::parse(args(&[])).expect_err("config is required");
    assert!(err.contains("--config"), "{err}");
}
