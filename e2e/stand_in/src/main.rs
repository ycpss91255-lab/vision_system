use std::sync::Arc;
use std::time::Instant;

use rclrs::*;
use ros_env::builtin_interfaces::msg::Time;
use ros_env::pipeline_scheduler_msgs::msg::{StepCommand, StepStatus};
use ros_env::vision_interfaces::msg::{MarkOffset, MarkOffsetResult};
use serde::Deserialize;

#[derive(Deserialize)]
struct Config {
    mark_offset: Output,
}

#[derive(Deserialize)]
struct Output {
    topic: String,
    status: u8,
    reason: String,
    marks: Vec<Mark>,
}

#[derive(Deserialize)]
struct Mark {
    prompt_name: String,
    dx: f64,
    dy: f64,
    dz: f64,
}

fn stamp(node: &Node) -> Time {
    let ns = node.get_clock().now().nsec;
    Time {
        sec: ns.div_euclid(1_000_000_000) as i32,
        nanosec: ns.rem_euclid(1_000_000_000) as u32,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("--config") {
        return Err("expected --config <file>".into());
    }
    let path = args.next().ok_or("missing config path")?;
    let config: Config = toml::from_str(&std::fs::read_to_string(path)?)?;
    let output = config.mark_offset;
    let context = Context::default_from_env()?;
    let mut executor = context.create_basic_executor();
    let node = executor.create_node("e2e_stand_in".arguments(args))?;
    let scheduler = node
        .declare_parameter::<Arc<str>>("scheduler.node")
        .mandatory()?
        .get();
    let step = node
        .declare_parameter::<Arc<str>>("scheduler.step")
        .mandatory()?
        .get();
    if !scheduler.starts_with('/') || scheduler.ends_with('/') || step.is_empty() {
        return Err("invalid scheduler.node or scheduler.step".into());
    }
    let qos = QoSProfile::topics_default().reliable().volatile();
    let statuses = node.create_publisher::<StepStatus>(
        format!("{scheduler}/step_status").qos(qos.keep_last(100)),
    )?;
    let results = node.create_publisher::<MarkOffsetResult>(output.topic.as_str())?;
    let result = MarkOffsetResult {
        status: output.status,
        reason: output.reason,
        marks: output
            .marks
            .into_iter()
            .map(|mark| MarkOffset {
                prompt_name: mark.prompt_name,
                dx: mark.dx,
                dy: mark.dy,
                dz: mark.dz,
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let clock_node = node.clone();
    let _commands = node.create_subscription(
        format!("{scheduler}/step_command").qos(qos.keep_last(10)),
        move |cmd: StepCommand| {
            if cmd.step != step.as_ref() || cmd.mode == StepCommand::STOP {
                return;
            }
            let report = |state, detail, duration_ms| {
                statuses
                    .publish(StepStatus {
                        request_id: cmd.request_id.clone(),
                        step: cmd.step.clone(),
                        state,
                        detail,
                        duration_ms,
                        stamp: stamp(&clock_node),
                    })
                    .expect("publish step status")
            };
            if cmd.mode != StepCommand::ONCE {
                report(StepStatus::FAILED, format!("invalid mode {}", cmd.mode), 0);
                return;
            }
            let start = Instant::now();
            report(StepStatus::STARTED, String::new(), 0);
            let mut msg = result.clone();
            msg.header.request_id = cmd.request_id.clone();
            msg.header.stamp = stamp(&clock_node);
            let published = results.publish(msg);
            let elapsed = start.elapsed().as_millis() as u32;
            match published {
                Ok(()) => report(StepStatus::DONE, String::new(), elapsed),
                Err(e) => report(StepStatus::FAILED, e.to_string(), elapsed),
            }
        },
    )?;
    executor.spin(SpinOptions::default()).first_error()?;
    Ok(())
}
