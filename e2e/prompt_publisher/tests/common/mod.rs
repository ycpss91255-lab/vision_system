#![allow(dead_code)]

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};

pub fn scratch(test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("prompt_publisher")
        .join(test);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

pub fn write_png(
    path: &Path,
    width: u32,
    height: u32,
    color: png::ColorType,
    depth: png::BitDepth,
    data: &[u8],
) {
    let file = File::create(path).unwrap();
    let mut encoder = png::Encoder::new(BufWriter::new(file), width, height);
    encoder.set_color(color);
    encoder.set_depth(depth);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(data).unwrap();
}

pub fn rgb_pixels(width: u32, height: u32, seed: u8) -> Vec<u8> {
    (0..width * height * 3)
        .map(|i| (i as u8).wrapping_mul(7).wrapping_add(seed))
        .collect()
}

pub fn mask_pixels(width: u32, height: u32) -> Vec<u8> {
    (0..width * height)
        .map(|i| if (i % width) < width / 2 { 255 } else { 0 })
        .collect()
}

pub fn write_rgb(path: &Path, width: u32, height: u32, data: &[u8]) {
    write_png(
        path,
        width,
        height,
        png::ColorType::Rgb,
        png::BitDepth::Eight,
        data,
    );
}

pub fn write_gray(path: &Path, width: u32, height: u32, data: &[u8]) {
    write_png(
        path,
        width,
        height,
        png::ColorType::Grayscale,
        png::BitDepth::Eight,
        data,
    );
}

pub fn write_binary(path: &Path, width: u32, height: u32, mask: &[u8]) {
    let row_bytes = width.div_ceil(8) as usize;
    let mut packed = vec![0u8; row_bytes * height as usize];
    for y in 0..height as usize {
        for x in 0..width as usize {
            if mask[y * width as usize + x] != 0 {
                packed[y * row_bytes + x / 8] |= 0x80 >> (x % 8);
            }
        }
    }
    write_png(
        path,
        width,
        height,
        png::ColorType::Grayscale,
        png::BitDepth::One,
        &packed,
    );
}

pub struct Entry<'a> {
    pub name: &'a str,
    pub image: &'a Path,
    pub mask: &'a Path,
    pub topic: &'a str,
}

pub fn write_config(path: &Path, entries: &[Entry]) {
    let mut text = String::new();
    for e in entries {
        text.push_str(&format!(
            "[[prompt]]\nname = {:?}\nimage = {:?}\nmask = {:?}\ntopic = {:?}\n\n",
            e.name,
            e.image.display().to_string(),
            e.mask.display().to_string(),
            e.topic
        ));
    }
    fs::write(path, text).unwrap();
}

pub struct Fixture {
    pub name: String,
    pub topic: String,
    pub width: u32,
    pub height: u32,
    pub image: PathBuf,
    pub mask: PathBuf,
    pub rgb: Vec<u8>,
    pub mono: Vec<u8>,
}

pub fn fixture(dir: &Path, name: &str, topic: &str, width: u32, height: u32, seed: u8) -> Fixture {
    let rgb = rgb_pixels(width, height, seed);
    let mono = mask_pixels(width, height);
    let image = dir.join(format!("{name}_image.png"));
    let mask = dir.join(format!("{name}_mask.png"));
    write_rgb(&image, width, height, &rgb);
    write_gray(&mask, width, height, &mono);
    Fixture {
        name: name.into(),
        topic: topic.into(),
        width,
        height,
        image,
        mask,
        rgb,
        mono,
    }
}

pub fn entry(f: &Fixture) -> Entry<'_> {
    Entry {
        name: &f.name,
        image: &f.image,
        mask: &f.mask,
        topic: &f.topic,
    }
}
