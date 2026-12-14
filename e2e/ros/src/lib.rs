use std::fmt;
use std::time::Duration;

pub use e2e_core;
pub use rclrs;

use e2e_core::{Collected, OutputKind};
use rclrs::{Executor, Node};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Topics(pub Vec<(OutputKind, String)>);

impl Topics {
    pub fn get(&self, kind: OutputKind) -> Option<&str> {
        let _ = kind;
        todo!()
    }

    pub fn kinds(&self) -> Vec<OutputKind> {
        todo!()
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
    let _ = (executor, node, topics, target, timeout);
    todo!()
}

pub fn collect(
    executor: &mut Executor,
    node: &Node,
    topics: &Topics,
    request_id: &str,
    timeout: Duration,
) -> Result<Collected, CollectError> {
    let _ = (executor, node, topics, request_id, timeout);
    todo!()
}

pub mod convert {
    use e2e_core::{
        MarkOffsetSummary, MaskComparisonSummary, ObjectGeometrySummary, ObjectPoseSummary, Output,
        PoseComparisonSummary,
    };
    use ros_env::vision_interfaces::msg::{
        MarkOffsetResult, MaskComparisonArray, ObjectGeometryArray, ObjectPoseArray,
        PoseComparisonArray,
    };

    pub fn mark_offset(msg: &MarkOffsetResult) -> MarkOffsetSummary {
        let _ = msg;
        todo!()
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

    use crate::{RunTarget, Topics};

    #[derive(Debug, Clone, PartialEq)]
    pub struct Args {
        pub expected: PathBuf,
        pub timeout: Duration,
        pub topics: Topics,
        pub run: RunTarget,
    }

    pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Args, String> {
        let _ = args.into_iter();
        todo!()
    }
}
