mod common;

use std::path::PathBuf;

use common::*;
use prompt_publisher::rclrs::{QoSDurabilityPolicy, QoSHistoryPolicy, QoSReliabilityPolicy};
use prompt_publisher::{load, parse_config, prompt_qos, PromptSpec};

const TWO: &str = r#"
[[prompt]]
name = "mark_a"
image = "/data/a.png"
mask = "/data/a_mask.png"
topic = "/prompts/mark_a"

[[prompt]]
name = "mark_b"
image = "/data/b.png"
mask = "/data/b_mask.png"
topic = "/prompts/mark_b"
"#;

#[test]
fn parses_every_prompt_entry_in_order() {
    let specs = parse_config(TWO).expect("valid config");
    assert_eq!(
        specs,
        vec![
            PromptSpec {
                name: "mark_a".into(),
                image: PathBuf::from("/data/a.png"),
                mask: PathBuf::from("/data/a_mask.png"),
                topic: "/prompts/mark_a".into(),
            },
            PromptSpec {
                name: "mark_b".into(),
                image: PathBuf::from("/data/b.png"),
                mask: PathBuf::from("/data/b_mask.png"),
                topic: "/prompts/mark_b".into(),
            },
        ]
    );
}

#[test]
fn a_duplicate_name_is_an_error_naming_it() {
    let text = TWO.replace("\"mark_b\"", "\"mark_a\"");
    let err = parse_config(&text).expect_err("names must be unique");
    assert!(err.to_string().contains("mark_a"), "{err}");
}

#[test]
fn a_missing_field_is_an_error_naming_it() {
    let text = TWO.replace("topic = \"/prompts/mark_b\"", "");
    let err = parse_config(&text).expect_err("topic is required");
    assert!(err.to_string().contains("topic"), "{err}");
}

#[test]
fn a_missing_config_file_is_an_error_naming_it() {
    let dir = scratch("missing_config");
    let config = dir.join("absent.toml");
    let err = load(&config).expect_err("config does not exist");
    assert!(
        err.to_string().contains(&config.display().to_string()),
        "{err}"
    );
}

#[test]
fn a_missing_image_is_an_error_naming_the_file() {
    let dir = scratch("missing_image");
    let f = fixture(&dir, "mark_a", "/prompts/mark_a", 4, 3, 1);
    let absent = dir.join("absent_image.png");
    let config = dir.join("prompts.toml");
    write_config(
        &config,
        &[Entry {
            image: &absent,
            ..entry(&f)
        }],
    );
    let err = load(&config).expect_err("image does not exist");
    assert!(
        err.to_string().contains(&absent.display().to_string()),
        "{err}"
    );
}

#[test]
fn a_missing_mask_is_an_error_naming_the_file() {
    let dir = scratch("missing_mask");
    let f = fixture(&dir, "mark_a", "/prompts/mark_a", 4, 3, 1);
    let absent = dir.join("absent_mask.png");
    let config = dir.join("prompts.toml");
    write_config(
        &config,
        &[Entry {
            mask: &absent,
            ..entry(&f)
        }],
    );
    let err = load(&config).expect_err("mask does not exist");
    assert!(
        err.to_string().contains(&absent.display().to_string()),
        "{err}"
    );
}

#[test]
fn a_size_mismatch_is_an_error_naming_the_prompt() {
    let dir = scratch("size_mismatch");
    let a = fixture(&dir, "mark_a", "/prompts/mark_a", 4, 3, 1);
    let b = fixture(&dir, "mark_b", "/prompts/mark_b", 4, 3, 2);
    let small = dir.join("small_mask.png");
    write_gray(&small, 2, 3, &mask_pixels(2, 3));
    let config = dir.join("prompts.toml");
    write_config(
        &config,
        &[
            entry(&a),
            Entry {
                mask: &small,
                ..entry(&b)
            },
        ],
    );
    let err = load(&config).expect_err("mask size differs from image size");
    let text = err.to_string();
    assert!(text.contains("mark_b"), "{text}");
    assert!(!text.contains("mark_a"), "{text}");
}

#[test]
fn a_multi_channel_mask_is_an_error_naming_the_file() {
    let dir = scratch("rgb_mask");
    let f = fixture(&dir, "mark_a", "/prompts/mark_a", 4, 3, 1);
    let rgb_mask = dir.join("rgb_mask.png");
    write_rgb(&rgb_mask, 4, 3, &rgb_pixels(4, 3, 9));
    let config = dir.join("prompts.toml");
    write_config(
        &config,
        &[Entry {
            mask: &rgb_mask,
            ..entry(&f)
        }],
    );
    let err = load(&config).expect_err("mask must be single channel or binary");
    assert!(
        err.to_string().contains(&rgb_mask.display().to_string()),
        "{err}"
    );
}

#[test]
fn loads_each_prompt_as_rgb8_image_and_mono8_mask() {
    let dir = scratch("loads");
    let a = fixture(&dir, "mark_a", "/prompts/mark_a", 5, 3, 1);
    let b = fixture(&dir, "mark_b", "/prompts/mark_b", 2, 4, 2);
    let config = dir.join("prompts.toml");
    write_config(&config, &[entry(&a), entry(&b)]);

    let loaded = load(&config).expect("valid config and files");
    assert_eq!(loaded.len(), 2);
    for (got, want) in loaded.iter().zip([&a, &b]) {
        assert_eq!(got.topic, want.topic);
        assert_eq!(got.prompt.name, want.name);
        let image = &got.prompt.image;
        assert_eq!(
            (image.width, image.height),
            (want.width, want.height),
            "{}",
            want.name
        );
        assert_eq!(image.encoding, "rgb8");
        assert_eq!(image.step, want.width * 3);
        assert_eq!(image.data, want.rgb, "{}", want.name);
        let mask = &got.prompt.mask;
        assert_eq!(
            (mask.width, mask.height),
            (want.width, want.height),
            "{}",
            want.name
        );
        assert_eq!(mask.encoding, "mono8");
        assert_eq!(mask.step, want.width);
        assert_eq!(mask.data, want.mono, "{}", want.name);
    }
}

#[test]
fn a_binary_mask_becomes_mono8_zero_or_255() {
    let dir = scratch("binary_mask");
    let f = fixture(&dir, "mark_a", "/prompts/mark_a", 11, 3, 1);
    let binary = dir.join("binary_mask.png");
    write_binary(&binary, 11, 3, &f.mono);
    let config = dir.join("prompts.toml");
    write_config(
        &config,
        &[Entry {
            mask: &binary,
            ..entry(&f)
        }],
    );

    let loaded = load(&config).expect("binary mask is accepted");
    let mask = &loaded[0].prompt.mask;
    assert_eq!(mask.encoding, "mono8");
    assert_eq!(mask.step, 11);
    assert_eq!(mask.data, f.mono);
}

#[test]
fn prompt_qos_is_reliable_transient_local_keep_last_one() {
    let qos = prompt_qos();
    assert!(matches!(qos.reliability, QoSReliabilityPolicy::Reliable));
    assert!(matches!(
        qos.durability,
        QoSDurabilityPolicy::TransientLocal
    ));
    assert!(matches!(
        qos.history,
        QoSHistoryPolicy::KeepLast { depth: 1 }
    ));
}
