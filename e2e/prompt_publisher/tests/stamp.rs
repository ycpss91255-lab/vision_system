use prompt_publisher::ros_env::builtin_interfaces::msg::Time;
use prompt_publisher::stamp;

#[test]
fn splits_nanoseconds_into_sec_and_nanosec() {
    let got = stamp("mark_a", 1_500_000_007).expect("in range");
    assert_eq!(
        got,
        Time {
            sec: 1,
            nanosec: 500_000_007,
        }
    );
}

#[test]
fn the_last_representable_second_is_accepted() {
    let nsec = i64::from(i32::MAX) * 1_000_000_000 + 999_999_999;
    let got = stamp("mark_a", nsec).expect("in range");
    assert_eq!((got.sec, got.nanosec), (i32::MAX, 999_999_999));
}

#[test]
fn seconds_past_i32_are_an_error_naming_the_prompt() {
    let nsec = (i64::from(i32::MAX) + 1) * 1_000_000_000;
    let err = stamp("mark_a", nsec).expect_err("seconds overflow i32");
    assert!(err.to_string().contains("mark_a"), "{err}");
}

#[test]
fn a_negative_time_is_an_error_naming_the_prompt() {
    let err = stamp("mark_b", -1).expect_err("negative time");
    assert!(err.to_string().contains("mark_b"), "{err}");
}
