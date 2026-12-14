use std::fmt;
use std::path::{Path, PathBuf};

pub use rclrs;
pub use ros_env;

use rclrs::{Node, Publisher, QoSProfile, RclrsError};
use ros_env::vision_interfaces::msg::Prompt;

#[derive(Debug, Clone, PartialEq, Eq)]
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
    DuplicateName { name: String },
    Png { path: PathBuf, message: String },
    MaskChannels { path: PathBuf },
    SizeMismatch { name: String },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, _f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl std::error::Error for ConfigError {}

pub fn parse_config(_text: &str) -> Result<Vec<PromptSpec>, ConfigError> {
    todo!()
}

pub fn load(_config: &Path) -> Result<Vec<LoadedPrompt>, ConfigError> {
    todo!()
}

pub fn prompt_qos() -> QoSProfile {
    todo!()
}

pub fn publish_all(
    _node: &Node,
    _prompts: Vec<LoadedPrompt>,
) -> Result<Vec<Publisher<Prompt>>, RclrsError> {
    todo!()
}

pub mod cli {
    use std::path::PathBuf;

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Args {
        pub config: PathBuf,
    }

    pub fn parse<I: IntoIterator<Item = String>>(_args: I) -> Result<Args, String> {
        todo!()
    }
}
