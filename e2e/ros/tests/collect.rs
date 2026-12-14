mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use common::*;
use e2e_check::e2e_core::{Collected, OutputKind};
use e2e_check::rclrs::*;
use e2e_check::{collect, convert, CollectError, Topics};

#[test]
fn a_mark_offset_result_converts_to_the_summary() {
    assert_eq!(
        convert::mark_offset(&mark_offset_result("r1", 3)),
        mark_offset_summary("r1", 3)
    );
}

struct Script {
    distractor_r0: bool,
    other_complete: bool,
    r1: Vec<OutputKind>,
    r1_mask_again: Option<f64>,
}

fn feeder(name: &str, prefix: &str, script: Script) -> Background {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let name = name.to_string();
    let prefix = prefix.to_string();
    let handle = thread::spawn(move || {
        let context = Context::default_from_env().expect("feeder context");
        let executor = context.create_basic_executor();
        let node = executor.create_node(name.as_str()).expect("feeder node");
        let publishers = Publishers::new(&node, &prefix, &FIVE);
        if script.r1_mask_again.is_some() {
            while !flag.load(Ordering::SeqCst)
                && script.r1.iter().any(|k| publishers.subscriptions(*k) == 0)
            {
                thread::sleep(Duration::from_millis(20));
            }
            thread::sleep(Duration::from_millis(500));
        }
        while !flag.load(Ordering::SeqCst) {
            if script.distractor_r0 {
                publishers.publish(OutputKind::MaskComparison, "r0", 99.0);
                publishers
                    .mark
                    .as_ref()
                    .unwrap()
                    .publish(mark_offset_result("r0", 5))
                    .unwrap();
            }
            if script.other_complete {
                for kind in FIVE {
                    publishers.publish(kind, "other", 77.0);
                }
            }
            for kind in &script.r1 {
                publishers.publish(*kind, "r1", 12.0);
                if let (OutputKind::MaskComparison, Some(again)) = (kind, script.r1_mask_again) {
                    publishers
                        .mask
                        .as_ref()
                        .unwrap()
                        .publish(mask_array("r1", again, 9900))
                        .unwrap();
                }
            }
            thread::sleep(Duration::from_millis(100));
        }
    });
    Background {
        stop,
        handle: Some(handle),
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
    let prefix = "e2e_collect_complete";
    let topics = topics(prefix, &FOUR);
    let _feeder = feeder(
        "fake_pipeline_complete",
        prefix,
        Script {
            distractor_r0: true,
            other_complete: false,
            r1: FOUR.to_vec(),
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
    assert_eq!(pose_cmp.items[0].distance, 12.0);
    assert_eq!(got.mark_offset, None);
}

#[test]
fn collects_only_the_specified_mark_offset_output() {
    let prefix = "e2e_collect_mark_only";
    let topics = topics(prefix, &[OutputKind::MarkOffset]);
    let _feeder = feeder(
        "fake_pipeline_mark_only",
        prefix,
        Script {
            distractor_r0: true,
            other_complete: false,
            r1: vec![OutputKind::MaskComparison, OutputKind::MarkOffset],
            r1_mask_again: None,
        },
    );

    let got = run_checker(
        "e2e_check_mark_only",
        &topics,
        "r1",
        Duration::from_secs(20),
    )
    .expect("the only specified output of r1 was published");

    assert_eq!(got.request_id, "r1");
    assert_eq!(got.mark_offset, Some(mark_offset_summary("r1", 0)));
    assert_eq!(got.mask_comparison, None);
    assert_eq!(got.object_geometry, None);
    assert_eq!(got.object_pose, None);
    assert_eq!(got.pose_comparison, None);
}

#[test]
fn times_out_naming_the_missing_topic() {
    let prefix = "e2e_collect_timeout";
    let topics = topics(prefix, &FOUR);
    let _feeder = feeder(
        "fake_pipeline_timeout",
        prefix,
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

    let pose_cmp_topic = topic(prefix, OutputKind::PoseComparison);
    match &err {
        CollectError::Timeout {
            request_id,
            missing,
        } => {
            assert_eq!(request_id, "r1");
            assert_eq!(
                missing,
                &vec![(OutputKind::PoseComparison, pose_cmp_topic.clone())]
            );
        }
        other => panic!("expected a timeout, got {other:?}"),
    }
    let msg = err.to_string();
    assert!(msg.contains(&pose_cmp_topic), "{msg}");
    assert!(
        !msg.contains(&topic(prefix, OutputKind::ObjectPose)),
        "{msg}"
    );
}

#[test]
fn times_out_naming_only_the_missing_specified_output() {
    let prefix = "e2e_collect_mark_missing";
    let topics = topics(prefix, &[OutputKind::ObjectPose, OutputKind::MarkOffset]);
    let _feeder = feeder(
        "fake_pipeline_mark_missing",
        prefix,
        Script {
            distractor_r0: true,
            other_complete: false,
            r1: vec![OutputKind::ObjectPose],
            r1_mask_again: None,
        },
    );

    let started = Instant::now();
    let err = run_checker(
        "e2e_check_mark_missing",
        &topics,
        "r1",
        Duration::from_secs(3),
    )
    .expect_err("mark offset of r1 is never published");
    assert!(
        started.elapsed() < Duration::from_secs(15),
        "collect must give up near its timeout"
    );

    let mark_topic = topic(prefix, OutputKind::MarkOffset);
    match &err {
        CollectError::Timeout {
            request_id,
            missing,
        } => {
            assert_eq!(request_id, "r1");
            assert_eq!(missing, &vec![(OutputKind::MarkOffset, mark_topic.clone())]);
        }
        other => panic!("expected a timeout, got {other:?}"),
    }
    let msg = err.to_string();
    assert!(msg.contains(&mark_topic), "{msg}");
    assert!(!msg.contains("mask_comparison"), "{msg}");
}

#[test]
fn returns_the_requested_id_when_another_id_is_also_complete() {
    let prefix = "e2e_collect_targeted";
    let topics = topics(prefix, &FIVE);
    let _feeder = feeder(
        "fake_pipeline_targeted",
        prefix,
        Script {
            distractor_r0: false,
            other_complete: true,
            r1: FIVE.to_vec(),
            r1_mask_again: None,
        },
    );

    let got = run_checker("e2e_check_targeted", &topics, "r1", Duration::from_secs(20))
        .expect("all five outputs of r1 were published");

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
    assert_eq!(pose_cmp.items[0].distance, 12.0);
    assert_eq!(got.mark_offset, Some(mark_offset_summary("r1", 0)));
}

#[test]
fn times_out_naming_every_specified_topic_when_only_another_id_arrives() {
    let prefix = "e2e_collect_other_only";
    let topics = topics(prefix, &FIVE);
    let _feeder = feeder(
        "fake_pipeline_other_only",
        prefix,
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
            assert_eq!(missing.as_slice(), topics.outputs());
        }
        other => panic!("expected a timeout, got {other:?}"),
    }
    let msg = err.to_string();
    for (_, t) in topics.outputs() {
        assert!(msg.contains(t.as_str()), "{msg}");
    }
}

#[test]
fn keeps_the_first_message_when_an_output_arrives_twice() {
    let prefix = "e2e_collect_first_wins";
    let topics = topics(prefix, &FOUR);
    let _feeder = feeder(
        "fake_pipeline_first_wins",
        prefix,
        Script {
            distractor_r0: false,
            other_complete: false,
            r1: FOUR.to_vec(),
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
