use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use e2e_check::e2e_core::{Collected, OutputKind};
use e2e_check::rclrs::*;
use e2e_check::{collect, CollectError, Topics};
use ros_env::geometry_msgs::msg::{Point, Pose};
use ros_env::vision_interfaces::msg::{
    MaskComparison, MaskComparisonArray, ObjectGeometry, ObjectGeometryArray, ObjectPose,
    ObjectPoseArray, PoseComparison, PoseComparisonArray, RequestHeader,
};

fn topics(prefix: &str) -> Topics {
    Topics {
        mask_comparison: format!("/{prefix}/mask_comparisons"),
        object_geometry: format!("/{prefix}/object_geometries"),
        object_pose: format!("/{prefix}/object_poses"),
        pose_comparison: format!("/{prefix}/pose_comparisons"),
    }
}

fn header(request_id: &str) -> RequestHeader {
    RequestHeader {
        request_id: request_id.into(),
        frame_id: "camera_color_optical_frame".into(),
        ..Default::default()
    }
}

fn mask_array(request_id: &str, centroid_distance: f64, non_overlap: i64) -> MaskComparisonArray {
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

fn geometry_array(request_id: &str) -> ObjectGeometryArray {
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

fn pose_array(request_id: &str) -> ObjectPoseArray {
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

fn pose_cmp_array(request_id: &str, distance: f64) -> PoseComparisonArray {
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

struct Script {
    distractor_r0: bool,
    other_complete: bool,
    r1: Vec<OutputKind>,
    r1_mask_again: Option<f64>,
}

struct Feeder {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Feeder {
    fn start(name: &str, topics: Topics, script: Script) -> Feeder {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let name = name.to_string();
        let handle = thread::spawn(move || {
            let context = Context::default_from_env().expect("feeder context");
            let executor = context.create_basic_executor();
            let node = executor.create_node(name.as_str()).expect("feeder node");
            let mask = node
                .create_publisher::<MaskComparisonArray>(topics.mask_comparison.as_str())
                .unwrap();
            let geometry = node
                .create_publisher::<ObjectGeometryArray>(topics.object_geometry.as_str())
                .unwrap();
            let pose = node
                .create_publisher::<ObjectPoseArray>(topics.object_pose.as_str())
                .unwrap();
            let pose_cmp = node
                .create_publisher::<PoseComparisonArray>(topics.pose_comparison.as_str())
                .unwrap();
            if script.r1_mask_again.is_some() {
                while !flag.load(Ordering::SeqCst)
                    && [
                        mask.get_subscription_count().unwrap(),
                        geometry.get_subscription_count().unwrap(),
                        pose.get_subscription_count().unwrap(),
                        pose_cmp.get_subscription_count().unwrap(),
                    ]
                    .contains(&0)
                {
                    thread::sleep(Duration::from_millis(20));
                }
                thread::sleep(Duration::from_millis(500));
            }
            while !flag.load(Ordering::SeqCst) {
                if script.distractor_r0 {
                    mask.publish(mask_array("r0", 99.0, 9999)).unwrap();
                }
                if script.other_complete {
                    mask.publish(mask_array("other", 77.0, 7777)).unwrap();
                    geometry.publish(geometry_array("other")).unwrap();
                    pose.publish(pose_array("other")).unwrap();
                    pose_cmp.publish(pose_cmp_array("other", 0.7)).unwrap();
                }
                for kind in &script.r1 {
                    match kind {
                        OutputKind::MaskComparison => {
                            mask.publish(mask_array("r1", 12.0, 340)).unwrap();
                            if let Some(again) = script.r1_mask_again {
                                mask.publish(mask_array("r1", again, 9900)).unwrap();
                            }
                        }
                        OutputKind::ObjectGeometry => {
                            geometry.publish(geometry_array("r1")).unwrap()
                        }
                        OutputKind::ObjectPose => pose.publish(pose_array("r1")).unwrap(),
                        OutputKind::PoseComparison => {
                            pose_cmp.publish(pose_cmp_array("r1", 0.05)).unwrap()
                        }
                        OutputKind::MarkOffset => unreachable!(),
                    }
                }
                thread::sleep(Duration::from_millis(100));
            }
        });
        Feeder {
            stop,
            handle: Some(handle),
        }
    }
}

impl Drop for Feeder {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn run_checker(
    name: &str,
    topics: &Topics,
    request_id: &str,
    timeout: Duration,
) -> Result<Collected, CollectError> {
    let context = Context::default_from_env().expect("checker context");
    let mut executor = context.create_basic_executor();
    let node = executor.create_node(name).expect("checker node");
    collect(&mut executor, &node, topics, request_id, timeout)
}

#[test]
fn returns_the_complete_request_and_ignores_the_distractor() {
    let topics = topics("e2e_collect_complete");
    let _feeder = Feeder::start(
        "fake_pipeline_complete",
        topics.clone(),
        Script {
            distractor_r0: true,
            other_complete: false,
            r1: OutputKind::ALL.to_vec(),
            r1_mask_again: None,
        },
    );

    let got = run_checker("e2e_check_complete", &topics, "r1", Duration::from_secs(20))
        .expect("all four outputs of r1 were published");

    assert_eq!(got.request_id, "r1");
    let mask = got.mask_comparison.expect("mask comparison");
    assert_eq!(mask.request_id, "r1");
    assert_eq!(mask.items.len(), 1);
    assert_eq!(mask.items[0].centroid_distance, 12.0);
    assert_eq!(mask.items[0].non_overlap_pixels, 340);
    let geometry = got.object_geometry.expect("object geometry");
    assert_eq!(geometry.request_id, "r1");
    assert_eq!(geometry.items[0].centroid_z, 0.8);
    let pose = got.object_pose.expect("object pose");
    assert_eq!(pose.request_id, "r1");
    assert_eq!(pose.items[0].position_x, 0.1);
    let pose_cmp = got.pose_comparison.expect("pose comparison");
    assert_eq!(pose_cmp.request_id, "r1");
    assert_eq!(pose_cmp.items[0].distance, 0.05);
}

#[test]
fn times_out_naming_the_missing_topic() {
    let topics = topics("e2e_collect_timeout");
    let _feeder = Feeder::start(
        "fake_pipeline_timeout",
        topics.clone(),
        Script {
            distractor_r0: false,
            other_complete: false,
            r1: vec![
                OutputKind::MaskComparison,
                OutputKind::ObjectGeometry,
                OutputKind::ObjectPose,
            ],
            r1_mask_again: None,
        },
    );

    let started = Instant::now();
    let err = run_checker("e2e_check_timeout", &topics, "r1", Duration::from_secs(3))
        .expect_err("pose comparison is never published");
    assert!(
        started.elapsed() < Duration::from_secs(15),
        "collect must give up near its timeout"
    );

    match &err {
        CollectError::Timeout {
            request_id,
            missing,
        } => {
            assert_eq!(request_id, "r1");
            assert_eq!(
                missing,
                &vec![(OutputKind::PoseComparison, topics.pose_comparison.clone())]
            );
        }
        other => panic!("expected a timeout, got {other:?}"),
    }
    let msg = err.to_string();
    assert!(msg.contains(&topics.pose_comparison), "{msg}");
    assert!(!msg.contains(&topics.object_pose), "{msg}");
}

#[test]
fn returns_the_requested_id_when_another_id_is_also_complete() {
    let topics = topics("e2e_collect_targeted");
    let _feeder = Feeder::start(
        "fake_pipeline_targeted",
        topics.clone(),
        Script {
            distractor_r0: false,
            other_complete: true,
            r1: OutputKind::ALL.to_vec(),
            r1_mask_again: None,
        },
    );

    let got = run_checker("e2e_check_targeted", &topics, "r1", Duration::from_secs(20))
        .expect("all four outputs of r1 were published");

    assert_eq!(got.request_id, "r1");
    let mask = got.mask_comparison.expect("mask comparison");
    assert_eq!(mask.request_id, "r1");
    assert_eq!(mask.items[0].centroid_distance, 12.0);
    assert_eq!(
        got.object_geometry.expect("object geometry").request_id,
        "r1"
    );
    assert_eq!(got.object_pose.expect("object pose").request_id, "r1");
    let pose_cmp = got.pose_comparison.expect("pose comparison");
    assert_eq!(pose_cmp.request_id, "r1");
    assert_eq!(pose_cmp.items[0].distance, 0.05);
}

#[test]
fn times_out_naming_all_four_topics_when_only_another_id_arrives() {
    let topics = topics("e2e_collect_other_only");
    let _feeder = Feeder::start(
        "fake_pipeline_other_only",
        topics.clone(),
        Script {
            distractor_r0: false,
            other_complete: true,
            r1: vec![],
            r1_mask_again: None,
        },
    );

    let started = Instant::now();
    let err = run_checker(
        "e2e_check_other_only",
        &topics,
        "r1",
        Duration::from_secs(3),
    )
    .expect_err("r1 is never published");
    assert!(
        started.elapsed() < Duration::from_secs(15),
        "collect must give up near its timeout"
    );

    match &err {
        CollectError::Timeout {
            request_id,
            missing,
        } => {
            assert_eq!(request_id, "r1");
            assert_eq!(
                missing,
                &OutputKind::ALL
                    .into_iter()
                    .map(|k| (k, topics.get(k).to_string()))
                    .collect::<Vec<_>>()
            );
        }
        other => panic!("expected a timeout, got {other:?}"),
    }
    let msg = err.to_string();
    for kind in OutputKind::ALL {
        assert!(msg.contains(topics.get(kind)), "{msg}");
    }
}

#[test]
fn keeps_the_first_message_when_an_output_arrives_twice() {
    let topics = topics("e2e_collect_first_wins");
    let _feeder = Feeder::start(
        "fake_pipeline_first_wins",
        topics.clone(),
        Script {
            distractor_r0: false,
            other_complete: false,
            r1: OutputKind::ALL.to_vec(),
            r1_mask_again: Some(99.0),
        },
    );

    let got = run_checker(
        "e2e_check_first_wins",
        &topics,
        "r1",
        Duration::from_secs(20),
    )
    .expect("all four outputs of r1 were published");

    assert_eq!(got.request_id, "r1");
    let mask = got.mask_comparison.expect("mask comparison");
    assert_eq!(mask.request_id, "r1");
    assert_eq!(mask.items.len(), 1);
    assert_eq!(mask.items[0].centroid_distance, 12.0);
    assert_eq!(mask.items[0].non_overlap_pixels, 340);
    assert_eq!(
        got.object_geometry.expect("object geometry").request_id,
        "r1"
    );
    assert_eq!(got.object_pose.expect("object pose").request_id, "r1");
    assert_eq!(
        got.pose_comparison.expect("pose comparison").request_id,
        "r1"
    );
}
