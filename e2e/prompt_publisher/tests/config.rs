mod common;

use std::fs;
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

fn single(
    dir: &std::path::Path,
    f: &Fixture,
    image: &std::path::Path,
    mask: &std::path::Path,
) -> PathBuf {
    let config = dir.join("prompts.toml");
    write_config(
        &config,
        &[Entry {
            image,
            mask,
            ..entry(f)
        }],
    );
    config
}

#[test]
fn a_config_without_any_prompt_is_an_error() {
    let err = parse_config("").expect_err("at least one [[prompt]] is required");
    assert!(err.to_string().contains("prompt"), "{err}");
}

#[test]
fn relative_paths_resolve_against_the_config_directory() {
    let dir = scratch("relative_paths");
    let nested = dir.join("files");
    fs::create_dir_all(&nested).unwrap();
    let f = fixture(&nested, "mark_a", "/prompts/mark_a", 4, 3, 1);
    let config = dir.join("prompts.toml");
    fs::write(
        &config,
        "[[prompt]]\nname = \"mark_a\"\nimage = \"files/mark_a_image.png\"\nmask = \"files/mark_a_mask.png\"\ntopic = \"/prompts/mark_a\"\n",
    )
    .unwrap();
    assert_ne!(std::env::current_dir().unwrap(), dir);

    let loaded = load(&config).expect("relative paths are found next to the config");
    assert_eq!(loaded[0].prompt.image.data, f.rgb);
    assert_eq!(loaded[0].prompt.mask.data, f.mono);
}

#[test]
fn a_grey_mask_is_thresholded_at_128() {
    let dir = scratch("grey_threshold");
    let f = fixture(&dir, "mark_a", "/prompts/mark_a", 3, 2, 1);
    let grey = dir.join("grey_mask.png");
    write_gray(&grey, 3, 2, &[0, 1, 127, 128, 200, 255]);
    let config = single(&dir, &f, &f.image, &grey);

    let loaded = load(&config).expect("grey mask is accepted");
    assert_eq!(loaded[0].prompt.mask.data, vec![0, 0, 0, 255, 255, 255]);
}

#[test]
fn an_rgb_mask_uses_its_first_channel_thresholded() {
    let dir = scratch("rgb_mask_first_channel");
    let f = fixture(&dir, "mark_a", "/prompts/mark_a", 3, 1, 1);
    let mask = dir.join("rgb_mask.png");
    write_rgb(&mask, 3, 1, &[127, 255, 255, 128, 0, 0, 200, 0, 0]);
    let config = single(&dir, &f, &f.image, &mask);

    let loaded = load(&config).expect("colour mask is accepted");
    assert_eq!(loaded[0].prompt.mask.encoding, "mono8");
    assert_eq!(loaded[0].prompt.mask.data, vec![0, 255, 255]);
}

#[test]
fn an_rgba_mask_uses_its_first_channel_thresholded() {
    let dir = scratch("rgba_mask_first_channel");
    let f = fixture(&dir, "mark_a", "/prompts/mark_a", 2, 1, 1);
    let mask = dir.join("rgba_mask.png");
    write_png(
        &mask,
        2,
        1,
        png::ColorType::Rgba,
        png::BitDepth::Eight,
        &[10, 255, 255, 255, 240, 0, 0, 0],
    );
    let config = single(&dir, &f, &f.image, &mask);

    let loaded = load(&config).expect("RGBA mask is accepted");
    assert_eq!(loaded[0].prompt.mask.data, vec![0, 255]);
}

#[test]
fn an_rgba_image_drops_alpha() {
    let dir = scratch("rgba_image");
    let f = fixture(&dir, "mark_a", "/prompts/mark_a", 2, 1, 1);
    let image = dir.join("rgba_image.png");
    write_png(
        &image,
        2,
        1,
        png::ColorType::Rgba,
        png::BitDepth::Eight,
        &[1, 2, 3, 4, 5, 6, 7, 8],
    );
    let config = single(&dir, &f, &image, &f.mask);

    let loaded = load(&config).expect("RGBA image is accepted");
    let msg = &loaded[0].prompt.image;
    assert_eq!(msg.encoding, "rgb8");
    assert_eq!(msg.step, 6);
    assert_eq!(msg.data, vec![1, 2, 3, 5, 6, 7]);
}

#[test]
fn a_grey_image_is_copied_to_three_channels() {
    let dir = scratch("grey_image");
    let f = fixture(&dir, "mark_a", "/prompts/mark_a", 3, 1, 1);
    let image = dir.join("grey_image.png");
    write_gray(&image, 3, 1, &[9, 100, 250]);
    let config = single(&dir, &f, &image, &f.mask);

    let loaded = load(&config).expect("grey image is accepted");
    let msg = &loaded[0].prompt.image;
    assert_eq!(msg.encoding, "rgb8");
    assert_eq!(msg.step, 9);
    assert_eq!(msg.data, vec![9, 9, 9, 100, 100, 100, 250, 250, 250]);
}

#[test]
fn a_sixteen_bit_image_is_an_error_naming_the_file() {
    let dir = scratch("sixteen_bit_image");
    let f = fixture(&dir, "mark_a", "/prompts/mark_a", 2, 1, 1);
    let image = dir.join("rgb16_image.png");
    write_png(
        &image,
        2,
        1,
        png::ColorType::Rgb,
        png::BitDepth::Sixteen,
        &[0u8; 12],
    );
    let config = single(&dir, &f, &image, &f.mask);

    let err = load(&config).expect_err("16-bit image is rejected");
    assert!(
        err.to_string().contains(&image.display().to_string()),
        "{err}"
    );
}

#[test]
fn image_and_mask_frame_ids_are_empty() {
    let dir = scratch("frame_id");
    let f = fixture(&dir, "mark_a", "/prompts/mark_a", 2, 2, 1);
    let config = dir.join("prompts.toml");
    write_config(&config, &[entry(&f)]);

    let loaded = load(&config).expect("valid config");
    assert_eq!(loaded[0].prompt.image.header.frame_id, "");
    assert_eq!(loaded[0].prompt.mask.header.frame_id, "");
}

#[test]
fn a_sixteen_bit_mask_is_an_error_naming_the_file() {
    let dir = scratch("sixteen_bit_mask");
    let f = fixture(&dir, "mark_a", "/prompts/mark_a", 2, 1, 1);
    let mask = dir.join("grey16_mask.png");
    write_png(
        &mask,
        2,
        1,
        png::ColorType::Grayscale,
        png::BitDepth::Sixteen,
        &[0u8, 0, 255, 255],
    );
    let config = single(&dir, &f, &f.image, &mask);

    let err = load(&config).expect_err("16-bit mask is rejected");
    assert!(
        err.to_string().contains(&mask.display().to_string()),
        "{err}"
    );
}

#[test]
fn a_duplicate_name_is_an_error_through_load() {
    let dir = scratch("duplicate_name_load");
    let a = fixture(&dir, "mark_a", "/prompts/mark_a", 2, 2, 1);
    let b = fixture(&dir, "mark_b", "/prompts/mark_b", 2, 2, 2);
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

    let err = load(&config).expect_err("names must be unique");
    assert!(err.to_string().contains("mark_a"), "{err}");
}

#[test]
fn invalid_toml_is_an_error() {
    let err = parse_config("[[prompt]\nname = ").expect_err("not TOML");
    assert!(err.to_string().contains("invalid config"), "{err}");
}

fn write_palette(path: &std::path::Path, width: u32, height: u32, palette: &[u8], indices: &[u8]) {
    let file = fs::File::create(path).unwrap();
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    encoder.set_color(png::ColorType::Indexed);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_palette(palette.to_vec());
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(indices).unwrap();
}

#[test]
fn a_palette_image_is_expanded_to_rgb8() {
    let dir = scratch("palette_image");
    let f = fixture(&dir, "mark_a", "/prompts/mark_a", 3, 1, 1);
    let image = dir.join("palette_image.png");
    write_palette(&image, 3, 1, &[10, 20, 30, 40, 50, 60], &[1, 0, 1]);
    let config = single(&dir, &f, &image, &f.mask);

    let loaded = load(&config).expect("palette image is accepted");
    let msg = &loaded[0].prompt.image;
    assert_eq!(msg.encoding, "rgb8");
    assert_eq!(msg.step, 9);
    assert_eq!(msg.data, vec![40, 50, 60, 10, 20, 30, 40, 50, 60]);
}

#[test]
fn a_palette_mask_uses_the_first_channel_of_its_colour() {
    let dir = scratch("palette_mask");
    let f = fixture(&dir, "mark_a", "/prompts/mark_a", 3, 1, 1);
    let mask = dir.join("palette_mask.png");
    write_palette(&mask, 3, 1, &[0, 255, 255, 200, 0, 0], &[0, 1, 0]);
    let config = single(&dir, &f, &f.image, &mask);

    let loaded = load(&config).expect("palette mask is accepted");
    assert_eq!(loaded[0].prompt.mask.encoding, "mono8");
    assert_eq!(loaded[0].prompt.mask.data, vec![0, 255, 0]);
}

#[test]
fn a_grey_alpha_image_drops_alpha_and_copies_grey() {
    let dir = scratch("grey_alpha_image");
    let f = fixture(&dir, "mark_a", "/prompts/mark_a", 2, 1, 1);
    let image = dir.join("grey_alpha_image.png");
    write_png(
        &image,
        2,
        1,
        png::ColorType::GrayscaleAlpha,
        png::BitDepth::Eight,
        &[9, 0, 200, 255],
    );
    let config = single(&dir, &f, &image, &f.mask);

    let loaded = load(&config).expect("grey + alpha image is accepted");
    let msg = &loaded[0].prompt.image;
    assert_eq!(msg.encoding, "rgb8");
    assert_eq!(msg.step, 6);
    assert_eq!(msg.data, vec![9, 9, 9, 200, 200, 200]);
}

#[test]
fn a_grey_alpha_mask_uses_its_grey_channel_thresholded() {
    let dir = scratch("grey_alpha_mask");
    let f = fixture(&dir, "mark_a", "/prompts/mark_a", 2, 1, 1);
    let mask = dir.join("grey_alpha_mask.png");
    write_png(
        &mask,
        2,
        1,
        png::ColorType::GrayscaleAlpha,
        png::BitDepth::Eight,
        &[100, 255, 130, 0],
    );
    let config = single(&dir, &f, &f.image, &mask);

    let loaded = load(&config).expect("grey + alpha mask is accepted");
    assert_eq!(loaded[0].prompt.mask.data, vec![0, 255]);
}

fn with_topic(topic: &str) -> String {
    TWO.replace("\"/prompts/mark_b\"", &format!("{topic:?}"))
}

#[test]
fn an_invalid_topic_is_an_error_naming_the_prompt_and_topic() {
    for topic in [
        "",
        "bad topic",
        "/prompts//mark_b",
        "/prompts/mark_b/",
        "/prompts/1mark",
        "~mark_b",
        "/prompts/~mark_b",
        "/prompts/{node}",
        "/prompts/mark-b",
    ] {
        let err = parse_config(&with_topic(topic)).expect_err(topic);
        let text = err.to_string();
        assert!(text.contains("mark_b"), "{topic:?}: {text}");
        assert!(text.contains(&format!("{topic:?}")), "{topic:?}: {text}");
    }
}

#[test]
fn valid_topic_forms_are_accepted() {
    for topic in [
        "/prompts/mark_b",
        "prompts/mark_b",
        "mark_b",
        "~/mark_b",
        "/a_1/B2",
    ] {
        parse_config(&with_topic(topic)).unwrap_or_else(|e| panic!("{topic:?}: {e}"));
    }
}

#[test]
fn an_invalid_topic_in_any_entry_rejects_the_whole_config_through_load() {
    let dir = scratch("invalid_topic_load");
    let a = fixture(&dir, "mark_a", "/prompts/mark_a", 2, 2, 1);
    let b = fixture(&dir, "mark_b", "bad topic", 2, 2, 2);
    let config = dir.join("prompts.toml");
    write_config(&config, &[entry(&a), entry(&b)]);

    let err = load(&config).expect_err("one invalid topic rejects every prompt");
    assert!(err.to_string().contains("mark_b"), "{err}");
}

#[test]
fn a_shared_topic_is_an_error_naming_both_prompts() {
    let err = parse_config(&with_topic("/prompts/mark_a")).expect_err("topics must be unique");
    let text = err.to_string();
    assert!(text.contains("mark_a"), "{text}");
    assert!(text.contains("mark_b"), "{text}");
    assert!(text.contains("\"/prompts/mark_a\""), "{text}");
}

#[test]
fn a_parse_error_through_load_names_the_config_file() {
    let dir = scratch("parse_error_path");
    let config = dir.join("prompts.toml");
    fs::write(&config, "[[prompt]\nname = ").unwrap();

    let err = load(&config).expect_err("not TOML");
    assert!(
        err.to_string().contains(&config.display().to_string()),
        "{err}"
    );
}

#[test]
fn an_unknown_key_in_a_prompt_is_an_error_naming_it() {
    let text = TWO.replace(
        "topic = \"/prompts/mark_b\"",
        "topic = \"/prompts/mark_b\"\ncolour = \"red\"",
    );
    let err = parse_config(&text).expect_err("unknown keys are rejected");
    assert!(err.to_string().contains("colour"), "{err}");
}

#[test]
fn an_unknown_top_level_key_is_an_error_naming_it() {
    let text = format!("{TWO}\n[[promt]]\nname = \"mark_c\"\n");
    let err = parse_config(&text).expect_err("unknown tables are rejected");
    assert!(err.to_string().contains("promt"), "{err}");
}
