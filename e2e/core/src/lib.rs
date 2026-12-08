//! e2e checker core (#3): what the pipeline produced for one request,
//! what it should have produced (expected.toml), and the comparison.
//! Pure Rust, no ROS (D9): the ROS side converts messages into these types.

use std::fmt;

/// The four pipeline outputs the checker waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OutputKind {
    /// 2D line: vision_interfaces/MaskComparisonArray.
    MaskComparison,
    /// 3D line: vision_interfaces/ObjectGeometryArray.
    ObjectGeometry,
    /// 3D line: vision_interfaces/ObjectPoseArray.
    ObjectPose,
    /// 3D line: vision_interfaces/PoseComparisonArray.
    PoseComparison,
}

impl OutputKind {
    /// Every output, in pipeline order.
    pub const ALL: [OutputKind; 4] = [
        OutputKind::MaskComparison,
        OutputKind::ObjectGeometry,
        OutputKind::ObjectPose,
        OutputKind::PoseComparison,
    ];

    /// Section name in expected.toml (`mask_comparison`, ...).
    pub fn name(self) -> &'static str {
        unimplemented!()
    }
}

impl fmt::Display for OutputKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// One MaskComparison (pixel units; NaN / -1 = not computed).
#[derive(Debug, Clone, PartialEq)]
pub struct MaskComparisonSummary {
    pub prompt_name_a: String,
    pub prompt_name_b: String,
    pub centroid_dx: f64,
    pub centroid_dy: f64,
    pub centroid_distance: f64,
    pub boundary_hausdorff: f64,
    pub boundary_gap: f64,
    pub non_overlap_pixels: i64,
    pub overlap_pixels: i64,
}

/// One ObjectGeometry (camera frame, metres).
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectGeometrySummary {
    pub prompt_name: String,
    pub centroid_x: f64,
    pub centroid_y: f64,
    pub centroid_z: f64,
    pub plane_inlier_ratio: f64,
    pub plane_rmse: f64,
}

/// One ObjectPose (camera frame, metres).
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectPoseSummary {
    pub prompt_name: String,
    pub position_x: f64,
    pub position_y: f64,
    pub position_z: f64,
}

/// One PoseComparison: measured minus target (camera frame, metres).
#[derive(Debug, Clone, PartialEq)]
pub struct PoseComparisonSummary {
    pub prompt_name: String,
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
    pub distance: f64,
}

/// One received array message: its `header.request_id` and its elements.
#[derive(Debug, Clone, PartialEq)]
pub struct Output<T> {
    pub request_id: String,
    pub items: Vec<T>,
}

/// What the checker collected for one request. `request_id` is the id it
/// collected for (read from the received messages, never generated here);
/// `None` means that output never arrived.
#[derive(Debug, Clone, PartialEq)]
pub struct Collected {
    pub request_id: String,
    pub mask_comparison: Option<Output<MaskComparisonSummary>>,
    pub object_geometry: Option<Output<ObjectGeometrySummary>>,
    pub object_pose: Option<Output<ObjectPoseSummary>>,
    pub pose_comparison: Option<Output<PoseComparisonSummary>>,
}

/// One expected value: `|actual - value| <= tol`.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldCheck {
    pub output: OutputKind,
    /// Field name as in expected.toml, e.g. `centroid_distance`.
    pub field: String,
    pub value: f64,
    pub tol: f64,
}

/// Parsed expected.toml. Format (every key optional, unknown ones rejected):
///
/// ```toml
/// [mask_comparison]
/// centroid_distance = { value = 12.0, tol = 1.0 }
/// non_overlap_pixels = { value = 340, tol = 10 }
///
/// [pose_comparison]
/// distance = { value = 0.05, tol = 0.005 }
/// ```
///
/// Sections: `mask_comparison`, `object_geometry`, `object_pose`,
/// `pose_comparison`; the fields of each are those of its summary struct
/// (prompt names excluded). A check applies to every element of the array.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Expected {
    pub checks: Vec<FieldCheck>,
}

/// expected.toml could not be used; the message names the offending
/// section / field.
#[derive(Debug, Clone, PartialEq)]
pub struct ParseError(pub String);

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "expected.toml: {}", self.0)
    }
}

impl std::error::Error for ParseError {}

impl Expected {
    /// Parse the text of expected.toml.
    pub fn parse(_text: &str) -> Result<Expected, ParseError> {
        unimplemented!()
    }
}

/// One way the collected outputs differ from what was expected.
#[derive(Debug, Clone, PartialEq)]
pub enum Violation {
    /// This output was never received.
    Missing { output: OutputKind },
    /// This output carries another request's id.
    RequestIdMismatch {
        output: OutputKind,
        expected: String,
        actual: String,
    },
    /// expected.toml checks this output but its array is empty.
    Empty { output: OutputKind },
    /// Element `index` of the array is outside `value ± tol`.
    OutOfTolerance {
        output: OutputKind,
        index: usize,
        field: String,
        actual: f64,
        expected: f64,
        tol: f64,
    },
    /// Element `index` has NaN in a checked field.
    NotANumber {
        output: OutputKind,
        index: usize,
        field: String,
    },
}

impl fmt::Display for Violation {
    fn fmt(&self, _f: &mut fmt::Formatter<'_>) -> fmt::Result {
        unimplemented!()
    }
}

/// Compare what was collected with what was expected. Empty = pass.
pub fn check(_collected: &Collected, _expected: &Expected) -> Vec<Violation> {
    unimplemented!()
}
