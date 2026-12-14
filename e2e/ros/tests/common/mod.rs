#![allow(dead_code)]

use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::thread::JoinHandle;

use e2e_check::e2e_core::{MarkOffsetSummary, MarkSummary, OutputKind};
use e2e_check::rclrs::rosidl_runtime_rs::Message;
use e2e_check::rclrs::*;
use e2e_check::Topics;
use ros_env::geometry_msgs::msg::{Point, Pose};
use ros_env::vision_interfaces::msg::{
    MarkOffset as MarkOffsetMsg, MarkOffsetResult, MaskComparison, MaskComparisonArray,
    ObjectGeometry, ObjectGeometryArray, ObjectPose, ObjectPoseArray, PoseComparison,
    PoseComparisonArray, RequestHeader,
};

pub const FOUR: [OutputKind; 4] = [
    OutputKind::MaskComparison,
    OutputKind::ObjectGeometry,
    OutputKind::ObjectPose,
    OutputKind::PoseComparison,
];

pub const FIVE: [OutputKind; 5] = [
    OutputKind::MaskComparison,
    OutputKind::ObjectGeometry,
    OutputKind::ObjectPose,
    OutputKind::PoseComparison,
    OutputKind::MarkOffset,
];

pub fn topic(prefix: &str, kind: OutputKind) -> String {
    format!("/{prefix}/{}", kind.name())
}

pub fn topics(prefix: &str, kinds: &[OutputKind]) -> Topics {
    Topics::new(kinds.iter().map(|k| (*k, topic(prefix, *k))).collect()).unwrap()
}

pub fn header(request_id: &str) -> RequestHeader {
    RequestHeader {
        request_id: request_id.into(),
        frame_id: "frame_a".into(),
        ..Default::default()
    }
}

pub fn mask_array(
    request_id: &str,
    centroid_distance: f64,
    non_overlap: i64,
) -> MaskComparisonArray {
    MaskComparisonArray {
        header: header(request_id),
        comparisons: vec![MaskComparison {
            prompt_name_a: "a".into(),
            prompt_name_b: "b".into(),
            centroid_distance,
            non_overlap_pixels: non_overlap,
            ..Default::default()
        }],
    }
}

pub fn geometry_array(request_id: &str) -> ObjectGeometryArray {
    ObjectGeometryArray {
        header: header(request_id),
        geometries: vec![ObjectGeometry {
            prompt_name: "a".into(),
            centroid: Point {
                x: 0.1,
                y: 0.2,
                z: 0.8,
            },
            ..Default::default()
        }],
    }
}

pub fn pose_array(request_id: &str) -> ObjectPoseArray {
    ObjectPoseArray {
        header: header(request_id),
        poses: vec![ObjectPose {
            prompt_name: "a".into(),
            pose: Pose {
                position: Point {
                    x: 0.1,
                    y: 0.2,
                    z: 0.8,
                },
                ..Default::default()
            },
            ..Default::default()
        }],
    }
}

pub fn pose_cmp_array(request_id: &str, distance: f64) -> PoseComparisonArray {
    PoseComparisonArray {
        header: header(request_id),
        comparisons: vec![PoseComparison {
            prompt_name: "a".into(),
            dz: distance,
            distance,
            ..Default::default()
        }],
    }
}

pub fn mark_offset_result(request_id: &str, status: u8) -> MarkOffsetResult {
    MarkOffsetResult {
        header: header(request_id),
        marks: vec![
            MarkOffsetMsg {
                prompt_name: "mark_a".into(),
                dx: 0.01,
                dy: -0.02,
                dz: 0.003,
                scale_m_per_px: 0.0005,
                feature_row_px: 120.5,
                feature_col_px: 64.25,
                dx_depth: 9.0,
                dy_depth: 9.0,
                dz_depth: 9.0,
                depth_check: 2,
            },
            MarkOffsetMsg {
                prompt_name: "mark_b".into(),
                dx: -0.5,
                dy: 0.25,
                dz: 0.0,
                scale_m_per_px: 0.001,
                feature_row_px: 10.0,
                feature_col_px: 20.0,
                ..Default::default()
            },
        ],
        status,
        reason: "reason_a".into(),
    }
}

pub fn mark_offset_summary(request_id: &str, status: u8) -> MarkOffsetSummary {
    MarkOffsetSummary {
        request_id: request_id.into(),
        status,
        reason: "reason_a".into(),
        marks: vec![
            MarkSummary {
                prompt_name: "mark_a".into(),
                dx: 0.01,
                dy: -0.02,
                dz: 0.003,
                scale_m_per_px: 0.0005,
                feature_row_px: 120.5,
                feature_col_px: 64.25,
            },
            MarkSummary {
                prompt_name: "mark_b".into(),
                dx: -0.5,
                dy: 0.25,
                dz: 0.0,
                scale_m_per_px: 0.001,
                feature_row_px: 10.0,
                feature_col_px: 20.0,
            },
        ],
    }
}

pub struct Publishers {
    pub mask: Option<Publisher<MaskComparisonArray>>,
    pub geometry: Option<Publisher<ObjectGeometryArray>>,
    pub pose: Option<Publisher<ObjectPoseArray>>,
    pub pose_cmp: Option<Publisher<PoseComparisonArray>>,
    pub mark: Option<Publisher<MarkOffsetResult>>,
}

fn publisher<T: Message>(
    node: &Node,
    prefix: &str,
    kinds: &[OutputKind],
    kind: OutputKind,
) -> Option<Publisher<T>> {
    kinds
        .contains(&kind)
        .then(|| node.create_publisher(topic(prefix, kind).as_str()).unwrap())
}

impl Publishers {
    pub fn new(node: &Node, prefix: &str, kinds: &[OutputKind]) -> Publishers {
        Publishers {
            mask: publisher(node, prefix, kinds, OutputKind::MaskComparison),
            geometry: publisher(node, prefix, kinds, OutputKind::ObjectGeometry),
            pose: publisher(node, prefix, kinds, OutputKind::ObjectPose),
            pose_cmp: publisher(node, prefix, kinds, OutputKind::PoseComparison),
            mark: publisher(node, prefix, kinds, OutputKind::MarkOffset),
        }
    }

    pub fn subscriptions(&self, kind: OutputKind) -> usize {
        fn count<T: Message>(p: &Option<Publisher<T>>) -> usize {
            p.as_ref()
                .map_or(0, |p| p.get_subscription_count().unwrap())
        }
        match kind {
            OutputKind::MaskComparison => count(&self.mask),
            OutputKind::ObjectGeometry => count(&self.geometry),
            OutputKind::ObjectPose => count(&self.pose),
            OutputKind::PoseComparison => count(&self.pose_cmp),
            OutputKind::MarkOffset => count(&self.mark),
        }
    }

    pub fn publish(&self, kind: OutputKind, request_id: &str, value: f64) {
        fn send<T: Message>(p: &Option<Publisher<T>>, msg: T) {
            if let Some(p) = p {
                p.publish(msg).unwrap();
            }
        }
        match kind {
            OutputKind::MaskComparison => send(&self.mask, mask_array(request_id, value, 340)),
            OutputKind::ObjectGeometry => send(&self.geometry, geometry_array(request_id)),
            OutputKind::ObjectPose => send(&self.pose, pose_array(request_id)),
            OutputKind::PoseComparison => send(&self.pose_cmp, pose_cmp_array(request_id, value)),
            OutputKind::MarkOffset => send(&self.mark, mark_offset_result(request_id, 0)),
        }
    }
}

pub struct Background {
    pub stop: Arc<AtomicBool>,
    pub handle: Option<JoinHandle<()>>,
}

impl Drop for Background {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}
