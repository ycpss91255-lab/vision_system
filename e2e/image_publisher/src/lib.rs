use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

pub use rclrs;
pub use ros_env;

use rclrs::{Node, QoSProfile, RclrsError};
use ros_env::sensor_msgs::msg::CameraInfo;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

#[derive(Debug)]
pub enum LoadError {
    NotFound(PathBuf),
    NotPng(PathBuf),
    EmptyDir(PathBuf),
    InvalidCameraInfo { path: PathBuf, reason: String },
}

impl fmt::Display for LoadError {
    fn fmt(&self, _f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl std::error::Error for LoadError {}

#[derive(Debug)]
pub enum RunError {
    Load(LoadError),
    Ros(RclrsError),
}

impl fmt::Display for RunError {
    fn fmt(&self, _f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl std::error::Error for RunError {}

pub fn load_frames(_path: &Path) -> Result<Vec<Frame>, LoadError> {
    todo!()
}

pub fn load_camera_info(_path: &Path) -> Result<CameraInfo, LoadError> {
    todo!()
}

pub fn qos() -> QoSProfile {
    todo!()
}

pub fn run(_node: &Node, _args: &cli::Args, _stop: &AtomicBool) -> Result<(), RunError> {
    todo!()
}

pub mod cli {
    use std::path::PathBuf;

    #[derive(Debug, Clone, PartialEq)]
    pub struct Args {
        pub input: PathBuf,
        pub topic: String,
        pub rate_hz: f64,
        pub frame_id: String,
        pub camera_info: Option<PathBuf>,
        pub camera_info_topic: Option<String>,
    }

    pub fn parse<I: IntoIterator<Item = String>>(_args: I) -> Result<Args, String> {
        todo!()
    }
}
