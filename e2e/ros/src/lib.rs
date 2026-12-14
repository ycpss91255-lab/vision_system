use std::any::Any;
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub use e2e_core;
pub use rclrs;

use e2e_core::{Collected, OutputKind};
use rclrs::rosidl_runtime_rs::Message;
use rclrs::{Executor, IntoPrimitiveOptions, Node, Promise, QoSProfile, RclrsError, SpinOptions};
use ros_env::pipeline_scheduler_msgs::srv::{Run, Run_Request, Run_Response};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Topics(Vec<(OutputKind, String)>);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TopicsError {
    Empty,
    RepeatedOutput(OutputKind),
    RepeatedTopic(String),
}

impl fmt::Display for TopicsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TopicsError::Empty => write!(f, "no output given"),
            TopicsError::RepeatedOutput(kind) => write!(f, "{kind} given more than once"),
            TopicsError::RepeatedTopic(topic) => write!(f, "topic {topic} given more than once"),
        }
    }
}

impl std::error::Error for TopicsError {}

impl Topics {
    pub fn new(outputs: Vec<(OutputKind, String)>) -> Result<Topics, TopicsError> {
        if outputs.is_empty() {
            return Err(TopicsError::Empty);
        }
        for (i, (kind, topic)) in outputs.iter().enumerate() {
            let earlier = &outputs[..i];
            if earlier.iter().any(|(k, _)| k == kind) {
                return Err(TopicsError::RepeatedOutput(*kind));
            }
            if earlier.iter().any(|(_, t)| t == topic) {
                return Err(TopicsError::RepeatedTopic(topic.clone()));
            }
        }
        Ok(Topics(outputs))
    }

    pub fn outputs(&self) -> &[(OutputKind, String)] {
        &self.0
    }

    pub fn kinds(&self) -> Vec<OutputKind> {
        self.0.iter().map(|(k, _)| *k).collect()
    }
}

#[derive(Debug)]
pub enum CollectError {
    Timeout {
        request_id: String,
        missing: Vec<(OutputKind, String)>,
    },
    Ros(rclrs::RclrsError),
}

impl fmt::Display for CollectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CollectError::Timeout {
                request_id,
                missing,
            } => {
                write!(f, "timed out on request {request_id:?}; missing:")?;
                for (kind, topic) in missing {
                    write!(f, " {kind} ({topic})")?;
                }
                Ok(())
            }
            CollectError::Ros(e) => write!(f, "ROS: {e}"),
        }
    }
}

impl std::error::Error for CollectError {}

#[derive(Debug)]
pub enum RunError {
    Unmatched { missing: Vec<(OutputKind, String)> },
    ServiceUnavailable { service: String },
    Rejected { reason: String },
    EmptyRequestId,
    Collect(CollectError),
    Ros(rclrs::RclrsError),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Unmatched { missing } => {
                write!(f, "no publisher matched:")?;
                for (kind, topic) in missing {
                    write!(f, " {kind} ({topic})")?;
                }
                Ok(())
            }
            RunError::ServiceUnavailable { service } => {
                write!(f, "Run service {service} unavailable")
            }
            RunError::Rejected { reason } => write!(f, "Run request rejected: {reason}"),
            RunError::EmptyRequestId => {
                write!(f, "Run request accepted with an empty request_id")
            }
            RunError::Collect(e) => write!(f, "{e}"),
            RunError::Ros(e) => write!(f, "ROS: {e}"),
        }
    }
}

impl std::error::Error for RunError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunTarget {
    pub service: String,
    pub pipeline: String,
}

pub fn run_and_collect(
    executor: &mut Executor,
    node: &Node,
    topics: &Topics,
    target: &RunTarget,
    timeout: Duration,
) -> Result<Collected, RunError> {
    let deadline = Instant::now() + timeout;
    let pending = new_pending(None);
    let _subscriptions = subscribe(node, topics, &pending).map_err(RunError::Ros)?;

    loop {
        let mut unmatched = Vec::new();
        for (kind, topic) in &topics.0 {
            if node.count_publishers(topic).map_err(RunError::Ros)? == 0 {
                unmatched.push((*kind, topic.clone()));
            }
        }
        if unmatched.is_empty() {
            break;
        }
        if !spin_slice(executor, deadline).map_err(RunError::Ros)? {
            return Err(RunError::Unmatched { missing: unmatched });
        }
    }

    let unavailable = || RunError::ServiceUnavailable {
        service: target.service.clone(),
    };
    let client = node
        .create_client::<Run>(target.service.as_str())
        .map_err(RunError::Ros)?;
    while !client.service_is_ready().map_err(RunError::Ros)? {
        if !spin_slice(executor, deadline).map_err(RunError::Ros)? {
            return Err(unavailable());
        }
    }

    let request = Run_Request {
        pipeline: target.pipeline.clone(),
        outputs: topics
            .kinds()
            .iter()
            .map(|k| k.name().to_string())
            .collect(),
        deadline_ms: 0,
        params: Vec::new(),
    };
    let mut promise: Promise<Run_Response> = client.call(request).map_err(RunError::Ros)?;
    let response = loop {
        match promise.try_recv() {
            Ok(Some(response)) => break response,
            Ok(None) => {}
            Err(_) => return Err(unavailable()),
        }
        if !spin_slice(executor, deadline).map_err(RunError::Ros)? {
            return Err(unavailable());
        }
    };
    if !response.accepted {
        return Err(RunError::Rejected {
            reason: response.reason,
        });
    }
    if response.request_id.is_empty() {
        return Err(RunError::EmptyRequestId);
    }

    pending.lock().unwrap().select(&response.request_id);
    wait(executor, topics, &pending, deadline).map_err(RunError::Collect)
}

const QUEUE_DEPTH: u32 = 10;

fn qos() -> QoSProfile {
    QoSProfile::topics_default()
        .reliable()
        .volatile()
        .keep_last(QUEUE_DEPTH)
}

struct Requests {
    target: Option<String>,
    by_id: HashMap<String, Collected>,
}

impl Requests {
    fn select(&mut self, request_id: &str) {
        self.by_id.retain(|id, _| id == request_id);
        self.target = Some(request_id.to_string());
    }

    fn target(&self) -> Collected {
        let id = self.target.as_deref().unwrap_or_default();
        self.by_id
            .get(id)
            .cloned()
            .unwrap_or_else(|| empty_collected(id))
    }
}

type Pending = Arc<Mutex<Requests>>;

fn present(collected: &Collected, kind: OutputKind) -> bool {
    match kind {
        OutputKind::MaskComparison => collected.mask_comparison.is_some(),
        OutputKind::ObjectGeometry => collected.object_geometry.is_some(),
        OutputKind::ObjectPose => collected.object_pose.is_some(),
        OutputKind::PoseComparison => collected.pose_comparison.is_some(),
        OutputKind::MarkOffset => collected.mark_offset.is_some(),
    }
}

fn missing(collected: &Collected, topics: &Topics) -> Vec<(OutputKind, String)> {
    topics
        .0
        .iter()
        .filter(|(k, _)| !present(collected, *k))
        .cloned()
        .collect()
}

fn store<T>(
    pending: &Pending,
    request_id: String,
    value: T,
    slot: impl FnOnce(&mut Collected) -> &mut Option<T>,
) {
    let mut pending = pending.lock().unwrap();
    if pending
        .target
        .as_ref()
        .is_some_and(|target| *target != request_id)
    {
        return;
    }
    let collected = pending
        .by_id
        .entry(request_id)
        .or_insert_with_key(|id| empty_collected(id));
    slot(collected).get_or_insert(value);
}

const SPIN_SLICE: Duration = Duration::from_millis(50);

fn empty_collected(request_id: &str) -> Collected {
    Collected {
        request_id: request_id.to_string(),
        mask_comparison: None,
        object_geometry: None,
        object_pose: None,
        pose_comparison: None,
        mark_offset: None,
    }
}

fn new_pending(target: Option<&str>) -> Pending {
    Arc::new(Mutex::new(Requests {
        target: target.map(str::to_string),
        by_id: HashMap::new(),
    }))
}

fn subscription<M: Message, T: Send + 'static>(
    node: &Node,
    topic: &str,
    pending: &Pending,
    convert: fn(&M) -> T,
    request_id: fn(&T) -> &str,
    slot: fn(&mut Collected) -> &mut Option<T>,
) -> Result<Box<dyn Any>, RclrsError> {
    let pending = pending.clone();
    Ok(Box::new(node.create_subscription(
        topic.qos(qos()),
        move |msg: M| {
            let value = convert(&msg);
            store(&pending, request_id(&value).to_string(), value, slot)
        },
    )?))
}

fn subscribe(
    node: &Node,
    topics: &Topics,
    pending: &Pending,
) -> Result<Vec<Box<dyn Any>>, RclrsError> {
    topics
        .0
        .iter()
        .map(|(kind, topic)| match kind {
            OutputKind::MaskComparison => subscription(
                node,
                topic,
                pending,
                convert::mask_comparison,
                |o| &o.request_id,
                |c| &mut c.mask_comparison,
            ),
            OutputKind::ObjectGeometry => subscription(
                node,
                topic,
                pending,
                convert::object_geometry,
                |o| &o.request_id,
                |c| &mut c.object_geometry,
            ),
            OutputKind::ObjectPose => subscription(
                node,
                topic,
                pending,
                convert::object_pose,
                |o| &o.request_id,
                |c| &mut c.object_pose,
            ),
            OutputKind::PoseComparison => subscription(
                node,
                topic,
                pending,
                convert::pose_comparison,
                |o| &o.request_id,
                |c| &mut c.pose_comparison,
            ),
            OutputKind::MarkOffset => subscription(
                node,
                topic,
                pending,
                convert::mark_offset,
                |m| &m.request_id,
                |c| &mut c.mark_offset,
            ),
        })
        .collect()
}

fn spin_slice(executor: &mut Executor, deadline: Instant) -> Result<bool, RclrsError> {
    let now = Instant::now();
    if now >= deadline {
        return Ok(false);
    }
    let slice = (deadline - now).min(SPIN_SLICE);
    for e in executor.spin(SpinOptions::default().timeout(slice)) {
        if !e.is_timeout() && !e.is_take_failed() {
            return Err(e);
        }
    }
    Ok(true)
}

fn wait(
    executor: &mut Executor,
    topics: &Topics,
    pending: &Pending,
    deadline: Instant,
) -> Result<Collected, CollectError> {
    loop {
        {
            let collected = pending.lock().unwrap().target();
            if missing(&collected, topics).is_empty() {
                return Ok(collected);
            }
        }
        if !spin_slice(executor, deadline).map_err(CollectError::Ros)? {
            break;
        }
    }

    let collected = pending.lock().unwrap().target();
    Err(CollectError::Timeout {
        request_id: collected.request_id.clone(),
        missing: missing(&collected, topics),
    })
}

pub fn collect(
    executor: &mut Executor,
    node: &Node,
    topics: &Topics,
    request_id: &str,
    timeout: Duration,
) -> Result<Collected, CollectError> {
    let deadline = Instant::now() + timeout;
    let pending = new_pending(Some(request_id));
    let _subscriptions = subscribe(node, topics, &pending).map_err(CollectError::Ros)?;
    wait(executor, topics, &pending, deadline)
}

pub mod convert {
    use e2e_core::{
        MarkOffsetSummary, MarkSummary, MaskComparisonSummary, ObjectGeometrySummary,
        ObjectPoseSummary, Output, PoseComparisonSummary,
    };
    use ros_env::vision_interfaces::msg::{
        MarkOffsetResult, MaskComparisonArray, ObjectGeometryArray, ObjectPoseArray,
        PoseComparisonArray,
    };

    pub fn mark_offset(msg: &MarkOffsetResult) -> MarkOffsetSummary {
        MarkOffsetSummary {
            request_id: msg.header.request_id.clone(),
            status: msg.status,
            reason: msg.reason.clone(),
            marks: msg
                .marks
                .iter()
                .map(|m| MarkSummary {
                    prompt_name: m.prompt_name.clone(),
                    dx: m.dx,
                    dy: m.dy,
                    dz: m.dz,
                    scale_m_per_px: m.scale_m_per_px,
                    feature_row_px: m.feature_row_px,
                    feature_col_px: m.feature_col_px,
                })
                .collect(),
        }
    }

    pub fn mask_comparison(msg: &MaskComparisonArray) -> Output<MaskComparisonSummary> {
        Output {
            request_id: msg.header.request_id.clone(),
            items: msg
                .comparisons
                .iter()
                .map(|c| MaskComparisonSummary {
                    prompt_name_a: c.prompt_name_a.clone(),
                    prompt_name_b: c.prompt_name_b.clone(),
                    centroid_dx: c.centroid_dx,
                    centroid_dy: c.centroid_dy,
                    centroid_distance: c.centroid_distance,
                    boundary_hausdorff: c.boundary_hausdorff,
                    boundary_gap: c.boundary_gap,
                    non_overlap_pixels: c.non_overlap_pixels,
                    overlap_pixels: c.overlap_pixels,
                })
                .collect(),
        }
    }

    pub fn object_geometry(msg: &ObjectGeometryArray) -> Output<ObjectGeometrySummary> {
        Output {
            request_id: msg.header.request_id.clone(),
            items: msg
                .geometries
                .iter()
                .map(|g| ObjectGeometrySummary {
                    prompt_name: g.prompt_name.clone(),
                    centroid_x: g.centroid.x,
                    centroid_y: g.centroid.y,
                    centroid_z: g.centroid.z,
                    plane_inlier_ratio: g.plane_inlier_ratio,
                    plane_rmse: g.plane_rmse,
                })
                .collect(),
        }
    }

    pub fn object_pose(msg: &ObjectPoseArray) -> Output<ObjectPoseSummary> {
        Output {
            request_id: msg.header.request_id.clone(),
            items: msg
                .poses
                .iter()
                .map(|p| ObjectPoseSummary {
                    prompt_name: p.prompt_name.clone(),
                    position_x: p.pose.position.x,
                    position_y: p.pose.position.y,
                    position_z: p.pose.position.z,
                })
                .collect(),
        }
    }

    pub fn pose_comparison(msg: &PoseComparisonArray) -> Output<PoseComparisonSummary> {
        Output {
            request_id: msg.header.request_id.clone(),
            items: msg
                .comparisons
                .iter()
                .map(|c| PoseComparisonSummary {
                    prompt_name: c.prompt_name.clone(),
                    dx: c.dx,
                    dy: c.dy,
                    dz: c.dz,
                    distance: c.distance,
                })
                .collect(),
        }
    }
}

pub mod cli {
    use std::path::PathBuf;
    use std::time::Duration;

    use e2e_core::OutputKind;

    use crate::{RunTarget, Topics};

    #[derive(Debug, Clone, PartialEq)]
    pub struct Args {
        pub expected: PathBuf,
        pub timeout: Duration,
        pub topics: Topics,
        pub run: RunTarget,
    }

    fn output(
        value: &str,
        outputs: &[(OutputKind, String)],
    ) -> Result<(OutputKind, String), String> {
        let (name, topic) = value
            .split_once('=')
            .ok_or_else(|| format!("--output: expected <name>=<topic>, got {value:?}"))?;
        let kind = OutputKind::from_name(name)
            .ok_or_else(|| format!("--output: unknown output name {name:?}"))?;
        if topic.is_empty() {
            return Err(format!("--output: empty topic for {name}"));
        }
        if outputs.iter().any(|(k, _)| *k == kind) {
            return Err(format!("--output: {name} given more than once"));
        }
        if outputs.iter().any(|(_, t)| t == topic) {
            return Err(format!("--output: topic {topic} given more than once"));
        }
        Ok((kind, topic.to_string()))
    }

    pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Args, String> {
        let mut expected = None;
        let mut timeout = None;
        let mut outputs = Vec::new();
        let mut pipeline = None;
        let mut service = None;

        let mut args = args.into_iter();
        while let Some(option) = args.next() {
            if option == "--ros-args" {
                break;
            }
            let value = args
                .next()
                .ok_or_else(|| format!("{option}: missing value"))?;
            match option.as_str() {
                "--expected" => expected = Some(PathBuf::from(value)),
                "--pipeline" => pipeline = Some(value),
                "--run-service" => service = Some(value),
                "--output" => {
                    let output = output(&value, &outputs)?;
                    outputs.push(output);
                }
                "--timeout-secs" => {
                    let secs: u64 = value.parse().map_err(|_| {
                        format!("--timeout-secs: not a number of seconds: {value:?}")
                    })?;
                    timeout = Some(Duration::from_secs(secs));
                }
                other => return Err(format!("unknown option {other}")),
            }
        }

        if outputs.is_empty() {
            return Err("missing --output".into());
        }
        let required = |v: Option<String>, name: &str| v.ok_or_else(|| format!("missing {name}"));
        Ok(Args {
            expected: expected.ok_or("missing --expected")?,
            timeout: timeout.ok_or("missing --timeout-secs")?,
            topics: Topics::new(outputs).map_err(|e| format!("--output: {e}"))?,
            run: RunTarget {
                service: required(service, "--run-service")?,
                pipeline: required(pipeline, "--pipeline")?,
            },
        })
    }
}
