use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OutputKind {
    MaskComparison,
    ObjectGeometry,
    ObjectPose,
    PoseComparison,
    MarkOffset,
}

impl OutputKind {
    const EVERY: [OutputKind; 5] = [
        OutputKind::MaskComparison,
        OutputKind::ObjectGeometry,
        OutputKind::ObjectPose,
        OutputKind::PoseComparison,
        OutputKind::MarkOffset,
    ];

    pub fn name(self) -> &'static str {
        match self {
            OutputKind::MaskComparison => "mask_comparison",
            OutputKind::ObjectGeometry => "object_geometry",
            OutputKind::ObjectPose => "object_pose",
            OutputKind::PoseComparison => "pose_comparison",
            OutputKind::MarkOffset => "mark_offset",
        }
    }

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
            OutputKind::MarkOffset => &[
                "dx",
                "dy",
                "dz",
                "scale_m_per_px",
                "feature_row_px",
                "feature_col_px",
            ],
        }
    }

    pub fn from_name(name: &str) -> Option<OutputKind> {
        OutputKind::EVERY.into_iter().find(|k| k.name() == name)
    }
}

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

impl Fields for MarkSummary {
    fn field(&self, name: &str) -> Option<f64> {
        Some(match name {
            "dx" => self.dx,
            "dy" => self.dy,
            "dz" => self.dz,
            "scale_m_per_px" => self.scale_m_per_px,
            "feature_row_px" => self.feature_row_px,
            "feature_col_px" => self.feature_col_px,
            _ => return None,
        })
    }
}

impl fmt::Display for OutputKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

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

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectGeometrySummary {
    pub prompt_name: String,
    pub centroid_x: f64,
    pub centroid_y: f64,
    pub centroid_z: f64,
    pub plane_inlier_ratio: f64,
    pub plane_rmse: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectPoseSummary {
    pub prompt_name: String,
    pub position_x: f64,
    pub position_y: f64,
    pub position_z: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PoseComparisonSummary {
    pub prompt_name: String,
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
    pub distance: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MarkSummary {
    pub prompt_name: String,
    pub dx: f64,
    pub dy: f64,
    pub dz: f64,
    pub scale_m_per_px: f64,
    pub feature_row_px: f64,
    pub feature_col_px: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MarkOffsetSummary {
    pub request_id: String,
    pub status: u8,
    pub reason: String,
    pub marks: Vec<MarkSummary>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Output<T> {
    pub request_id: String,
    pub items: Vec<T>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Collected {
    pub request_id: String,
    pub mask_comparison: Option<Output<MaskComparisonSummary>>,
    pub object_geometry: Option<Output<ObjectGeometrySummary>>,
    pub object_pose: Option<Output<ObjectPoseSummary>>,
    pub pose_comparison: Option<Output<PoseComparisonSummary>>,
    pub mark_offset: Option<MarkOffsetSummary>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldCheck {
    pub output: OutputKind,
    pub field: String,
    pub value: f64,
    pub tol: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MarkCheck {
    pub prompt_name: String,
    pub field: String,
    pub value: f64,
    pub tol: f64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct MarkOffsetExpected {
    pub status: Option<u8>,
    pub marks: Vec<MarkCheck>,
    pub present: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Expected {
    pub checks: Vec<FieldCheck>,
    pub mark_offset: MarkOffsetExpected,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParseError(pub String);

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "expected.toml: {}", self.0)
    }
}

impl std::error::Error for ParseError {}

impl Expected {
    pub fn parse(text: &str) -> Result<Expected, ParseError> {
        let err = |m: String| Err(ParseError(m));
        let table: toml::Table = text.parse().map_err(|e| ParseError(format!("{e}")))?;
        let mut checks = Vec::new();
        let mut mark_offset = MarkOffsetExpected::default();
        for (section, fields) in &table {
            if section == OutputKind::MarkOffset.name() {
                mark_offset = parse_mark_offset(fields)?;
                continue;
            }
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
                let (value, tol) = parse_tolerance(&at, spec)?;
                checks.push(FieldCheck {
                    output,
                    field: field.clone(),
                    value,
                    tol,
                });
            }
        }
        Ok(Expected {
            checks,
            mark_offset,
        })
    }
}

fn parse_mark_offset(section: &toml::Value) -> Result<MarkOffsetExpected, ParseError> {
    let err = |m: String| Err(ParseError(m));
    let Some(section) = section.as_table() else {
        return err("[mark_offset] must be a table".into());
    };
    let mut expected = MarkOffsetExpected::default();
    for (key, value) in section {
        match key.as_str() {
            "status" => {
                let Some(status) = value.as_integer().and_then(|i| u8::try_from(i).ok()) else {
                    return err(format!(
                        "mark_offset.status must be an integer in 0..=255, got {value}"
                    ));
                };
                expected.status = Some(status);
            }
            "marks" => {
                let Some(marks) = value.as_table() else {
                    return err("mark_offset.marks must be a table".into());
                };
                for (prompt_name, fields) in marks {
                    let Some(fields) = fields.as_table() else {
                        return err(format!("mark_offset.marks.{prompt_name} must be a table"));
                    };
                    if fields.is_empty() {
                        expected.present.push(prompt_name.clone());
                    }
                    for (field, spec) in fields {
                        let at = format!("mark_offset.marks.{prompt_name}.{field}");
                        if !OutputKind::MarkOffset.fields().contains(&field.as_str()) {
                            return err(format!("unknown field {at}"));
                        }
                        let (value, tol) = parse_tolerance(&at, spec)?;
                        expected.marks.push(MarkCheck {
                            prompt_name: prompt_name.clone(),
                            field: field.clone(),
                            value,
                            tol,
                        });
                    }
                }
            }
            _ => return err(format!("mark_offset: unknown key {key}")),
        }
    }
    if expected.status.is_none() {
        return err("mark_offset.status is required".into());
    }
    Ok(expected)
}

fn parse_tolerance(at: &str, spec: &toml::Value) -> Result<(f64, f64), ParseError> {
    let Some(spec) = spec.as_table() else {
        return Err(ParseError(format!(
            "{at} must be {{ value = <number>, tol = <number> }}"
        )));
    };
    if let Some(key) = spec.keys().find(|k| *k != "value" && *k != "tol") {
        return Err(ParseError(format!("{at}: unknown key {key}")));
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
    if value == -1.0 {
        return Err(ParseError(format!("{at}: value must not be -1")));
    }
    let tol = number("tol")?;
    if tol < 0.0 {
        return Err(ParseError(format!("{at}: tol must be >= 0, got {tol}")));
    }
    Ok((value, tol))
}

#[derive(Debug, Clone, PartialEq)]
pub enum Violation {
    EmptyRequestId,
    Missing {
        output: OutputKind,
    },
    RequestIdMismatch {
        output: OutputKind,
        expected: String,
        actual: String,
    },
    Empty {
        output: OutputKind,
    },
    OutOfTolerance {
        output: OutputKind,
        index: usize,
        field: String,
        actual: f64,
        expected: f64,
        tol: f64,
    },
    NotANumber {
        output: OutputKind,
        index: usize,
        field: String,
    },
    StatusMismatch {
        expected: u8,
        actual: u8,
        reason: String,
    },
    MarkMissing {
        prompt_name: String,
    },
    MarkOutOfTolerance {
        prompt_name: String,
        field: String,
        actual: f64,
        expected: f64,
        tol: f64,
    },
    MarkNotANumber {
        prompt_name: String,
        field: String,
    },
    UnrequestedCheck {
        output: OutputKind,
    },
    DuplicateMark {
        prompt_name: String,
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
            } => write!(f, "{output}[{index}].{field} is uncomputed (NaN or -1)"),
            Violation::StatusMismatch {
                expected,
                actual,
                reason,
            } => write!(
                f,
                "mark_offset.status = {actual}, expected {expected} (reason: {reason:?})"
            ),
            Violation::MarkMissing { prompt_name } => {
                write!(f, "mark_offset.marks: {prompt_name} not received")
            }
            Violation::MarkOutOfTolerance {
                prompt_name,
                field,
                actual,
                expected,
                tol,
            } => write!(
                f,
                "mark_offset.marks.{prompt_name}.{field} = {actual}, expected {expected} ± {tol}"
            ),
            Violation::MarkNotANumber { prompt_name, field } => {
                write!(
                    f,
                    "mark_offset.marks.{prompt_name}.{field} is uncomputed (NaN or -1)"
                )
            }
            Violation::UnrequestedCheck { output } => {
                write!(f, "{output}: checked in expected.toml but not requested")
            }
            Violation::DuplicateMark { prompt_name } => {
                write!(f, "mark_offset.marks: {prompt_name} appears more than once")
            }
        }
    }
}

pub fn check_requested(
    collected: &Collected,
    expected: &Expected,
    requested: &[OutputKind],
) -> Vec<Violation> {
    check_with_report(collected, expected, requested, |_| {})
}

pub fn check_with_report(
    collected: &Collected,
    expected: &Expected,
    requested: &[OutputKind],
    mut report: impl FnMut(String),
) -> Vec<Violation> {
    if collected.request_id.is_empty() {
        return vec![Violation::EmptyRequestId];
    }
    let mut violations = Vec::new();
    for output in OutputKind::EVERY {
        if !requested.contains(&output) && is_checked(output, expected) {
            violations.push(Violation::UnrequestedCheck { output });
        }
    }
    for output in requested {
        match output {
            OutputKind::MaskComparison => check_output(
                *output,
                &collected.mask_comparison,
                collected,
                expected,
                &mut violations,
                &mut report,
            ),
            OutputKind::ObjectGeometry => check_output(
                *output,
                &collected.object_geometry,
                collected,
                expected,
                &mut violations,
                &mut report,
            ),
            OutputKind::ObjectPose => check_output(
                *output,
                &collected.object_pose,
                collected,
                expected,
                &mut violations,
                &mut report,
            ),
            OutputKind::PoseComparison => check_output(
                *output,
                &collected.pose_comparison,
                collected,
                expected,
                &mut violations,
                &mut report,
            ),
            OutputKind::MarkOffset => {
                check_mark_offset(collected, expected, &mut violations, &mut report)
            }
        }
    }
    violations
}

fn is_checked(output: OutputKind, expected: &Expected) -> bool {
    match output {
        OutputKind::MarkOffset => {
            expected.mark_offset.status.is_some()
                || !expected.mark_offset.marks.is_empty()
                || !expected.mark_offset.present.is_empty()
        }
        _ => expected.checks.iter().any(|c| c.output == output),
    }
}

const ABSENT: &str = "未收到";

fn row(item: String, actual: impl fmt::Display, expected: f64, tol: f64) -> String {
    format!("{item}：{actual}／{expected}／{tol}")
}

fn mark_item(c: &MarkCheck) -> String {
    format!("mark_offset.marks.{}.{}", c.prompt_name, c.field)
}

fn report_absent_mark_offset(expected: &MarkOffsetExpected, report: &mut impl FnMut(String)) {
    if let Some(status) = expected.status {
        report(row("mark_offset.status".into(), ABSENT, status.into(), 0.0));
    }
    for c in &expected.marks {
        report(row(mark_item(c), ABSENT, c.value, c.tol));
    }
    for prompt_name in &expected.present {
        let item = format!("mark_offset.marks.{prompt_name}");
        report(row(item, ABSENT, 1.0, 0.0));
    }
}

fn check_mark_offset(
    collected: &Collected,
    expected: &Expected,
    violations: &mut Vec<Violation>,
    report: &mut impl FnMut(String),
) {
    let Some(received) = received_for(
        OutputKind::MarkOffset,
        &collected.mark_offset,
        |m| &m.request_id,
        collected,
        violations,
    ) else {
        report_absent_mark_offset(&expected.mark_offset, report);
        return;
    };
    if let Some(status) = expected.mark_offset.status {
        let item = "mark_offset.status".into();
        report(row(item, received.status, status.into(), 0.0));
        if status != received.status {
            violations.push(Violation::StatusMismatch {
                expected: status,
                actual: received.status,
                reason: received.reason.clone(),
            });
        }
    }
    let mut reported: Vec<&str> = Vec::new();
    for c in &expected.mark_offset.marks {
        let mark = match unique_mark(&received.marks, &c.prompt_name) {
            Ok(mark) => mark,
            Err(violation) => {
                report(row(mark_item(c), ABSENT, c.value, c.tol));
                if !reported.contains(&c.prompt_name.as_str()) {
                    reported.push(&c.prompt_name);
                    violations.push(violation);
                }
                continue;
            }
        };
        let actual = mark.field(&c.field).unwrap_or(f64::NAN);
        report(row(mark_item(c), actual, c.value, c.tol));
        match compare(actual, c.value, c.tol) {
            Some(Mismatch::NotANumber) => violations.push(Violation::MarkNotANumber {
                prompt_name: c.prompt_name.clone(),
                field: c.field.clone(),
            }),
            Some(Mismatch::OutOfTolerance(actual)) => {
                violations.push(Violation::MarkOutOfTolerance {
                    prompt_name: c.prompt_name.clone(),
                    field: c.field.clone(),
                    actual,
                    expected: c.value,
                    tol: c.tol,
                })
            }
            None => {}
        }
    }
    for prompt_name in &expected.mark_offset.present {
        let count = received
            .marks
            .iter()
            .filter(|mark| mark.prompt_name == *prompt_name)
            .count();
        let item = format!("mark_offset.marks.{prompt_name}");
        report(row(item, count, 1.0, 0.0));
        if let Err(violation) = unique_mark(&received.marks, prompt_name) {
            violations.push(violation);
        }
    }
}

fn unique_mark<'a>(
    marks: &'a [MarkSummary],
    prompt_name: &str,
) -> Result<&'a MarkSummary, Violation> {
    let mut matches = marks.iter().filter(|m| m.prompt_name == prompt_name);
    match (matches.next(), matches.next()) {
        (Some(mark), None) => Ok(mark),
        (None, _) => Err(Violation::MarkMissing {
            prompt_name: prompt_name.to_string(),
        }),
        (Some(_), Some(_)) => Err(Violation::DuplicateMark {
            prompt_name: prompt_name.to_string(),
        }),
    }
}

fn check_output<T: Fields>(
    output: OutputKind,
    received: &Option<Output<T>>,
    collected: &Collected,
    expected: &Expected,
    violations: &mut Vec<Violation>,
    report: &mut impl FnMut(String),
) {
    let checks: Vec<&FieldCheck> = expected
        .checks
        .iter()
        .filter(|c| c.output == output)
        .collect();
    let received = received_for(output, received, |o| &o.request_id, collected, violations);
    if received.is_none_or(|r| r.items.is_empty()) {
        for c in &checks {
            let item = format!("{output}.{}", c.field);
            report(row(item, ABSENT, c.value, c.tol));
        }
    }
    let Some(received) = received else {
        return;
    };
    if checks.is_empty() {
        return;
    }
    if received.items.is_empty() {
        violations.push(Violation::Empty { output });
        return;
    }
    for (index, item) in received.items.iter().enumerate() {
        for c in &checks {
            let actual = item.field(&c.field).unwrap_or(f64::NAN);
            let name = format!("{output}.{}", c.field);
            report(row(name, actual, c.value, c.tol));
            match compare(actual, c.value, c.tol) {
                Some(Mismatch::NotANumber) => violations.push(Violation::NotANumber {
                    output,
                    index,
                    field: c.field.clone(),
                }),
                Some(Mismatch::OutOfTolerance(actual)) => {
                    violations.push(Violation::OutOfTolerance {
                        output,
                        index,
                        field: c.field.clone(),
                        actual,
                        expected: c.value,
                        tol: c.tol,
                    })
                }
                None => {}
            }
        }
    }
}

fn received_for<'a, T>(
    output: OutputKind,
    received: &'a Option<T>,
    request_id: impl Fn(&T) -> &String,
    collected: &Collected,
    violations: &mut Vec<Violation>,
) -> Option<&'a T> {
    let Some(received) = received else {
        violations.push(Violation::Missing { output });
        return None;
    };
    if *request_id(received) != collected.request_id {
        violations.push(Violation::RequestIdMismatch {
            output,
            expected: collected.request_id.clone(),
            actual: request_id(received).clone(),
        });
        return None;
    }
    Some(received)
}

enum Mismatch {
    NotANumber,
    OutOfTolerance(f64),
}

fn compare(actual: f64, value: f64, tol: f64) -> Option<Mismatch> {
    if actual.is_nan() || actual == -1.0 {
        Some(Mismatch::NotANumber)
    } else if (actual - value).abs() > tol {
        Some(Mismatch::OutOfTolerance(actual))
    } else {
        None
    }
}
