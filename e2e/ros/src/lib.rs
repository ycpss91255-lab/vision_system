use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub use e2e_core;
pub use rclrs;

use e2e_core::{Collected, Output, OutputKind};
use rclrs::{
    Executor, IntoPrimitiveOptions, Node, Promise, QoSProfile, RclrsError, SpinOptions,
    Subscription,
};
use ros_env::pipeline_scheduler_msgs::srv::{Run, Run_Request, Run_Response};
use ros_env::vision_interfaces::msg::{
    MaskComparisonArray, ObjectGeometryArray, ObjectPoseArray, PoseComparisonArray,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Topics {
    pub mask_comparison: String,
    pub object_geometry: String,
    pub object_pose: String,
    pub pose_comparison: String,
}

impl Topics {
    pub fn get(&self, kind: OutputKind) -> &str {
        match kind {
            OutputKind::MaskComparison => &self.mask_comparison,
            OutputKind::ObjectGeometry => &self.object_geometry,
            OutputKind::ObjectPose => &self.object_pose,
            OutputKind::PoseComparison => &self.pose_comparison,
            OutputKind::MarkOffset => unimplemented!(),
        }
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

const RUN_OUTPUTS: [&str; 4] = [
    "mask_comparison",
    "object_geometry",
    "object_pose",
    "pose_comparison",
];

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
        for kind in OutputKind::ALL {
            let topic = topics.get(kind);
            if node.count_publishers(topic).map_err(RunError::Ros)? == 0 {
                unmatched.push((kind, topic.to_string()));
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
        outputs: RUN_OUTPUTS.iter().map(|o| o.to_string()).collect(),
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

fn received(collected: &Collected) -> usize {
    [
        collected.mask_comparison.is_some(),
        collected.object_geometry.is_some(),
        collected.object_pose.is_some(),
        collected.pose_comparison.is_some(),
    ]
    .into_iter()
    .filter(|r| *r)
    .count()
}

fn missing(collected: &Collected, topics: &Topics) -> Vec<(OutputKind, String)> {
    let present = [
        collected.mask_comparison.is_some(),
        collected.object_geometry.is_some(),
        collected.object_pose.is_some(),
        collected.pose_comparison.is_some(),
    ];
    OutputKind::ALL
        .into_iter()
        .zip(present)
        .filter(|(_, p)| !p)
        .map(|(k, _)| (k, topics.get(k).to_string()))
        .collect()
}

fn store<T>(
    pending: &Pending,
    output: Output<T>,
    slot: impl FnOnce(&mut Collected) -> &mut Option<Output<T>>,
) {
    let mut pending = pending.lock().unwrap();
    if pending
        .target
        .as_ref()
        .is_some_and(|target| *target != output.request_id)
    {
        return;
    }
    let collected = pending
        .by_id
        .entry(output.request_id.clone())
        .or_insert_with(|| empty_collected(&output.request_id));
    slot(collected).get_or_insert(output);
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

type Subscriptions = (
    Subscription<MaskComparisonArray>,
    Subscription<ObjectGeometryArray>,
    Subscription<ObjectPoseArray>,
    Subscription<PoseComparisonArray>,
);

fn subscribe(node: &Node, topics: &Topics, pending: &Pending) -> Result<Subscriptions, RclrsError> {
    let p = pending.clone();
    let mask = node.create_subscription(
        topics.mask_comparison.as_str().qos(qos()),
        move |msg: MaskComparisonArray| {
            store(&p, convert::mask_comparison(&msg), |c| {
                &mut c.mask_comparison
            })
        },
    )?;
    let p = pending.clone();
    let geometry = node.create_subscription(
        topics.object_geometry.as_str().qos(qos()),
        move |msg: ObjectGeometryArray| {
            store(&p, convert::object_geometry(&msg), |c| {
                &mut c.object_geometry
            })
        },
    )?;
    let p = pending.clone();
    let pose = node.create_subscription(
        topics.object_pose.as_str().qos(qos()),
        move |msg: ObjectPoseArray| store(&p, convert::object_pose(&msg), |c| &mut c.object_pose),
    )?;
    let p = pending.clone();
    let pose_cmp = node.create_subscription(
        topics.pose_comparison.as_str().qos(qos()),
        move |msg: PoseComparisonArray| {
            store(&p, convert::pose_comparison(&msg), |c| {
                &mut c.pose_comparison
            })
        },
    )?;
    Ok((mask, geometry, pose, pose_cmp))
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
            if received(&collected) == OutputKind::ALL.len() {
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
        MaskComparisonSummary, ObjectGeometrySummary, ObjectPoseSummary, Output,
        PoseComparisonSummary,
    };
    use ros_env::vision_interfaces::msg::{
        MaskComparisonArray, ObjectGeometryArray, ObjectPoseArray, PoseComparisonArray,
    };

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

    use crate::{RunTarget, Topics};

    #[derive(Debug, Clone, PartialEq)]
    pub struct Args {
        pub expected: PathBuf,
        pub timeout: Duration,
        pub topics: Topics,
        pub run: RunTarget,
    }

    pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Args, String> {
        let mut expected = None;
        let mut timeout = None;
        let mut topic = [None, None, None, None];
        let mut pipeline = None;
        let mut service = None;
        const TOPIC_OPTIONS: [&str; 4] = [
            "--mask-comparison-topic",
            "--object-geometry-topic",
            "--object-pose-topic",
            "--pose-comparison-topic",
        ];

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
                "--timeout-secs" => {
                    let secs: u64 = value.parse().map_err(|_| {
                        format!("--timeout-secs: not a number of seconds: {value:?}")
                    })?;
                    timeout = Some(Duration::from_secs(secs));
                }
                other => match TOPIC_OPTIONS.iter().position(|o| *o == other) {
                    Some(i) => topic[i] = Some(value),
                    None => return Err(format!("unknown option {other}")),
                },
            }
        }

        let [mask_comparison, object_geometry, object_pose, pose_comparison] = topic;
        let required = |v: Option<String>, name: &str| v.ok_or_else(|| format!("missing {name}"));
        Ok(Args {
            expected: expected.ok_or("missing --expected")?,
            timeout: timeout.ok_or("missing --timeout-secs")?,
            topics: Topics {
                mask_comparison: required(mask_comparison, TOPIC_OPTIONS[0])?,
                object_geometry: required(object_geometry, TOPIC_OPTIONS[1])?,
                object_pose: required(object_pose, TOPIC_OPTIONS[2])?,
                pose_comparison: required(pose_comparison, TOPIC_OPTIONS[3])?,
            },
            run: RunTarget {
                service: required(service, "--run-service")?,
                pipeline: required(pipeline, "--pipeline")?,
            },
        })
    }
}
