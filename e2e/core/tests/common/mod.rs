//! Known-answer fixtures shared by the core tests.
#![allow(dead_code)]

use e2e_core::*;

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

/// All four outputs of request "r1", every value inside `expected()`.
pub fn collected_ok() -> Collected {
    Collected {
        request_id: "r1".into(),
        mask_comparison: out("r1", vec![mask(12.0, 340)]),
        object_geometry: out("r1", vec![geometry()]),
        object_pose: out("r1", vec![pose()]),
        pose_comparison: out("r1", vec![pose_cmp(0.05)]),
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

/// centroid_distance 12±1, non_overlap_pixels 340±10, distance 0.05±0.005.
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
    }
}
