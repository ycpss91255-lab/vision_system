use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use rclrs::*;
use ros_env::pipeline_scheduler_msgs::msg::{StepCommand, StepStatus};
use ros_env::vision_interfaces::msg::MarkOffsetResult;

const STATUS: &str = "/probe/pipeline_scheduler/step_status";
const OUTPUT: &str = "/probe/demo/offset/mark_offset";
const PROBE: &str = "discovery";
const ONCE: u8 = 1;
const STOP: u8 = 3;
const STARTED: u8 = 1;
const DONE: u8 = 2;
const FAILED: u8 = 3;

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start() -> Running {
    let config = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("stand_in.toml");
    std::fs::write(
        &config,
        r#"
[mark_offset]
topic = "/probe/demo/offset/mark_offset"
status = 0
reason = "synthetic"

[[mark_offset.marks]]
prompt_name = "probe_mark"
dx = 0.125
dy = -0.375
dz = 0.0625
"#,
    )
    .unwrap();
    let Some(binary) = option_env!("CARGO_BIN_EXE_e2e_stand_in") else {
        panic!("missing e2e_stand_in binary target");
    };
    Running(
        Command::new(binary)
            .arg("--config")
            .arg(config)
            .args([
                "--ros-args",
                "-p",
                "scheduler.node:=/probe/pipeline_scheduler",
                "-p",
                "scheduler.step:=offset",
                "-p",
                "scheduler.wiring.enabled:=false",
                "-p",
                "scheduler.input_buffer:=1",
            ])
            .spawn()
            .expect("spawn e2e_stand_in"),
    )
}

fn spin(executor: &mut Executor) {
    for e in executor.spin(SpinOptions::default().timeout(Duration::from_millis(50))) {
        assert!(e.is_timeout() || e.is_take_failed(), "spin: {e:?}");
    }
}

#[test]
fn only_a_matching_once_publishes_the_configured_result_and_completes() {
    let context = Context::default_from_env().unwrap();
    let mut executor = context.create_basic_executor();
    let node = executor.create_node("stand_in_probe").unwrap();
    let qos = QoSProfile::topics_default().reliable().volatile();
    let commands = node
        .create_publisher::<StepCommand>(
            "/probe/pipeline_scheduler/step_command".qos(qos.keep_last(10)),
        )
        .unwrap();
    let mut process = start();
    let deadline = Instant::now() + Duration::from_secs(15);
    while commands.get_subscription_count().unwrap() == 0
        || node.count_publishers(STATUS).unwrap() == 0
        || node.count_publishers(OUTPUT).unwrap() == 0
    {
        assert!(process.0.try_wait().unwrap().is_none(), "early exit");
        assert!(Instant::now() < deadline, "missing stand-in endpoints");
        spin(&mut executor);
    }

    let (status_tx, status_rx) = mpsc::channel();
    let (result_tx, result_rx) = mpsc::channel();
    let (subscriptions_tx, subscriptions_rx) = mpsc::channel();
    let subscriber = node.clone();
    let _delayed_subscribe = node
        .create_timer_oneshot(Duration::from_millis(250), move || {
            let statuses = subscriber
                .create_subscription(STATUS.qos(qos.keep_last(100)), move |msg: StepStatus| {
                    status_tx.send(msg).unwrap()
                })
                .unwrap();
            let results = subscriber
                .create_subscription(OUTPUT, move |msg: MarkOffsetResult| {
                    result_tx.send(msg).unwrap()
                })
                .unwrap();
            subscriptions_tx.send((statuses, results)).unwrap();
        })
        .unwrap();

    let send = |request_id: &str, step: &str, mode| {
        commands
            .publish(StepCommand {
                request_id: request_id.into(),
                step: step.into(),
                mode,
                timeout_ms: 5000,
                ..Default::default()
            })
            .unwrap();
    };
    let mut status_ready = false;
    let mut result_ready = false;
    while !status_ready || !result_ready {
        assert!(process.0.try_wait().unwrap().is_none(), "early exit");
        assert!(
            Instant::now() < deadline,
            "discovery timed out: status={status_ready}, result={result_ready}"
        );
        send(PROBE, "offset", ONCE);
        spin(&mut executor);
        status_ready |= status_rx.try_iter().any(|s| s.request_id == PROBE);
        result_ready |= result_rx.try_iter().any(|r| r.header.request_id == PROBE);
    }

    for (request_id, step, mode) in [
        ("ignored", "other", ONCE),
        ("invalid", "offset", 0),
        ("stopped", "offset", STOP),
        ("req-a", "offset", ONCE),
        ("req-b", "offset", ONCE),
    ] {
        send(request_id, step, mode);
    }

    let mut statuses = Vec::new();
    let mut results = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline && (statuses.len() < 5 || results.len() < 2) {
        spin(&mut executor);
        statuses.extend(status_rx.try_iter().filter(|s| s.request_id != PROBE));
        results.extend(
            result_rx
                .try_iter()
                .filter(|r| r.header.request_id != PROBE),
        );
    }

    let _subscriptions = subscriptions_rx
        .try_recv()
        .expect("missing probe subscriptions");
    assert_eq!(statuses.len(), 5, "{statuses:?}");
    assert_eq!(statuses[0].request_id, "invalid");
    assert_eq!(statuses[0].state, FAILED);
    assert_eq!(statuses[0].detail, "invalid mode 0");
    assert_eq!(statuses[0].duration_ms, 0);
    for status in &statuses {
        assert_eq!(status.step, "offset");
        assert!(status.stamp.sec > 0);
        assert!(status.stamp.nanosec < 1_000_000_000);
    }
    assert_eq!(results.len(), 2, "{results:?}");
    for id in ["req-a", "req-b"] {
        let reports: Vec<_> = statuses.iter().filter(|s| s.request_id == id).collect();
        assert_eq!(reports.len(), 2, "{statuses:?}");
        assert_eq!(reports[0].state, STARTED);
        assert_eq!(reports[0].duration_ms, 0);
        assert_eq!(reports[1].state, DONE);

        let result = results.iter().find(|r| r.header.request_id == id).unwrap();
        assert_eq!(result.status, 0);
        assert_eq!(result.reason, "synthetic");
        assert_eq!(result.marks.len(), 1);
        let mark = &result.marks[0];
        assert_eq!(mark.prompt_name, "probe_mark");
        assert_eq!((mark.dx, mark.dy, mark.dz), (0.125, -0.375, 0.0625));
    }
}
