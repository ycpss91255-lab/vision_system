mod common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use common::{pixels, scratch, write_camera_info, write_png, HEIGHT, WIDTH};
use e2e_image_publisher::cli::Args;
use e2e_image_publisher::rclrs::*;
use e2e_image_publisher::ros_env::builtin_interfaces::msg::Time;
use e2e_image_publisher::ros_env::sensor_msgs::msg::{CameraInfo, Image};
use e2e_image_publisher::{qos, run};

const SEEDS: [u8; 3] = [10, 20, 30];
const WAIT: Duration = Duration::from_secs(15);

fn frames_dir(name: &str) -> PathBuf {
    let dir = scratch(name);
    for (name, seed) in ["frame_a.png", "frame_b.png", "frame_c.png"]
        .into_iter()
        .zip(SEEDS)
    {
        write_png(&dir.join(name), seed);
    }
    dir
}

fn args(prefix: &str, input: &Path, rate_hz: f64) -> Args {
    Args {
        input: input.to_path_buf(),
        topic: format!("/{prefix}/image"),
        rate_hz,
        frame_id: format!("{prefix}_frame"),
        camera_info: None,
        camera_info_topic: None,
    }
}

struct Background {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Drop for Background {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn start(name: &str, args: Args) -> Background {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let name = name.to_string();
    let handle = thread::spawn(move || {
        let context = Context::default_from_env().expect("publisher context");
        let executor = context.create_basic_executor();
        let node = executor.create_node(name.as_str()).expect("publisher node");
        run(&node, &args, &flag).expect("run");
    });
    Background {
        stop,
        handle: Some(handle),
    }
}

fn sub_qos() -> QoSProfile {
    QoSProfile::topics_default()
        .best_effort()
        .volatile()
        .keep_last(100)
}

struct Listener {
    executor: Executor,
    node: Node,
    images: Arc<Mutex<Vec<Image>>>,
    infos: Arc<Mutex<Vec<CameraInfo>>>,
    _image_sub: Subscription<Image>,
    _info_sub: Option<Subscription<CameraInfo>>,
}

impl Listener {
    fn new(name: &str, image_topic: &str, info_topic: Option<&str>) -> Self {
        let context = Context::default_from_env().expect("listener context");
        let executor = context.create_basic_executor();
        let node = executor.create_node(name).expect("listener node");
        let images = Arc::new(Mutex::new(Vec::new()));
        let sink = images.clone();
        let image_sub = node
            .create_subscription(image_topic.qos(sub_qos()), move |msg: Image| {
                sink.lock().unwrap().push(msg)
            })
            .unwrap();
        let infos = Arc::new(Mutex::new(Vec::new()));
        let info_sub = info_topic.map(|topic| {
            let sink = infos.clone();
            node.create_subscription(topic.qos(sub_qos()), move |msg: CameraInfo| {
                sink.lock().unwrap().push(msg)
            })
            .unwrap()
        });
        Listener {
            executor,
            node,
            images,
            infos,
            _image_sub: image_sub,
            _info_sub: info_sub,
        }
    }

    fn spin_until(&mut self, mut done: impl FnMut(&Self) -> bool) -> bool {
        let deadline = Instant::now() + WAIT;
        while Instant::now() < deadline {
            if done(self) {
                return true;
            }
            for e in self
                .executor
                .spin(SpinOptions::default().timeout(Duration::from_millis(20)))
            {
                assert!(e.is_timeout() || e.is_take_failed(), "spin: {e}");
            }
        }
        done(self)
    }

    fn image_count(&self) -> usize {
        self.images.lock().unwrap().len()
    }
}

fn nanos(t: &Time) -> i64 {
    i64::from(t.sec) * 1_000_000_000 + i64::from(t.nanosec)
}

fn frame_index(data: &[u8]) -> usize {
    SEEDS
        .iter()
        .position(|s| pixels(*s) == data)
        .unwrap_or_else(|| panic!("pixels match no synthetic frame"))
}

#[test]
fn qos_is_best_effort_volatile_keep_last_5() {
    let q = qos();
    assert_eq!(q.reliability, QoSReliabilityPolicy::BestEffort);
    assert_eq!(q.durability, QoSDurabilityPolicy::Volatile);
    assert_eq!(q.history, QoSHistoryPolicy::KeepLast { depth: 5 });
}

#[test]
fn publishes_rgb8_frames_cyclically_in_file_name_order() {
    let dir = frames_dir("publish_cycle");
    let args = args("ip_cycle", &dir, 20.0);
    let mut listener = Listener::new("ip_cycle_listener", &args.topic, None);
    let _publisher = start("ip_cycle_publisher", args.clone());

    assert!(
        listener.spin_until(|l| l.image_count() >= 7),
        "received {} images",
        listener.image_count()
    );

    let now = listener.node.get_clock().now().nsec;
    let images = listener.images.lock().unwrap().clone();
    let mut previous: Option<(usize, i64)> = None;
    for image in &images {
        assert_eq!(image.encoding, "rgb8");
        assert_eq!(image.width, WIDTH);
        assert_eq!(image.height, HEIGHT);
        assert_eq!(image.step, WIDTH * 3);
        assert_eq!(image.is_bigendian, 0);
        assert_eq!(image.header.frame_id, args.frame_id);
        let stamp = nanos(&image.header.stamp);
        assert!(stamp > 0, "stamp is zero");
        assert!(
            (now - stamp).abs() < 5_000_000_000,
            "stamp {stamp} far from node clock {now}"
        );
        let index = frame_index(&image.data);
        if let Some((prev_index, prev_stamp)) = previous {
            assert_eq!(index, (prev_index + 1) % SEEDS.len(), "frame order");
            assert!(stamp > prev_stamp, "stamps not increasing");
        }
        previous = Some((index, stamp));
    }
}

#[test]
fn publishes_single_png_repeatedly() {
    let dir = scratch("publish_single");
    let path = dir.join("mark_a.png");
    let data = write_png(&path, 42);
    let args = args("ip_single", &path, 20.0);
    let mut listener = Listener::new("ip_single_listener", &args.topic, None);
    let _publisher = start("ip_single_publisher", args);

    assert!(listener.spin_until(|l| l.image_count() >= 3));
    for image in listener.images.lock().unwrap().iter() {
        assert_eq!(image.data, data);
    }
}

#[test]
fn publishes_at_rate_hz() {
    let dir = frames_dir("publish_rate");
    let args = args("ip_rate", &dir, 10.0);
    let mut listener = Listener::new("ip_rate_listener", &args.topic, None);
    let _publisher = start("ip_rate_publisher", args);

    assert!(listener.spin_until(|l| l.image_count() >= 11));
    let images = listener.images.lock().unwrap();
    let first = nanos(&images[0].header.stamp);
    let last = nanos(&images[10].header.stamp);
    let mean = (last - first) as f64 / 10.0;
    assert!(
        (80_000_000.0..=125_000_000.0).contains(&mean),
        "mean interval {mean} ns, want about 100 ms"
    );
}

#[test]
fn publisher_offers_best_effort_volatile() {
    let dir = frames_dir("publish_qos");
    let args = args("ip_qos", &dir, 20.0);
    let mut listener = Listener::new("ip_qos_listener", &args.topic, None);
    let _publisher = start("ip_qos_publisher", args.clone());

    assert!(listener.spin_until(|l| l.image_count() >= 1));
    let infos = listener
        .node
        .get_publishers_info_by_topic(&args.topic)
        .unwrap();
    assert_eq!(infos.len(), 1, "{infos:?}");
    assert_eq!(
        infos[0].qos_profile.reliability,
        QoSReliabilityPolicy::BestEffort
    );
    assert_eq!(
        infos[0].qos_profile.durability,
        QoSDurabilityPolicy::Volatile
    );
}

#[test]
fn camera_info_shares_image_stamp_and_frame_id() {
    let dir = frames_dir("publish_info");
    let yaml = scratch("publish_info_yaml").join("camera_info.yaml");
    write_camera_info(&yaml);
    let mut args = args("ip_info", &dir, 20.0);
    args.camera_info = Some(yaml);
    args.camera_info_topic = Some("/ip_info/camera_info".into());
    let mut listener = Listener::new(
        "ip_info_listener",
        &args.topic,
        args.camera_info_topic.as_deref(),
    );
    let _publisher = start("ip_info_publisher", args.clone());

    let matched = |l: &Listener| {
        let images = l.images.lock().unwrap();
        let infos = l.infos.lock().unwrap();
        infos
            .iter()
            .filter(|info| {
                images
                    .iter()
                    .any(|image| image.header.stamp == info.header.stamp)
            })
            .count()
    };
    assert!(
        listener.spin_until(|l| matched(l) >= 3),
        "matched {} camera_info stamps",
        matched(&listener)
    );
    for info in listener.infos.lock().unwrap().iter() {
        assert_eq!(info.header.frame_id, args.frame_id);
        assert_eq!(info.width, WIDTH);
        assert_eq!(info.height, HEIGHT);
        assert_eq!(info.k, [10.0, 0.0, 2.0, 0.0, 11.0, 1.5, 0.0, 0.0, 1.0]);
    }
}

#[test]
fn no_camera_info_without_yaml() {
    let dir = frames_dir("publish_no_info");
    let mut args = args("ip_no_info", &dir, 20.0);
    args.camera_info_topic = Some("/ip_no_info/camera_info".into());
    let mut listener = Listener::new(
        "ip_no_info_listener",
        &args.topic,
        args.camera_info_topic.as_deref(),
    );
    let _publisher = start("ip_no_info_publisher", args);

    assert!(listener.spin_until(|l| l.image_count() >= 5));
    assert_eq!(
        listener
            .node
            .count_publishers("/ip_no_info/camera_info")
            .unwrap(),
        0
    );
    assert!(listener.infos.lock().unwrap().is_empty());
}

fn run_once(name: &str, args: &Args) -> String {
    let context = Context::default_from_env().unwrap();
    let executor = context.create_basic_executor();
    let node = executor.create_node(name).unwrap();
    let stop = AtomicBool::new(false);
    run(&node, args, &stop).unwrap_err().to_string()
}

#[test]
fn run_names_missing_input() {
    let dir = scratch("run_missing");
    let absent = dir.join("absent");
    let err = run_once("ip_missing", &args("ip_missing", &absent, 20.0));
    assert!(err.contains(&*absent.to_string_lossy()), "{err}");
}

#[test]
fn run_names_missing_camera_info() {
    let dir = frames_dir("run_missing_info");
    let absent = dir.join("absent.yaml");
    let mut args = args("ip_missing_info", &dir, 20.0);
    args.camera_info = Some(absent.clone());
    args.camera_info_topic = Some("/ip_missing_info/camera_info".into());
    let err = run_once("ip_missing_info", &args);
    assert!(err.contains(&*absent.to_string_lossy()), "{err}");
}
