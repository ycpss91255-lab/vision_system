use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

pub use rclrs;
pub use ros_env;

use rclrs::{IntoPrimitiveOptions, Node, QoSProfile, RclrsError};
use ros_env::builtin_interfaces::msg::Time;
use ros_env::sensor_msgs::msg::{CameraInfo, Image};
use ros_env::std_msgs::msg::Header;
use yaml_rust2::{Yaml, YamlLoader};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl Frame {
    fn to_image(&self, header: Header) -> Image {
        Image {
            header,
            height: self.height,
            width: self.width,
            encoding: "rgb8".into(),
            is_bigendian: 0,
            step: self.width * 3,
            data: self.data.clone(),
        }
    }
}

#[derive(Debug)]
pub enum LoadError {
    NotFound(PathBuf),
    NotPng(PathBuf),
    EmptyDir(PathBuf),
    InvalidCameraInfo { path: PathBuf, reason: String },
    Io { path: PathBuf, source: io::Error },
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::NotFound(p) => write!(f, "{}: not found", p.display()),
            LoadError::NotPng(p) => write!(f, "{}: not an 8-bit PNG", p.display()),
            LoadError::EmptyDir(p) => write!(f, "{}: folder is empty", p.display()),
            LoadError::InvalidCameraInfo { path, reason } => {
                write!(f, "{}: invalid camera_info: {reason}", path.display())
            }
            LoadError::Io { path, source } => write!(f, "{}: {source}", path.display()),
        }
    }
}

impl std::error::Error for LoadError {}

#[derive(Debug)]
pub enum RunError {
    Load(LoadError),
    Ros(RclrsError),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Load(e) => write!(f, "{e}"),
            RunError::Ros(e) => write!(f, "ROS: {e}"),
        }
    }
}

impl std::error::Error for RunError {}

impl From<LoadError> for RunError {
    fn from(e: LoadError) -> Self {
        RunError::Load(e)
    }
}

impl From<RclrsError> for RunError {
    fn from(e: RclrsError) -> Self {
        RunError::Ros(e)
    }
}

fn io_error(path: &Path, source: io::Error) -> LoadError {
    match source.kind() {
        io::ErrorKind::NotFound => LoadError::NotFound(path.to_path_buf()),
        _ => LoadError::Io {
            path: path.to_path_buf(),
            source,
        },
    }
}

pub fn load_frames(path: &Path) -> Result<Vec<Frame>, LoadError> {
    let meta = fs::metadata(path).map_err(|e| io_error(path, e))?;
    if meta.is_dir() {
        let mut files = fs::read_dir(path)
            .map_err(|e| io_error(path, e))?
            .map(|e| e.map(|e| e.path()).map_err(|e| io_error(path, e)))
            .collect::<Result<Vec<PathBuf>, LoadError>>()?;
        if files.is_empty() {
            return Err(LoadError::EmptyDir(path.to_path_buf()));
        }
        files.sort();
        files.iter().map(|p| load_file(p)).collect()
    } else {
        Ok(vec![load_file(path)?])
    }
}

fn load_file(path: &Path) -> Result<Frame, LoadError> {
    let meta = fs::metadata(path).map_err(|e| io_error(path, e))?;
    if meta.is_file() {
        load_png(path)
    } else {
        Err(LoadError::NotPng(path.to_path_buf()))
    }
}

fn load_png(path: &Path) -> Result<Frame, LoadError> {
    let not_png = || LoadError::NotPng(path.to_path_buf());
    let file = File::open(path).map_err(|e| io_error(path, e))?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(|_| not_png())?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|_| not_png())?;
    if info.bit_depth != png::BitDepth::Eight {
        return Err(not_png());
    }
    let buf = &buf[..info.buffer_size()];
    let data = buf
        .chunks(info.color_type.samples())
        .flat_map(|px| {
            if px.len() >= 3 {
                [px[0], px[1], px[2]]
            } else {
                [px[0]; 3]
            }
        })
        .collect();
    Ok(Frame {
        path: path.to_path_buf(),
        width: info.width,
        height: info.height,
        data,
    })
}

pub fn load_camera_info(path: &Path) -> Result<CameraInfo, LoadError> {
    let bytes = fs::read(path).map_err(|e| io_error(path, e))?;
    let invalid = |reason: String| LoadError::InvalidCameraInfo {
        path: path.to_path_buf(),
        reason,
    };
    let text = String::from_utf8(bytes).map_err(|e| invalid(e.to_string()))?;
    parse_camera_info(&text).map_err(invalid)
}

fn parse_camera_info(text: &str) -> Result<CameraInfo, String> {
    let docs = YamlLoader::load_from_str(text).map_err(|e| e.to_string())?;
    let doc = docs.first().ok_or("empty document")?;
    let size = |key: &str| {
        doc[key]
            .as_i64()
            .and_then(|v| u32::try_from(v).ok())
            .ok_or(format!("{key} must be a non-negative integer"))
    };
    let matrix = |key: &str| -> Result<Vec<f64>, String> {
        doc[key]["data"]
            .as_vec()
            .ok_or(format!("{key}.data must be a list"))?
            .iter()
            .map(|v| number(v).ok_or(format!("{key}.data must hold numbers")))
            .collect()
    };
    Ok(CameraInfo {
        width: size("image_width")?,
        height: size("image_height")?,
        distortion_model: doc["distortion_model"]
            .as_str()
            .ok_or("distortion_model must be a string")?
            .to_string(),
        d: matrix("distortion_coefficients")?,
        k: array(matrix("camera_matrix")?, "camera_matrix")?,
        r: array(matrix("rectification_matrix")?, "rectification_matrix")?,
        p: array(matrix("projection_matrix")?, "projection_matrix")?,
        ..Default::default()
    })
}

fn number(v: &Yaml) -> Option<f64> {
    v.as_f64().or_else(|| v.as_i64().map(|i| i as f64))
}

fn array<const N: usize>(values: Vec<f64>, key: &str) -> Result<[f64; N], String> {
    let len = values.len();
    values
        .try_into()
        .map_err(|_| format!("{key}.data must hold {N} numbers, found {len}"))
}

pub fn qos() -> QoSProfile {
    QoSProfile::topics_default()
        .best_effort()
        .volatile()
        .keep_last(5)
}

pub fn next_deadline(deadline: Instant, period: Duration, now: Instant) -> Instant {
    let next = deadline + period;
    if next > now {
        next
    } else {
        now + period
    }
}

pub fn run(node: &Node, args: &cli::Args, stop: &AtomicBool) -> Result<(), RunError> {
    let frames = load_frames(&args.input)?;
    let info = args
        .camera_info
        .as_deref()
        .map(load_camera_info)
        .transpose()?;
    let image_pub = node.create_publisher::<Image>(args.topic.as_str().qos(qos()))?;
    let info_pub = match (info, &args.camera_info_topic) {
        (Some(info), Some(topic)) => Some((
            node.create_publisher::<CameraInfo>(topic.as_str().qos(qos()))?,
            info,
        )),
        _ => None,
    };

    let period = Duration::from_secs_f64(1.0 / args.rate_hz);
    let mut next = Instant::now();
    let mut index = 0;
    while !stop.load(Ordering::SeqCst) {
        let now = Instant::now();
        if now < next {
            thread::sleep((next - now).min(Duration::from_millis(10)));
            continue;
        }
        next = next_deadline(next, period, now);
        let header = Header {
            stamp: stamp(node),
            frame_id: args.frame_id.clone(),
        };
        let frame = &frames[index];
        index = (index + 1) % frames.len();
        image_pub.publish(frame.to_image(header.clone()))?;
        if let Some((publisher, info)) = &info_pub {
            publisher.publish(CameraInfo {
                header,
                ..info.clone()
            })?;
        }
    }
    Ok(())
}

fn stamp(node: &Node) -> Time {
    let nsec = node.get_clock().now().nsec;
    Time {
        sec: nsec.div_euclid(1_000_000_000) as i32,
        nanosec: nsec.rem_euclid(1_000_000_000) as u32,
    }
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

    pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Args, String> {
        let mut input = None;
        let mut topic = None;
        let mut rate_hz = None;
        let mut frame_id = None;
        let mut camera_info = None;
        let mut camera_info_topic = None;
        let mut it = args.into_iter();
        while let Some(option) = it.next() {
            if option == "--ros-args" {
                break;
            }
            let slot = match option.as_str() {
                "--input" => &mut input,
                "--topic" => &mut topic,
                "--rate-hz" => &mut rate_hz,
                "--frame-id" => &mut frame_id,
                "--camera-info" => &mut camera_info,
                "--camera-info-topic" => &mut camera_info_topic,
                _ => return Err(format!("unknown option {option}")),
            };
            *slot = Some(it.next().ok_or(format!("{option} needs a value"))?);
        }
        let required = |value: Option<String>, name: &str| value.ok_or(format!("missing {name}"));
        let input = required(input, "--input")?;
        let topic = required(topic, "--topic")?;
        let rate_hz = required(rate_hz, "--rate-hz")?;
        let frame_id = required(frame_id, "--frame-id")?;
        let rate_hz = rate_hz
            .parse::<f64>()
            .ok()
            .filter(|r| r.is_finite() && *r > 0.0)
            .ok_or(format!(
                "--rate-hz must be a positive number, got {rate_hz}"
            ))?;
        if camera_info.is_some() && camera_info_topic.is_none() {
            return Err("--camera-info needs --camera-info-topic".into());
        }
        Ok(Args {
            input: input.into(),
            topic,
            rate_hz,
            frame_id,
            camera_info: camera_info.map(PathBuf::from),
            camera_info_topic,
        })
    }
}
