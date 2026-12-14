#![allow(dead_code)]

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

pub const WIDTH: u32 = 4;
pub const HEIGHT: u32 = 3;

pub fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("e2e_image_publisher")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

pub fn pixels(seed: u8) -> Vec<u8> {
    (0..WIDTH * HEIGHT * 3)
        .map(|i| (i as u8).wrapping_mul(7).wrapping_add(seed))
        .collect()
}

pub fn write_png(path: &Path, seed: u8) -> Vec<u8> {
    let data = pixels(seed);
    write_png_as(path, png::ColorType::Rgb, png::BitDepth::Eight, &data);
    data
}

pub fn write_png_as(path: &Path, color: png::ColorType, depth: png::BitDepth, data: &[u8]) {
    let file = BufWriter::new(File::create(path).unwrap());
    let mut encoder = png::Encoder::new(file, WIDTH, HEIGHT);
    encoder.set_color(color);
    encoder.set_depth(depth);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(data).unwrap();
    writer.finish().unwrap();
}

pub const CAMERA_INFO_YAML: &str = "\
image_width: 4
image_height: 3
camera_name: synthetic
camera_matrix:
  rows: 3
  cols: 3
  data: [10.0, 0.0, 2.0, 0.0, 11.0, 1.5, 0.0, 0.0, 1.0]
distortion_model: plumb_bob
distortion_coefficients:
  rows: 1
  cols: 5
  data: [0.1, -0.2, 0.01, 0.02, 0.03]
rectification_matrix:
  rows: 3
  cols: 3
  data: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]
projection_matrix:
  rows: 3
  cols: 4
  data: [10.0, 0.0, 2.0, 0.0, 0.0, 11.0, 1.5, 0.0, 0.0, 0.0, 1.0, 0.0]
";

pub fn write_camera_info(path: &Path) {
    fs::write(path, CAMERA_INFO_YAML).unwrap();
}
