mod common;

use std::fs;

use common::{scratch, write_camera_info, write_png, write_png_as, HEIGHT, WIDTH};
use e2e_image_publisher::{load_camera_info, load_frames, LoadError};

#[test]
fn loads_single_png_as_rgb8() {
    let dir = scratch("single");
    let path = dir.join("mark_a.png");
    let data = write_png(&path, 3);
    let frames = load_frames(&path).unwrap();
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].path, path);
    assert_eq!(frames[0].width, WIDTH);
    assert_eq!(frames[0].height, HEIGHT);
    assert_eq!(frames[0].data, data);
}

#[test]
fn loads_folder_sorted_by_file_name() {
    let dir = scratch("folder");
    let b = write_png(&dir.join("frame_b.png"), 20);
    let c = write_png(&dir.join("frame_c.png"), 30);
    let a = write_png(&dir.join("frame_a.png"), 10);
    let frames = load_frames(&dir).unwrap();
    let names: Vec<_> = frames
        .iter()
        .map(|f| f.path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["frame_a.png", "frame_b.png", "frame_c.png"]);
    assert_eq!(frames[0].data, a);
    assert_eq!(frames[1].data, b);
    assert_eq!(frames[2].data, c);
}

#[test]
fn missing_input_is_named() {
    let dir = scratch("missing");
    let path = dir.join("absent.png");
    let err = load_frames(&path).unwrap_err();
    assert!(
        matches!(&err, LoadError::NotFound(p) if *p == path),
        "{err:?}"
    );
    assert!(err.to_string().contains(&*path.to_string_lossy()), "{err}");
}

#[test]
fn non_png_file_is_named() {
    let dir = scratch("not_png");
    for name in ["fake.png", "notes.txt"] {
        let path = dir.join(name);
        fs::write(&path, "plain text").unwrap();
        let err = load_frames(&path).unwrap_err();
        assert!(
            matches!(&err, LoadError::NotPng(p) if *p == path),
            "{err:?}"
        );
        assert!(err.to_string().contains(&*path.to_string_lossy()), "{err}");
    }
}

#[test]
fn non_png_file_in_folder_is_named() {
    let dir = scratch("folder_not_png");
    write_png(&dir.join("frame_a.png"), 1);
    let bad = dir.join("frame_b.png");
    fs::write(&bad, "plain text").unwrap();
    let err = load_frames(&dir).unwrap_err();
    assert!(matches!(&err, LoadError::NotPng(p) if *p == bad), "{err:?}");
    assert!(err.to_string().contains(&*bad.to_string_lossy()), "{err}");
}

#[test]
fn empty_folder_is_named() {
    let dir = scratch("empty");
    let err = load_frames(&dir).unwrap_err();
    assert!(
        matches!(&err, LoadError::EmptyDir(p) if *p == dir),
        "{err:?}"
    );
    assert!(err.to_string().contains(&*dir.to_string_lossy()), "{err}");
}

#[test]
fn loads_camera_info_yaml() {
    let dir = scratch("camera_info");
    let path = dir.join("camera_info.yaml");
    write_camera_info(&path);
    let info = load_camera_info(&path).unwrap();
    assert_eq!(info.width, 4);
    assert_eq!(info.height, 3);
    assert_eq!(info.distortion_model, "plumb_bob");
    assert_eq!(info.d, vec![0.1, -0.2, 0.01, 0.02, 0.03]);
    assert_eq!(info.k, [10.0, 0.0, 2.0, 0.0, 11.0, 1.5, 0.0, 0.0, 1.0]);
    assert_eq!(info.r, [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
    assert_eq!(
        info.p,
        [10.0, 0.0, 2.0, 0.0, 0.0, 11.0, 1.5, 0.0, 0.0, 0.0, 1.0, 0.0]
    );
}

#[test]
fn missing_camera_info_is_named() {
    let dir = scratch("camera_info_missing");
    let path = dir.join("absent.yaml");
    let err = load_camera_info(&path).unwrap_err();
    assert!(
        matches!(&err, LoadError::NotFound(p) if *p == path),
        "{err:?}"
    );
    assert!(err.to_string().contains(&*path.to_string_lossy()), "{err}");
}

#[test]
fn invalid_camera_info_is_named() {
    let dir = scratch("camera_info_invalid");
    let path = dir.join("camera_info.yaml");
    fs::write(&path, "image_width: [not, a, number]\n").unwrap();
    let err = load_camera_info(&path).unwrap_err();
    assert!(
        matches!(&err, LoadError::InvalidCameraInfo { path: p, .. } if *p == path),
        "{err:?}"
    );
    assert!(err.to_string().contains(&*path.to_string_lossy()), "{err}");
}

#[test]
fn rgba_png_drops_alpha() {
    let dir = scratch("rgba");
    let path = dir.join("mark_a.png");
    let rgba: Vec<u8> = (0..WIDTH * HEIGHT * 4).map(|i| (i * 5 + 1) as u8).collect();
    write_png_as(&path, png::ColorType::Rgba, png::BitDepth::Eight, &rgba);
    let expected: Vec<u8> = rgba.chunks(4).flat_map(|px| px[..3].to_vec()).collect();
    let frames = load_frames(&path).unwrap();
    assert_eq!(frames[0].width, WIDTH);
    assert_eq!(frames[0].height, HEIGHT);
    assert_eq!(frames[0].data, expected);
}

#[test]
fn grayscale_png_is_copied_to_three_channels() {
    let dir = scratch("gray");
    let path = dir.join("mark_b.png");
    let gray: Vec<u8> = (0..WIDTH * HEIGHT).map(|i| (i * 11 + 3) as u8).collect();
    write_png_as(
        &path,
        png::ColorType::Grayscale,
        png::BitDepth::Eight,
        &gray,
    );
    let expected: Vec<u8> = gray.iter().flat_map(|v| [*v, *v, *v]).collect();
    let frames = load_frames(&path).unwrap();
    assert_eq!(frames[0].data, expected);
}

#[test]
fn sixteen_bit_png_is_named() {
    let dir = scratch("sixteen_bit");
    for (name, color, channels) in [
        ("rgb16.png", png::ColorType::Rgb, 3),
        ("gray16.png", png::ColorType::Grayscale, 1),
    ] {
        let path = dir.join(name);
        let data = vec![7u8; (WIDTH * HEIGHT * channels * 2) as usize];
        write_png_as(&path, color, png::BitDepth::Sixteen, &data);
        let err = load_frames(&path).unwrap_err();
        assert!(
            err.to_string().contains(&*path.to_string_lossy()),
            "{name}: {err}"
        );
    }
}

#[test]
fn sixteen_bit_png_in_folder_is_named() {
    let dir = scratch("folder_sixteen_bit");
    write_png(&dir.join("frame_a.png"), 1);
    let bad = dir.join("frame_b.png");
    let data = vec![7u8; (WIDTH * HEIGHT * 3 * 2) as usize];
    write_png_as(&bad, png::ColorType::Rgb, png::BitDepth::Sixteen, &data);
    let err = load_frames(&dir).unwrap_err();
    assert!(err.to_string().contains(&*bad.to_string_lossy()), "{err}");
}
