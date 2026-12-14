mod common;

use std::collections::HashMap;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use common::*;
use prompt_publisher::prompt_qos;
use prompt_publisher::rclrs::*;
use prompt_publisher::ros_env::vision_interfaces::msg::Prompt;

const BIN: &str = env!("CARGO_BIN_EXE_prompt_publisher");

struct Running(Child);

impl Running {
    fn start(config: &Path) -> Running {
        Running::start_with(config, &[])
    }

    fn start_with(config: &Path, extra: &[&str]) -> Running {
        let child = Command::new(BIN)
            .arg("--config")
            .arg(config)
            .args(extra)
            .stdin(Stdio::null())
            .spawn()
            .expect("spawn prompt_publisher");
        Running(child)
    }

    fn signal(&self, name: &str) {
        let status = Command::new("kill")
            .arg("-s")
            .arg(name)
            .arg(self.0.id().to_string())
            .status()
            .expect("run kill");
        assert!(status.success(), "kill -s {name} failed");
    }

    fn is_running(&mut self) -> bool {
        self.0.try_wait().expect("try_wait").is_none()
    }

    fn wait_exit(&mut self, timeout: Duration) -> Option<ExitStatus> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if let Some(status) = self.0.try_wait().expect("try_wait") {
                return Some(status);
            }
            thread::sleep(Duration::from_millis(50));
        }
        None
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait_for_publishers(node: &Node, topics: &[&str], process: &mut Running) {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        assert!(process.is_running(), "prompt_publisher exited early");
        let ready = topics.iter().all(|t| node.count_publishers(t).unwrap() > 0);
        if ready {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "no publisher appeared on {topics:?}"
        );
        thread::sleep(Duration::from_millis(50));
    }
}

fn spin_until(executor: &mut Executor, deadline: Instant, done: impl Fn() -> bool) {
    while !done() && Instant::now() < deadline {
        for e in executor.spin(SpinOptions::default().timeout(Duration::from_millis(50))) {
            assert!(e.is_timeout() || e.is_take_failed(), "spin: {e:?}");
        }
    }
}

#[test]
fn a_subscriber_created_after_start_receives_every_prompt() {
    let dir = scratch("late_subscriber");
    let a = fixture(&dir, "mark_a", "/pp_late/mark_a", 6, 4, 3);
    let b = fixture(&dir, "mark_b", "/pp_late/mark_b", 3, 5, 8);
    let config = dir.join("prompts.toml");
    write_config(&config, &[entry(&a), entry(&b)]);

    let mut process = Running::start(&config);

    let context = Context::default_from_env().expect("context");
    let mut executor = context.create_basic_executor();
    let node = executor.create_node("pp_late_probe").expect("node");
    wait_for_publishers(&node, &[&a.topic, &b.topic], &mut process);

    for topic in [&a.topic, &b.topic] {
        let infos = node.get_publishers_info_by_topic(topic).unwrap();
        assert!(
            infos.iter().any(|i| {
                matches!(i.qos_profile.reliability, QoSReliabilityPolicy::Reliable)
                    && matches!(
                        i.qos_profile.durability,
                        QoSDurabilityPolicy::TransientLocal
                    )
            }),
            "{topic}: publisher is not reliable + transient local"
        );
    }

    thread::sleep(Duration::from_millis(500));

    let received: Arc<Mutex<HashMap<String, Prompt>>> = Arc::new(Mutex::new(HashMap::new()));
    let mut subscriptions = Vec::new();
    for topic in [&a.topic, &b.topic] {
        let sink = received.clone();
        let key = topic.clone();
        subscriptions.push(
            node.create_subscription(topic.as_str().qos(prompt_qos()), move |msg: Prompt| {
                sink.lock().unwrap().entry(key.clone()).or_insert(msg);
            })
            .expect("subscription"),
        );
    }

    let deadline = Instant::now() + Duration::from_secs(10);
    spin_until(&mut executor, deadline, || {
        received.lock().unwrap().len() == 2
    });

    let got = received.lock().unwrap();
    for want in [&a, &b] {
        let msg = got
            .get(&want.topic)
            .unwrap_or_else(|| panic!("no Prompt on {}", want.topic));
        assert_eq!(msg.name, want.name);
        assert!(
            msg.stamp.sec != 0 || msg.stamp.nanosec != 0,
            "{}: stamp is zero",
            want.name
        );
        assert_eq!(msg.image.encoding, "rgb8");
        assert_eq!(
            (msg.image.width, msg.image.height),
            (want.width, want.height)
        );
        assert_eq!(msg.image.step, want.width * 3);
        assert_eq!(msg.image.data, want.rgb, "{}: image", want.name);
        assert_eq!(msg.mask.encoding, "mono8");
        assert_eq!((msg.mask.width, msg.mask.height), (want.width, want.height));
        assert_eq!(msg.mask.step, want.width);
        assert_eq!(msg.mask.data, want.mono, "{}: mask", want.name);
    }
    drop(got);
    drop(subscriptions);

    assert!(process.is_running(), "prompt_publisher must keep running");
    process.signal("INT");
    let status = process
        .wait_exit(Duration::from_secs(10))
        .expect("prompt_publisher did not exit after SIGINT");
    assert_eq!(status.code(), Some(0), "{status:?}");
}

#[test]
fn keeps_running_until_sigterm_then_exits_cleanly() {
    let dir = scratch("sigterm");
    let a = fixture(&dir, "mark_a", "/pp_term/mark_a", 4, 4, 5);
    let config = dir.join("prompts.toml");
    write_config(&config, &[entry(&a)]);

    let mut process = Running::start(&config);
    let context = Context::default_from_env().expect("context");
    let executor = context.create_basic_executor();
    let node = executor.create_node("pp_term_probe").expect("node");
    wait_for_publishers(&node, &[&a.topic], &mut process);

    thread::sleep(Duration::from_secs(2));
    assert!(process.is_running(), "prompt_publisher must keep running");

    process.signal("TERM");
    let status = process
        .wait_exit(Duration::from_secs(10))
        .expect("prompt_publisher did not exit after SIGTERM");
    assert_eq!(status.code(), Some(0), "{status:?}");
}

#[test]
fn an_invalid_config_exits_non_zero_naming_the_problem() {
    let dir = scratch("invalid_config");
    let absent = dir.join("absent.toml");
    let output = Command::new(BIN)
        .arg("--config")
        .arg(&absent)
        .stdin(Stdio::null())
        .output()
        .expect("run prompt_publisher");
    assert!(!output.status.success(), "{:?}", output.status);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(&absent.display().to_string()),
        "stderr: {stderr}"
    );
}

#[test]
fn stamp_uses_the_system_clock_even_with_use_sim_time() {
    let dir = scratch("system_clock");
    let a = fixture(&dir, "mark_a", "/pp_clock/mark_a", 2, 2, 4);
    let config = dir.join("prompts.toml");
    write_config(&config, &[entry(&a)]);

    let before = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let mut process = Running::start_with(&config, &["--ros-args", "-p", "use_sim_time:=true"]);
    let context = Context::default_from_env().expect("context");
    let mut executor = context.create_basic_executor();
    let node = executor.create_node("pp_clock_probe").expect("node");
    wait_for_publishers(&node, &[&a.topic], &mut process);

    let received: Arc<Mutex<Option<Prompt>>> = Arc::new(Mutex::new(None));
    let sink = received.clone();
    let _subscription = node
        .create_subscription(a.topic.as_str().qos(prompt_qos()), move |msg: Prompt| {
            *sink.lock().unwrap() = Some(msg);
        })
        .expect("subscription");
    let deadline = Instant::now() + Duration::from_secs(10);
    spin_until(&mut executor, deadline, || {
        received.lock().unwrap().is_some()
    });
    let after = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();

    let msg = received.lock().unwrap().take().expect("no Prompt received");
    let stamp = Duration::new(msg.stamp.sec as u64, msg.stamp.nanosec);
    assert!(
        before <= stamp && stamp <= after,
        "stamp {stamp:?} is not between {before:?} and {after:?}"
    );
}
