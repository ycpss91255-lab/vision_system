use std::collections::HashSet;
use std::fmt;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

pub use rclrs;
pub use ros_env;

use rclrs::{IntoPrimitiveOptions, Node, Publisher, QoSProfile, RclrsError};
use ros_env::sensor_msgs::msg::Image;
use ros_env::vision_interfaces::msg::Prompt;
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PromptSpec {
    pub name: String,
    pub image: PathBuf,
    pub mask: PathBuf,
    pub topic: String,
}

#[derive(Debug, Clone)]
pub struct LoadedPrompt {
    pub topic: String,
    pub prompt: Prompt,
}

#[derive(Debug)]
pub enum ConfigError {
    Read { path: PathBuf, message: String },
    Parse { message: String },
    Empty,
    DuplicateName { name: String },
    Png { path: PathBuf, message: String },
    SizeMismatch { name: String },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Read { path, message } => write!(f, "{}: {message}", path.display()),
            ConfigError::Parse { message } => write!(f, "invalid config: {message}"),
            ConfigError::Empty => write!(f, "config has no [[prompt]] entry"),
            ConfigError::DuplicateName { name } => write!(f, "duplicate prompt name {name:?}"),
            ConfigError::Png { path, message } => write!(f, "{}: {message}", path.display()),
            ConfigError::SizeMismatch { name } => {
                write!(f, "prompt {name:?}: image and mask sizes differ")
            }
        }
    }
}

impl std::error::Error for ConfigError {}

#[derive(Deserialize)]
struct ConfigFile {
    #[serde(default)]
    prompt: Vec<PromptSpec>,
}

pub fn parse_config(text: &str) -> Result<Vec<PromptSpec>, ConfigError> {
    let file: ConfigFile = toml::from_str(text).map_err(|e| ConfigError::Parse {
        message: e.to_string(),
    })?;
    if file.prompt.is_empty() {
        return Err(ConfigError::Empty);
    }
    let mut seen = HashSet::new();
    for spec in &file.prompt {
        if !seen.insert(spec.name.as_str()) {
            return Err(ConfigError::DuplicateName {
                name: spec.name.clone(),
            });
        }
    }
    Ok(file.prompt)
}

struct Pixels {
    width: u32,
    height: u32,
    channels: usize,
    data: Vec<u8>,
}

fn decode(path: &Path) -> Result<Pixels, ConfigError> {
    let png_error = |message: String| ConfigError::Png {
        path: path.to_path_buf(),
        message,
    };
    let file = File::open(path).map_err(|e| png_error(e.to_string()))?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(|e| png_error(e.to_string()))?;
    let (color, depth) = reader.output_color_type();
    if depth != png::BitDepth::Eight {
        return Err(png_error(format!(
            "unsupported bit depth {depth:?}, expected 8"
        )));
    }
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| png_error("image too large".into()))?;
    let mut data = vec![0; size];
    let info = reader
        .next_frame(&mut data)
        .map_err(|e| png_error(e.to_string()))?;
    data.truncate(info.buffer_size());
    Ok(Pixels {
        width: info.width,
        height: info.height,
        channels: color.samples(),
        data,
    })
}

fn to_rgb(p: &Pixels) -> Vec<u8> {
    p.data
        .chunks_exact(p.channels)
        .flat_map(|px| {
            if p.channels < 3 {
                [px[0], px[0], px[0]]
            } else {
                [px[0], px[1], px[2]]
            }
        })
        .collect()
}

fn to_mono(p: &Pixels) -> Vec<u8> {
    p.data
        .chunks_exact(p.channels)
        .map(|px| if px[0] >= 128 { 255 } else { 0 })
        .collect()
}

fn load_prompt(spec: PromptSpec, base: &Path) -> Result<LoadedPrompt, ConfigError> {
    let image = decode(&base.join(&spec.image))?;
    let mask = decode(&base.join(&spec.mask))?;
    if (image.width, image.height) != (mask.width, mask.height) {
        return Err(ConfigError::SizeMismatch { name: spec.name });
    }
    let prompt = Prompt {
        name: spec.name,
        image: Image {
            width: image.width,
            height: image.height,
            encoding: "rgb8".into(),
            step: image.width * 3,
            data: to_rgb(&image),
            ..Default::default()
        },
        mask: Image {
            width: mask.width,
            height: mask.height,
            encoding: "mono8".into(),
            step: mask.width,
            data: to_mono(&mask),
            ..Default::default()
        },
        ..Default::default()
    };
    Ok(LoadedPrompt {
        topic: spec.topic,
        prompt,
    })
}

pub fn load(config: &Path) -> Result<Vec<LoadedPrompt>, ConfigError> {
    let text = std::fs::read_to_string(config).map_err(|e| ConfigError::Read {
        path: config.to_path_buf(),
        message: e.to_string(),
    })?;
    let base = config.parent().unwrap_or(Path::new(""));
    parse_config(&text)?
        .into_iter()
        .map(|spec| load_prompt(spec, base))
        .collect()
}

pub fn prompt_qos() -> QoSProfile {
    QoSProfile::topics_default()
        .reliable()
        .transient_local()
        .keep_last(1)
}

pub fn publish_all(
    node: &Node,
    prompts: Vec<LoadedPrompt>,
) -> Result<Vec<Publisher<Prompt>>, RclrsError> {
    let mut publishers = Vec::with_capacity(prompts.len());
    for LoadedPrompt { topic, mut prompt } in prompts {
        let publisher = node.create_publisher::<Prompt>(topic.as_str().qos(prompt_qos()))?;
        let (sec, nanosec) = node.get_clock().now().to_sec_nanosec().unwrap_or_default();
        prompt.stamp.sec = sec;
        prompt.stamp.nanosec = nanosec;
        publisher.publish(prompt)?;
        publishers.push(publisher);
    }
    Ok(publishers)
}

pub mod cli {
    use std::path::PathBuf;

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Args {
        pub config: PathBuf,
    }

    pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Args, String> {
        let mut config = None;
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--ros-args" => break,
                "--config" => {
                    config = Some(PathBuf::from(args.next().ok_or("--config needs a value")?))
                }
                other => return Err(format!("unknown option {other}")),
            }
        }
        Ok(Args {
            config: config.ok_or("missing required option --config")?,
        })
    }
}
