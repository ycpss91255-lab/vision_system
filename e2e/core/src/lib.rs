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
        match self {
            OutputKind::MaskComparison => "mask_comparison",
            OutputKind::ObjectGeometry => "object_geometry",
            OutputKind::ObjectPose => "object_pose",
            OutputKind::PoseComparison => "pose_comparison",
        }
    }

    /// Fields expected.toml may check for this output.
    pub fn fields(self) -> &'static [&'static str] {
        match self {
            OutputKind::MaskComparison => &[
                "centroid_dx",
                "centroid_dy",
                "centroid_distance",
                "boundary_hausdorff",
                "boundary_gap",
                "non_overlap_pixels",
                "overlap_pixels",
            ],
            OutputKind::ObjectGeometry => &[
                "centroid_x",
                "centroid_y",
                "centroid_z",
                "plane_inlier_ratio",
                "plane_rmse",
            ],
            OutputKind::ObjectPose => &["position_x", "position_y", "position_z"],
            OutputKind::PoseComparison => &["dx", "dy", "dz", "distance"],
        }
    }

    fn from_name(name: &str) -> Option<OutputKind> {
        OutputKind::ALL.into_iter().find(|k| k.name() == name)
    }
}

/// Numeric fields of a summary, by their expected.toml name.
trait Fields {
    fn field(&self, name: &str) -> Option<f64>;
}

impl Fields for MaskComparisonSummary {
    fn field(&self, name: &str) -> Option<f64> {
        Some(match name {
            "centroid_dx" => self.centroid_dx,
            "centroid_dy" => self.centroid_dy,
            "centroid_distance" => self.centroid_distance,
            "boundary_hausdorff" => self.boundary_hausdorff,
            "boundary_gap" => self.boundary_gap,
            "non_overlap_pixels" => self.non_overlap_pixels as f64,
            "overlap_pixels" => self.overlap_pixels as f64,
            _ => return None,
        })
    }
}

impl Fields for ObjectGeometrySummary {
    fn field(&self, name: &str) -> Option<f64> {
        Some(match name {
            "centroid_x" => self.centroid_x,
            "centroid_y" => self.centroid_y,
            "centroid_z" => self.centroid_z,
            "plane_inlier_ratio" => self.plane_inlier_ratio,
            "plane_rmse" => self.plane_rmse,
            _ => return None,
        })
    }
}

impl Fields for ObjectPoseSummary {
    fn field(&self, name: &str) -> Option<f64> {
        Some(match name {
            "position_x" => self.position_x,
            "position_y" => self.position_y,
            "position_z" => self.position_z,
            _ => return None,
        })
    }
}

impl Fields for PoseComparisonSummary {
    fn field(&self, name: &str) -> Option<f64> {
        Some(match name {
            "dx" => self.dx,
            "dy" => self.dy,
            "dz" => self.dz,
            "distance" => self.distance,
            _ => return None,
        })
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
    pub fn parse(text: &str) -> Result<Expected, ParseError> {
        let err = |m: String| Err(ParseError(m));
        let table: toml::Table = text.parse().map_err(|e| ParseError(format!("{e}")))?;
        let mut checks = Vec::new();
        for (section, fields) in &table {
            let Some(output) = OutputKind::from_name(section) else {
                return err(format!("unknown section [{section}]"));
            };
            let Some(fields) = fields.as_table() else {
                return err(format!("[{section}] must be a table"));
            };
            for (field, spec) in fields {
                let at = format!("{section}.{field}");
                if !output.fields().contains(&field.as_str()) {
                    return err(format!("unknown field {at}"));
                }
                let Some(spec) = spec.as_table() else {
                    return err(format!(
                        "{at} must be {{ value = <number>, tol = <number> }}"
                    ));
                };
                if let Some(key) = spec.keys().find(|k| *k != "value" && *k != "tol") {
                    return err(format!("{at}: unknown key {key}"));
                }
                let number = |key: &str| match spec.get(key) {
                    None => Err(ParseError(format!("{at}: missing {key}"))),
                    Some(toml::Value::Float(f)) if f.is_finite() => Ok(*f),
                    Some(toml::Value::Float(f)) => {
                        Err(ParseError(format!("{at}: {key} must be finite, got {f}")))
                    }
                    Some(toml::Value::Integer(i)) => Ok(*i as f64),
                    Some(_) => Err(ParseError(format!("{at}: {key} must be a number"))),
                };
                let value = number("value")?;
                let tol = number("tol")?;
                if tol < 0.0 {
                    return err(format!("{at}: tol must be >= 0, got {tol}"));
                }
                checks.push(FieldCheck {
                    output,
                    field: field.clone(),
                    value,
                    tol,
                });
            }
        }
        Ok(Expected { checks })
    }
}

/// One way the collected outputs differ from what was expected.
#[derive(Debug, Clone, PartialEq)]
pub enum Violation {
    /// The collected request has an empty id: the scheduler always sets one.
    EmptyRequestId,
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
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Violation::EmptyRequestId => f.write_str("request_id is empty"),
            Violation::Missing { output } => write!(f, "{output}: never received"),
            Violation::RequestIdMismatch {
                output,
                expected,
                actual,
            } => write!(f, "{output}: request_id {actual:?}, expected {expected:?}"),
            Violation::Empty { output } => write!(f, "{output}: empty array"),
            Violation::OutOfTolerance {
                output,
                index,
                field,
                actual,
                expected,
                tol,
            } => write!(
                f,
                "{output}[{index}].{field} = {actual}, expected {expected} ± {tol}"
            ),
            Violation::NotANumber {
                output,
                index,
                field,
            } => write!(f, "{output}[{index}].{field} is NaN"),
        }
    }
}

/// Compare what was collected with what was expected. Empty = pass.
pub fn check(collected: &Collected, expected: &Expected) -> Vec<Violation> {
    if collected.request_id.is_empty() {
        // Without an id nothing ties the outputs to one request.
        return vec![Violation::EmptyRequestId];
    }
    let mut violations = Vec::new();
    check_output(
        OutputKind::MaskComparison,
        &collected.mask_comparison,
        collected,
        expected,
        &mut violations,
    );
    check_output(
        OutputKind::ObjectGeometry,
        &collected.object_geometry,
        collected,
        expected,
        &mut violations,
    );
    check_output(
        OutputKind::ObjectPose,
        &collected.object_pose,
        collected,
        expected,
        &mut violations,
    );
    check_output(
        OutputKind::PoseComparison,
        &collected.pose_comparison,
        collected,
        expected,
        &mut violations,
    );
    violations
}

fn check_output<T: Fields>(
    output: OutputKind,
    received: &Option<Output<T>>,
    collected: &Collected,
    expected: &Expected,
    violations: &mut Vec<Violation>,
) {
    let Some(received) = received else {
        violations.push(Violation::Missing { output });
        return;
    };
    if received.request_id != collected.request_id {
        // Another request's values say nothing about this one.
        violations.push(Violation::RequestIdMismatch {
            output,
            expected: collected.request_id.clone(),
            actual: received.request_id.clone(),
        });
        return;
    }
    let checks: Vec<&FieldCheck> = expected
        .checks
        .iter()
        .filter(|c| c.output == output)
        .collect();
    if checks.is_empty() {
        return;
    }
    if received.items.is_empty() {
        violations.push(Violation::Empty { output });
        return;
    }
    for (index, item) in received.items.iter().enumerate() {
        for c in &checks {
            // Expected::parse only admits fields the summary has.
            let actual = item.field(&c.field).unwrap_or(f64::NAN);
            if actual.is_nan() {
                violations.push(Violation::NotANumber {
                    output,
                    index,
                    field: c.field.clone(),
                });
            } else if (actual - c.value).abs() > c.tol {
                violations.push(Violation::OutOfTolerance {
                    output,
                    index,
                    field: c.field.clone(),
                    actual,
                    expected: c.value,
                    tol: c.tol,
                });
            }
        }
    }
}
