#![allow(dead_code)]

use e2e_core::*;

pub const FOUR_LINE_OUTPUTS: &[OutputKind] = &[
    OutputKind::MaskComparison,
    OutputKind::ObjectGeometry,
    OutputKind::ObjectPose,
    OutputKind::PoseComparison,
];

pub fn mask(centroid_distance: f64, non_overlap_pixels: i64) -> MaskComparisonSummary {
    MaskComparisonSummary {
        prompt_name_a: "a".into(),
        prompt_name_b: "b".into(),
        centroid_dx: 0.0,
        centroid_dy: centroid_distance,
        centroid_distance,
        boundary_hausdorff: 3.0,
        boundary_gap: 1.0,
        non_overlap_pixels,
        overlap_pixels: 1000,
    }
}

pub fn geometry() -> ObjectGeometrySummary {
    ObjectGeometrySummary {
        prompt_name: "a".into(),
        centroid_x: 0.1,
        centroid_y: 0.2,
        centroid_z: 0.8,
        plane_inlier_ratio: 0.95,
        plane_rmse: 0.002,
    }
}

pub fn pose() -> ObjectPoseSummary {
    ObjectPoseSummary {
        prompt_name: "a".into(),
        position_x: 0.1,
        position_y: 0.2,
        position_z: 0.8,
    }
}

pub fn pose_cmp(distance: f64) -> PoseComparisonSummary {
    PoseComparisonSummary {
        prompt_name: "a".into(),
        dx: 0.0,
        dy: 0.0,
        dz: distance,
        distance,
    }
}

pub fn out<T>(request_id: &str, items: Vec<T>) -> Option<Output<T>> {
    Some(Output {
        request_id: request_id.into(),
        items,
    })
}

pub fn collected_ok() -> Collected {
    Collected {
        request_id: "r1".into(),
        mask_comparison: out("r1", vec![mask(12.0, 340)]),
        object_geometry: out("r1", vec![geometry()]),
        object_pose: out("r1", vec![pose()]),
        pose_comparison: out("r1", vec![pose_cmp(0.05)]),
        mark_offset: None,
    }
}

pub fn fc(output: OutputKind, field: &str, value: f64, tol: f64) -> FieldCheck {
    FieldCheck {
        output,
        field: field.into(),
        value,
        tol,
    }
}

pub fn expected() -> Expected {
    Expected {
        checks: vec![
            fc(OutputKind::MaskComparison, "centroid_distance", 12.0, 1.0),
            fc(
                OutputKind::MaskComparison,
                "non_overlap_pixels",
                340.0,
                10.0,
            ),
            fc(OutputKind::PoseComparison, "distance", 0.05, 0.005),
        ],
        ..Expected::default()
    }
}

pub fn mark(prompt_name: &str, dx: f64) -> MarkSummary {
    MarkSummary {
        prompt_name: prompt_name.into(),
        dx,
        dy: -0.02,
        dz: 0.003,
        scale_m_per_px: 0.0005,
        feature_row_px: 240.0,
        feature_col_px: 320.0,
    }
}

pub fn mark_offset(
    request_id: &str,
    status: u8,
    marks: Vec<MarkSummary>,
) -> Option<MarkOffsetSummary> {
    Some(MarkOffsetSummary {
        request_id: request_id.into(),
        status,
        reason: "synthetic reason".into(),
        marks,
    })
}

pub fn mark_only(mark_offset: Option<MarkOffsetSummary>) -> Collected {
    Collected {
        request_id: "r1".into(),
        mask_comparison: None,
        object_geometry: None,
        object_pose: None,
        pose_comparison: None,
        mark_offset,
    }
}

pub fn mc(prompt_name: &str, field: &str, value: f64, tol: f64) -> MarkCheck {
    MarkCheck {
        prompt_name: prompt_name.into(),
        field: field.into(),
        value,
        tol,
    }
}

pub fn mark_expected(status: Option<u8>, marks: Vec<MarkCheck>) -> Expected {
    Expected {
        mark_offset: MarkOffsetExpected {
            status,
            marks,
            ..MarkOffsetExpected::default()
        },
        ..Expected::default()
    }
}
