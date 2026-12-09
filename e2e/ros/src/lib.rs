//! e2e checker, ROS side (#3): subscribe to the four pipeline outputs,
//! group what arrives by `header.request_id`, and hand the first complete
//! request to e2e_core as a `Collected`. The request id comes from the
//! received messages (the scheduler generates it), never from here.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub use e2e_core;
pub use rclrs;

use e2e_core::{Collected, Output, OutputKind};
use rclrs::{Executor, IntoPrimitiveOptions, Node, QoSProfile, SpinOptions};
use ros_env::vision_interfaces::msg::{
    MaskComparisonArray, ObjectGeometryArray, ObjectPoseArray, PoseComparisonArray,
};

/// Topic of each output. Wiring is decided by the scheduler's config, so
/// the names always come from the command line, never from code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Topics {
    pub mask_comparison: String,
    pub object_geometry: String,
    pub object_pose: String,
    pub pose_comparison: String,
}

impl Topics {
    /// The topic carrying `kind`.
    pub fn get(&self, kind: OutputKind) -> &str {
        match kind {
            OutputKind::MaskComparison => &self.mask_comparison,
            OutputKind::ObjectGeometry => &self.object_geometry,
            OutputKind::ObjectPose => &self.object_pose,
            OutputKind::PoseComparison => &self.pose_comparison,
        }
    }
}

/// Why no complete request was collected.
#[derive(Debug)]
pub enum CollectError {
    /// The timeout passed first. `request_id` is the request that got the
    /// most outputs (`None` if nothing arrived); `missing` lists the
    /// outputs it lacked with their topics.
    Timeout {
        request_id: Option<String>,
        missing: Vec<(OutputKind, String)>,
    },
    /// Subscribing or spinning failed.
    Ros(rclrs::RclrsError),
}

impl fmt::Display for CollectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CollectError::Timeout {
                request_id: None, ..
            } => write!(f, "timed out: no output received"),
            CollectError::Timeout {
                request_id: Some(id),
                missing,
            } => {
                write!(f, "timed out on request {id:?}; missing:")?;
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

/// Between processing stages: reliable, volatile, keep last (node-spec QoS).
const QUEUE_DEPTH: u32 = 10;

fn qos() -> QoSProfile {
    QoSProfile::topics_default()
        .reliable()
        .volatile()
        .keep_last(QUEUE_DEPTH)
}

/// Outputs received so far, by request id.
type Pending = Arc<Mutex<BTreeMap<String, Collected>>>;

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

/// Store `output` under its request id; the first message of each
/// (request, output) pair is kept.
fn store<T>(
    pending: &Pending,
    output: Output<T>,
    slot: impl FnOnce(&mut Collected) -> &mut Option<Output<T>>,
) {
    let mut pending = pending.lock().unwrap();
    let entry = pending
        .entry(output.request_id.clone())
        .or_insert_with(|| Collected {
            request_id: output.request_id.clone(),
            mask_comparison: None,
            object_geometry: None,
            object_pose: None,
            pose_comparison: None,
        });
    slot(entry).get_or_insert(output);
}

/// Longest single spin, so completion and the deadline are noticed soon.
const SPIN_SLICE: Duration = Duration::from_millis(50);

/// Subscribe to `topics` on `node` and spin `executor` until one request id
/// has all four outputs, or `timeout` passes.
pub fn collect(
    executor: &mut Executor,
    node: &Node,
    topics: &Topics,
    timeout: Duration,
) -> Result<Collected, CollectError> {
    let pending: Pending = Arc::default();

    let p = pending.clone();
    let _mask = node
        .create_subscription(
            topics.mask_comparison.as_str().qos(qos()),
            move |msg: MaskComparisonArray| {
                store(&p, convert::mask_comparison(&msg), |c| {
                    &mut c.mask_comparison
                })
            },
        )
        .map_err(CollectError::Ros)?;
    let p = pending.clone();
    let _geometry = node
        .create_subscription(
            topics.object_geometry.as_str().qos(qos()),
            move |msg: ObjectGeometryArray| {
                store(&p, convert::object_geometry(&msg), |c| {
                    &mut c.object_geometry
                })
            },
        )
        .map_err(CollectError::Ros)?;
    let p = pending.clone();
    let _pose = node
        .create_subscription(
            topics.object_pose.as_str().qos(qos()),
            move |msg: ObjectPoseArray| {
                store(&p, convert::object_pose(&msg), |c| &mut c.object_pose)
            },
        )
        .map_err(CollectError::Ros)?;
    let p = pending.clone();
    let _pose_cmp = node
        .create_subscription(
            topics.pose_comparison.as_str().qos(qos()),
            move |msg: PoseComparisonArray| {
                store(&p, convert::pose_comparison(&msg), |c| {
                    &mut c.pose_comparison
                })
            },
        )
        .map_err(CollectError::Ros)?;

    let deadline = Instant::now() + timeout;
    loop {
        {
            let mut pending = pending.lock().unwrap();
            let complete = pending
                .iter()
                .find(|(_, c)| received(c) == OutputKind::ALL.len())
                .map(|(id, _)| id.clone());
            if let Some(id) = complete {
                return Ok(pending.remove(&id).expect("found above"));
            }
        }
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        let slice = (deadline - now).min(SPIN_SLICE);
        for e in executor.spin(SpinOptions::default().timeout(slice)) {
            if !e.is_timeout() && !e.is_take_failed() {
                return Err(CollectError::Ros(e));
            }
        }
    }

    let pending = pending.lock().unwrap();
    // The request that got furthest; on a tie, the first by id.
    let best = pending
        .values()
        .fold(None::<&Collected>, |best, c| match best {
            Some(b) if received(b) >= received(c) => Some(b),
            _ => Some(c),
        });
    Err(CollectError::Timeout {
        request_id: best.map(|c| c.request_id.clone()),
        missing: match best {
            Some(c) => missing(c, topics),
            None => OutputKind::ALL
                .into_iter()
                .map(|k| (k, topics.get(k).to_string()))
                .collect(),
        },
    })
}

/// vision_interfaces messages -> e2e_core summaries.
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

/// Command line of the `e2e_check` executable.
pub mod cli {
    use std::path::PathBuf;
    use std::time::Duration;

    use crate::Topics;

    /// ```text
    /// e2e_check --expected <expected.toml> --timeout-secs <n>
    ///   --mask-comparison-topic <t> --object-geometry-topic <t>
    ///   --object-pose-topic <t> --pose-comparison-topic <t>
    ///   [--ros-args ...]
    /// ```
    /// Every option is required; `--ros-args` and what follows is left to ROS.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Args {
        pub expected: PathBuf,
        pub timeout: Duration,
        pub topics: Topics,
    }

    /// Parse the arguments after the program name. The error names the
    /// offending option.
    pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Args, String> {
        let mut expected = None;
        let mut timeout = None;
        let mut topic = [None, None, None, None];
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
        })
    }
}
