//! e2e checker, ROS side (#3): subscribe to the four pipeline outputs,
//! group what arrives by `header.request_id`, and hand the first complete
//! request to e2e_core as a `Collected`. The request id comes from the
//! received messages (the scheduler generates it), never from here.

use std::fmt;
use std::time::Duration;

pub use e2e_core;
pub use rclrs;

use e2e_core::{Collected, OutputKind};
use rclrs::{Executor, Node};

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
    pub fn get(&self, _kind: OutputKind) -> &str {
        unimplemented!()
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
    fn fmt(&self, _f: &mut fmt::Formatter<'_>) -> fmt::Result {
        unimplemented!()
    }
}

impl std::error::Error for CollectError {}

/// Subscribe to `topics` on `node` and spin `executor` until one request id
/// has all four outputs, or `timeout` passes.
pub fn collect(
    _executor: &mut Executor,
    _node: &Node,
    _topics: &Topics,
    _timeout: Duration,
) -> Result<Collected, CollectError> {
    unimplemented!()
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

    pub fn mask_comparison(_msg: &MaskComparisonArray) -> Output<MaskComparisonSummary> {
        unimplemented!()
    }

    pub fn object_geometry(_msg: &ObjectGeometryArray) -> Output<ObjectGeometrySummary> {
        unimplemented!()
    }

    pub fn object_pose(_msg: &ObjectPoseArray) -> Output<ObjectPoseSummary> {
        unimplemented!()
    }

    pub fn pose_comparison(_msg: &PoseComparisonArray) -> Output<PoseComparisonSummary> {
        unimplemented!()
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
    pub fn parse<I: IntoIterator<Item = String>>(_args: I) -> Result<Args, String> {
        unimplemented!()
    }
}
