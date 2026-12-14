mod common;

use std::fs;

use common::{scratch, write_camera_info, write_png, write_png_as, HEIGHT, WIDTH};
use e2e_image_publisher::{load_camera_info, load_frames, Frame, LoadError};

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

#[test]
fn grayscale_alpha_png_is_copied_to_three_channels() {
    let dir = scratch("gray_alpha");
    let path = dir.join("mark_c.png");
    let gray_alpha: Vec<u8> = (0..WIDTH * HEIGHT * 2)
        .map(|i| (i * 13 + 5) as u8)
        .collect();
    write_png_as(
        &path,
        png::ColorType::GrayscaleAlpha,
        png::BitDepth::Eight,
        &gray_alpha,
    );
    let expected: Vec<u8> = gray_alpha
        .chunks(2)
        .flat_map(|px| [px[0], px[0], px[0]])
        .collect();
    let frames = load_frames(&path).unwrap();
    assert_eq!(frames[0].data, expected);
}

#[test]
fn indexed_png_is_expanded_to_rgb8() {
    let dir = scratch("indexed");
    let path = dir.join("mark_d.png");
    let palette: [[u8; 3]; 4] = [[200, 10, 20], [30, 220, 40], [50, 60, 240], [7, 8, 9]];
    let indices: Vec<u8> = (0..WIDTH * HEIGHT).map(|i| (i % 4) as u8).collect();
    let file = std::io::BufWriter::new(fs::File::create(&path).unwrap());
    let mut encoder = png::Encoder::new(file, WIDTH, HEIGHT);
    encoder.set_color(png::ColorType::Indexed);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_palette(palette.concat());
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&indices).unwrap();
    writer.finish().unwrap();
    let expected: Vec<u8> = indices.iter().flat_map(|i| palette[*i as usize]).collect();
    let frames = load_frames(&path).unwrap();
    assert_eq!(frames[0].width, WIDTH);
    assert_eq!(frames[0].height, HEIGHT);
    assert_eq!(frames[0].data, expected);
}

fn pack_row(values: &[u8], bits: u8) -> Vec<u8> {
    let per_byte = (8 / bits) as usize;
    values
        .chunks(per_byte)
        .map(|chunk| {
            chunk.iter().enumerate().fold(0u8, |byte, (i, v)| {
                byte | (v << (8 - bits as usize * (i + 1)))
            })
        })
        .collect()
}

#[test]
fn low_bit_depth_grayscale_png_is_scaled_to_rgb8() {
    let dir = scratch("gray_low_bit");
    for (bits, depth) in [
        (1u8, png::BitDepth::One),
        (2, png::BitDepth::Two),
        (4, png::BitDepth::Four),
    ] {
        let path = dir.join(format!("gray{bits}.png"));
        let max = (1u16 << bits) as u8 - 1;
        let values: Vec<u8> = (0..WIDTH * HEIGHT).map(|i| (i as u8) % (max + 1)).collect();
        let packed: Vec<u8> = values
            .chunks(WIDTH as usize)
            .flat_map(|row| pack_row(row, bits))
            .collect();
        write_png_as(&path, png::ColorType::Grayscale, depth, &packed);
        let expected: Vec<u8> = values
            .iter()
            .map(|v| (u16::from(*v) * 255 / u16::from(max)) as u8)
            .flat_map(|v| [v, v, v])
            .collect();
        let frames = load_frames(&path).unwrap();
        assert_eq!(frames[0].data, expected, "{bits}-bit");
    }
}

#[test]
fn subfolder_in_folder_is_named() {
    let dir = scratch("folder_subfolder");
    write_png(&dir.join("frame_a.png"), 1);
    let sub = dir.join("frame_b");
    fs::create_dir(&sub).unwrap();
    let err = load_frames(&dir).unwrap_err();
    assert!(matches!(&err, LoadError::NotPng(p) if *p == sub), "{err:?}");
    assert!(err.to_string().contains(&*sub.to_string_lossy()), "{err}");
}

#[test]
fn folder_with_only_subfolder_names_it() {
    let dir = scratch("folder_only_subfolder");
    let sub = dir.join("nested");
    fs::create_dir(&sub).unwrap();
    let err = load_frames(&dir).unwrap_err();
    assert!(matches!(&err, LoadError::NotPng(p) if *p == sub), "{err:?}");
}

fn symlink_loop(path: &std::path::Path) -> String {
    std::os::unix::fs::symlink(path, path).unwrap();
    fs::File::open(path).unwrap_err().to_string()
}

fn assert_io_error(err: &LoadError, path: &std::path::Path, reason: &str) {
    assert!(
        matches!(err, LoadError::Io { path: p, .. } if *p == path),
        "{err:?}"
    );
    let text = err.to_string();
    assert!(text.contains(&*path.to_string_lossy()), "{text}");
    assert!(text.contains(reason), "{text}");
    assert!(!text.contains("not found"), "{text}");
    assert!(!text.contains("not an 8-bit PNG"), "{text}");
}

#[test]
fn input_io_error_is_reported_with_reason() {
    let dir = scratch("io_input");
    let path = dir.join("loop.png");
    let reason = symlink_loop(&path);
    let err = load_frames(&path).unwrap_err();
    assert_io_error(&err, &path, &reason);
}

#[test]
fn io_error_in_folder_is_reported_with_reason() {
    let dir = scratch("io_folder");
    write_png(&dir.join("frame_a.png"), 1);
    let bad = dir.join("frame_b.png");
    let reason = symlink_loop(&bad);
    let err = load_frames(&dir).unwrap_err();
    assert_io_error(&err, &bad, &reason);
}

#[test]
fn camera_info_io_error_is_reported_with_reason() {
    let dir = scratch("io_camera_info");
    let path = dir.join("camera_info.yaml");
    let reason = symlink_loop(&path);
    let err = load_camera_info(&path).unwrap_err();
    assert_io_error(&err, &path, &reason);
}

fn make_fifo(path: &std::path::Path) {
    let status = std::process::Command::new("mkfifo")
        .arg(path)
        .status()
        .unwrap();
    assert!(status.success(), "mkfifo {}", path.display());
}

fn load_within_timeout(path: std::path::PathBuf) -> Result<Vec<Frame>, LoadError> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(load_frames(&path));
    });
    rx.recv_timeout(std::time::Duration::from_secs(5))
        .expect("load_frames blocked")
}

#[test]
fn fifo_in_folder_is_named_without_blocking() {
    let dir = scratch("fifo_folder");
    write_png(&dir.join("frame_a.png"), 1);
    let fifo = dir.join("frame_b.png");
    make_fifo(&fifo);
    let err = load_within_timeout(dir).unwrap_err();
    assert!(
        matches!(&err, LoadError::NotPng(p) if *p == fifo),
        "{err:?}"
    );
}

#[test]
fn fifo_input_is_named_as_not_png() {
    let dir = scratch("fifo_input");
    let fifo = dir.join("frame.png");
    make_fifo(&fifo);
    let err = load_within_timeout(fifo.clone()).unwrap_err();
    assert!(
        matches!(&err, LoadError::NotPng(p) if *p == fifo),
        "{err:?}"
    );
}
