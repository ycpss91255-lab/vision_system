use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

pub use rclrs;
pub use ros_env;

use rclrs::{Clock, IntoPrimitiveOptions, Node, Publisher, QoSProfile, RclrsError};
use ros_env::builtin_interfaces::msg::Time;
use ros_env::sensor_msgs::msg::Image;
use ros_env::vision_interfaces::msg::Prompt;
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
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
    File {
        path: PathBuf,
        message: String,
    },
    Config {
        path: PathBuf,
        source: Box<ConfigError>,
    },
    Parse {
        message: String,
    },
    Empty,
    DuplicateName {
        name: String,
    },
    InvalidTopic {
        name: String,
        topic: String,
    },
    SharedTopic {
        first: String,
        second: String,
        topic: String,
    },
    SizeMismatch {
        name: String,
    },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::File { path, message } => write!(f, "{}: {message}", path.display()),
            ConfigError::Config { path, source } => write!(f, "{}: {source}", path.display()),
            ConfigError::Parse { message } => write!(f, "invalid config: {message}"),
            ConfigError::Empty => write!(f, "config has no [[prompt]] entry"),
            ConfigError::DuplicateName { name } => write!(f, "duplicate prompt name {name:?}"),
            ConfigError::InvalidTopic { name, topic } => {
                write!(f, "prompt {name:?}: invalid topic {topic:?}")
            }
            ConfigError::SharedTopic {
                first,
                second,
                topic,
            } => write!(f, "prompts {first:?} and {second:?} share topic {topic:?}"),
            ConfigError::SizeMismatch { name } => {
                write!(f, "prompt {name:?}: image and mask sizes differ")
            }
        }
    }
}

impl std::error::Error for ConfigError {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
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
    let mut topics = HashMap::new();
    for spec in &file.prompt {
        if !seen.insert(spec.name.as_str()) {
            return Err(ConfigError::DuplicateName {
                name: spec.name.clone(),
            });
        }
        if !is_valid_topic(&spec.topic) {
            return Err(ConfigError::InvalidTopic {
                name: spec.name.clone(),
                topic: spec.topic.clone(),
            });
        }
        if let Some(first) = topics.insert(spec.topic.as_str(), spec.name.as_str()) {
            return Err(ConfigError::SharedTopic {
                first: first.to_string(),
                second: spec.name.clone(),
                topic: spec.topic.clone(),
            });
        }
    }
    Ok(file.prompt)
}

fn is_valid_topic(topic: &str) -> bool {
    let rest = match topic.strip_prefix('~') {
        Some("") => return true,
        Some(rest) => match rest.strip_prefix('/') {
            Some(rest) => rest,
            None => return false,
        },
        None => topic.strip_prefix('/').unwrap_or(topic),
    };
    rest.split('/').all(|token| {
        token
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && token.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

struct Pixels {
    width: u32,
    height: u32,
    channels: usize,
    data: Vec<u8>,
}

fn decode(path: &Path) -> Result<Pixels, ConfigError> {
    let file_error = |message: String| ConfigError::File {
        path: path.to_path_buf(),
        message,
    };
    let file = File::open(path).map_err(|e| file_error(e.to_string()))?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(|e| file_error(e.to_string()))?;
    let (color, depth) = reader.output_color_type();
    if depth != png::BitDepth::Eight {
        return Err(file_error(format!(
            "unsupported bit depth {depth:?}, expected 8"
        )));
    }
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| file_error("image too large".into()))?;
    let mut data = vec![0; size];
    let info = reader
        .next_frame(&mut data)
        .map_err(|e| file_error(e.to_string()))?;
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

fn image_msg(p: &Pixels, encoding: &str, channels: u32, data: Vec<u8>) -> Image {
    Image {
        width: p.width,
        height: p.height,
        encoding: encoding.into(),
        step: p.width * channels,
        data,
        ..Default::default()
    }
}

fn load_prompt(spec: PromptSpec, base: &Path) -> Result<LoadedPrompt, ConfigError> {
    let image = decode(&base.join(&spec.image))?;
    let mask = decode(&base.join(&spec.mask))?;
    if (image.width, image.height) != (mask.width, mask.height) {
        return Err(ConfigError::SizeMismatch { name: spec.name });
    }
    let prompt = Prompt {
        name: spec.name,
        image: image_msg(&image, "rgb8", 3, to_rgb(&image)),
        mask: image_msg(&mask, "mono8", 1, to_mono(&mask)),
        ..Default::default()
    };
    Ok(LoadedPrompt {
        topic: spec.topic,
        prompt,
    })
}

pub fn load(config: &Path) -> Result<Vec<LoadedPrompt>, ConfigError> {
    let text = std::fs::read_to_string(config).map_err(|e| ConfigError::File {
        path: config.to_path_buf(),
        message: e.to_string(),
    })?;
    let base = config.parent().unwrap_or(Path::new(""));
    parse_config(&text)
        .map_err(|e| ConfigError::Config {
            path: config.to_path_buf(),
            source: Box::new(e),
        })?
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

#[derive(Debug)]
pub enum PublishError {
    Ros(RclrsError),
    Stamp { name: String, nsec: i64 },
}

impl fmt::Display for PublishError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PublishError::Ros(e) => write!(f, "{e}"),
            PublishError::Stamp { name, nsec } => {
                write!(
                    f,
                    "prompt {name:?}: time {nsec} ns does not fit a ROS stamp"
                )
            }
        }
    }
}

impl std::error::Error for PublishError {}

impl From<RclrsError> for PublishError {
    fn from(e: RclrsError) -> Self {
        PublishError::Ros(e)
    }
}

pub fn stamp(name: &str, nsec: i64) -> Result<Time, PublishError> {
    let error = || PublishError::Stamp {
        name: name.to_string(),
        nsec,
    };
    Ok(Time {
        sec: (nsec / 1_000_000_000).try_into().map_err(|_| error())?,
        nanosec: (nsec % 1_000_000_000).try_into().map_err(|_| error())?,
    })
}

pub fn publish_all(
    node: &Node,
    prompts: Vec<LoadedPrompt>,
) -> Result<Vec<Publisher<Prompt>>, PublishError> {
    let clock = Clock::system();
    let mut publishers = Vec::with_capacity(prompts.len());
    for LoadedPrompt { topic, mut prompt } in prompts {
        let publisher = node.create_publisher::<Prompt>(topic.as_str().qos(prompt_qos()))?;
        prompt.stamp = stamp(&prompt.name, clock.now().nsec)?;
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
