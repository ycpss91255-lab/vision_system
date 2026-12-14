mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use common::*;
use e2e_check::e2e_core::{Collected, OutputKind};
use e2e_check::rclrs::*;
use e2e_check::{run_and_collect, RunError, RunTarget, Topics};
use ros_env::pipeline_scheduler_msgs::srv::{Run, Run_Request, Run_Response};

fn target(prefix: &str) -> RunTarget {
    RunTarget {
        service: format!("/{prefix}/run"),
        pipeline: "pipeline_a".into(),
    }
}

fn fake_pipeline(
    name: &str,
    prefix: &str,
    kinds: &[OutputKind],
    ids: Vec<(&'static str, f64)>,
) -> Background {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let name = name.to_string();
    let prefix = prefix.to_string();
    let kinds = kinds.to_vec();
    let handle = thread::spawn(move || {
        let context = Context::default_from_env().expect("pipeline context");
        let executor = context.create_basic_executor();
        let node = executor.create_node(name.as_str()).expect("pipeline node");
        let publishers = Publishers::new(&node, &prefix, &kinds);
        while !flag.load(Ordering::SeqCst) {
            for (id, value) in &ids {
                for kind in &kinds {
                    publishers.publish(*kind, id, *value);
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

type Received = Arc<Mutex<Vec<Run_Request>>>;

fn fake_run_service(name: &str, service: &str, response: Run_Response) -> (Background, Received) {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let received: Received = Arc::new(Mutex::new(Vec::new()));
    let log = received.clone();
    let name = name.to_string();
    let service = service.to_string();
    let handle = thread::spawn(move || {
        let context = Context::default_from_env().expect("scheduler context");
        let mut executor = context.create_basic_executor();
        let node = executor.create_node(name.as_str()).expect("scheduler node");
        let _service = node
            .create_service::<Run, _>(service.as_str(), move |request: Run_Request| {
                log.lock().unwrap().push(request);
                response.clone()
            })
            .unwrap();
        while !flag.load(Ordering::SeqCst) {
            for e in executor.spin(SpinOptions::default().timeout(Duration::from_millis(50))) {
                assert!(e.is_timeout() || e.is_take_failed(), "scheduler: {e:?}");
            }
        }
    });
    (
        Background {
            stop,
            handle: Some(handle),
        },
        received,
    )
}

fn accepted(request_id: &str) -> Run_Response {
    Run_Response {
        request_id: request_id.into(),
        accepted: true,
        reason: String::new(),
    }
}

fn run_checker(
    name: &str,
    topics: &Topics,
    target: &RunTarget,
    timeout: Duration,
) -> Result<Collected, RunError> {
    let context = Context::default_from_env().expect("checker context");
    let mut executor = context.create_basic_executor();
    let node = executor.create_node(name).expect("checker node");
    run_and_collect(&mut executor, &node, topics, target, timeout)
}

#[test]
fn accepted_request_is_collected_by_the_returned_request_id() {
    let prefix = "e2e_run_accepted";
    let topics = topics(prefix, &FOUR);
    let target = target(prefix);
    let _pipeline = fake_pipeline(
        "fake_pipeline_accepted",
        prefix,
        &FIVE,
        vec![("other", 77.0), ("req-7", 12.0)],
    );
    let (_scheduler, received) = fake_run_service(
        "fake_scheduler_accepted",
        &target.service,
        accepted("req-7"),
    );

    let got = run_checker(
        "e2e_check_run_accepted",
        &topics,
        &target,
        Duration::from_secs(20),
    )
    .expect("the accepted request is collected");

    assert_eq!(got.request_id, "req-7");
    let mask = got.mask_comparison.expect("mask comparison");
    assert_eq!(mask.request_id, "req-7");
    assert_eq!(mask.items[0].centroid_distance, 12.0);
    assert_eq!(got.object_geometry.expect("geometry").request_id, "req-7");
    assert_eq!(got.object_pose.expect("pose").request_id, "req-7");
    let pose_cmp = got.pose_comparison.expect("pose comparison");
    assert_eq!(pose_cmp.request_id, "req-7");
    assert_eq!(pose_cmp.items[0].distance, 12.0);
    assert_eq!(got.mark_offset, None);

    let received = received.lock().unwrap();
    assert_eq!(received.len(), 1, "exactly one Run request");
    let request = &received[0];
    assert_eq!(request.pipeline, "pipeline_a");
    assert_eq!(
        request.outputs,
        vec![
            "mask_comparison".to_string(),
            "object_geometry".to_string(),
            "object_pose".to_string(),
            "pose_comparison".to_string(),
        ]
    );
    assert_eq!(request.deadline_ms, 0);
    assert!(request.params.is_empty());
}

#[test]
fn run_outputs_follow_the_specified_outputs_in_order() {
    let prefix = "e2e_run_order";
    let topics = topics(
        prefix,
        &[
            OutputKind::PoseComparison,
            OutputKind::MarkOffset,
            OutputKind::MaskComparison,
        ],
    );
    let target = target(prefix);
    let _pipeline = fake_pipeline(
        "fake_pipeline_order",
        prefix,
        &FIVE,
        vec![("other", 77.0), ("req-8", 12.0)],
    );
    let (_scheduler, received) =
        fake_run_service("fake_scheduler_order", &target.service, accepted("req-8"));

    let got = run_checker(
        "e2e_check_run_order",
        &topics,
        &target,
        Duration::from_secs(20),
    )
    .expect("the accepted request is collected");

    assert_eq!(got.request_id, "req-8");
    assert_eq!(got.mark_offset, Some(mark_offset_summary("req-8", 0)));
    assert_eq!(
        got.mask_comparison.expect("mask comparison").request_id,
        "req-8"
    );
    assert_eq!(
        got.pose_comparison.expect("pose comparison").request_id,
        "req-8"
    );
    assert_eq!(got.object_geometry, None);
    assert_eq!(got.object_pose, None);

    let received = received.lock().unwrap();
    assert_eq!(received.len(), 1, "exactly one Run request");
    assert_eq!(
        received[0].outputs,
        vec![
            "pose_comparison".to_string(),
            "mark_offset".to_string(),
            "mask_comparison".to_string(),
        ]
    );
}

#[test]
fn only_mark_offset_needs_a_publisher_when_it_is_the_only_output() {
    let prefix = "e2e_run_mark_only";
    let topics = topics(prefix, &[OutputKind::MarkOffset]);
    let target = target(prefix);
    let _pipeline = fake_pipeline(
        "fake_pipeline_mark_only",
        prefix,
        &[OutputKind::MarkOffset],
        vec![("other", 77.0), ("req-m", 0.0)],
    );
    let (_scheduler, received) = fake_run_service(
        "fake_scheduler_mark_only",
        &target.service,
        accepted("req-m"),
    );

    let got = run_checker(
        "e2e_check_run_mark_only",
        &topics,
        &target,
        Duration::from_secs(20),
    )
    .expect("the other outputs have no publisher and are not waited for");

    assert_eq!(got.request_id, "req-m");
    assert_eq!(got.mark_offset, Some(mark_offset_summary("req-m", 0)));
    assert_eq!(got.mask_comparison, None);
    assert_eq!(got.object_geometry, None);
    assert_eq!(got.object_pose, None);
    assert_eq!(got.pose_comparison, None);
    assert_eq!(
        received.lock().unwrap()[0].outputs,
        vec!["mark_offset".to_string()]
    );
}

#[test]
fn rejected_request_is_an_error_carrying_the_reason() {
    let prefix = "e2e_run_rejected";
    let topics = topics(prefix, &FOUR);
    let target = target(prefix);
    let _pipeline = fake_pipeline(
        "fake_pipeline_rejected",
        prefix,
        &FOUR,
        vec![("other", 77.0)],
    );
    let (_scheduler, received) = fake_run_service(
        "fake_scheduler_rejected",
        &target.service,
        Run_Response {
            request_id: String::new(),
            accepted: false,
            reason: "pipeline busy".into(),
        },
    );

    let err = run_checker(
        "e2e_check_run_rejected",
        &topics,
        &target,
        Duration::from_secs(10),
    )
    .expect_err("the scheduler rejected the request");

    match &err {
        RunError::Rejected { reason } => assert_eq!(reason, "pipeline busy"),
        other => panic!("expected a rejection, got {other:?}"),
    }
    assert!(err.to_string().contains("pipeline busy"), "{err}");
    assert_eq!(received.lock().unwrap().len(), 1);
}

#[test]
fn accepted_with_an_empty_request_id_is_an_error_without_collecting() {
    let prefix = "e2e_run_empty_id";
    let topics = topics(prefix, &FOUR);
    let target = target(prefix);
    let _pipeline = fake_pipeline(
        "fake_pipeline_empty_id",
        prefix,
        &FOUR,
        vec![("", 12.0), ("other", 77.0)],
    );
    let (_scheduler, received) =
        fake_run_service("fake_scheduler_empty_id", &target.service, accepted(""));

    let err = run_checker(
        "e2e_check_run_empty_id",
        &topics,
        &target,
        Duration::from_secs(10),
    )
    .expect_err("an empty request_id must not be collected");

    match &err {
        RunError::EmptyRequestId => {}
        other => panic!("expected an empty request_id error, got {other:?}"),
    }
    let msg = err.to_string();
    assert!(msg.contains("empty request_id"), "{msg}");
    assert_eq!(received.lock().unwrap().len(), 1);
}

#[test]
fn without_publishers_times_out_naming_unmatched_topics_and_sends_nothing() {
    let prefix = "e2e_run_unmatched";
    let topics = topics(prefix, &[OutputKind::MarkOffset, OutputKind::ObjectPose]);
    let target = target(prefix);
    let _pipeline = fake_pipeline(
        "fake_pipeline_unmatched",
        prefix,
        &[OutputKind::MaskComparison],
        vec![("other", 77.0)],
    );
    let (_scheduler, received) = fake_run_service(
        "fake_scheduler_unmatched",
        &target.service,
        accepted("req-1"),
    );

    let started = Instant::now();
    let err = run_checker(
        "e2e_check_run_unmatched",
        &topics,
        &target,
        Duration::from_secs(3),
    )
    .expect_err("no publisher matches the subscriptions");
    assert!(
        started.elapsed() < Duration::from_secs(15),
        "must give up near its timeout"
    );

    match &err {
        RunError::Unmatched { missing } => assert_eq!(missing.as_slice(), topics.outputs()),
        other => panic!("expected unmatched topics, got {other:?}"),
    }
    let msg = err.to_string();
    for (_, t) in topics.outputs() {
        assert!(msg.contains(t.as_str()), "{msg}");
    }
    assert!(!msg.contains("mask_comparison"), "{msg}");
    assert!(
        received.lock().unwrap().is_empty(),
        "no Run request may be sent"
    );
}

#[test]
fn missing_run_service_times_out() {
    let prefix = "e2e_run_no_service";
    let topics = topics(prefix, &FOUR);
    let target = target(prefix);
    let _pipeline = fake_pipeline(
        "fake_pipeline_no_service",
        prefix,
        &FOUR,
        vec![("other", 77.0)],
    );

    let started = Instant::now();
    let err = run_checker(
        "e2e_check_run_no_service",
        &topics,
        &target,
        Duration::from_secs(3),
    )
    .expect_err("no Run service exists");
    assert!(
        started.elapsed() < Duration::from_secs(15),
        "must give up near its timeout"
    );

    match &err {
        RunError::ServiceUnavailable { service } => assert_eq!(service, &target.service),
        other => panic!("expected an unavailable service, got {other:?}"),
    }
    assert!(err.to_string().contains(&target.service), "{err}");
}

type Counts = Arc<Mutex<Vec<(OutputKind, usize)>>>;

fn fake_eager_scheduler(
    name: &str,
    prefix: &str,
    wait_for: &[OutputKind],
    service: &str,
    request_id: &'static str,
) -> (Background, Counts) {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let counts: Counts = Arc::new(Mutex::new(Vec::new()));
    let log = counts.clone();
    let name = name.to_string();
    let prefix = prefix.to_string();
    let wait_for = wait_for.to_vec();
    let service = service.to_string();
    let handle = thread::spawn(move || {
        let context = Context::default_from_env().expect("scheduler context");
        let mut executor = context.create_basic_executor();
        let node = executor.create_node(name.as_str()).expect("scheduler node");
        let publishers = Publishers::new(&node, &prefix, &FIVE);
        let _service = node
            .create_service::<Run, _>(service.as_str(), move |_request: Run_Request| {
                let deadline = Instant::now() + Duration::from_secs(5);
                while wait_for.iter().any(|k| publishers.subscriptions(*k) == 0) {
                    assert!(
                        Instant::now() < deadline,
                        "scheduler publishers never saw the checker"
                    );
                    thread::sleep(Duration::from_millis(10));
                }
                thread::sleep(Duration::from_millis(200));
                *log.lock().unwrap() = FIVE
                    .into_iter()
                    .map(|k| (k, publishers.subscriptions(k)))
                    .collect();
                for kind in FIVE {
                    publishers.publish(kind, request_id, 12.0);
                }
                thread::sleep(Duration::from_millis(200));
                accepted(request_id)
            })
            .unwrap();
        while !flag.load(Ordering::SeqCst) {
            for e in executor.spin(SpinOptions::default().timeout(Duration::from_millis(50))) {
                assert!(e.is_timeout() || e.is_take_failed(), "scheduler: {e:?}");
            }
        }
    });
    (
        Background {
            stop,
            handle: Some(handle),
        },
        counts,
    )
}

#[test]
fn outputs_published_before_the_response_arrives_are_still_collected() {
    let prefix = "e2e_run_eager";
    let topics = topics(prefix, &FOUR);
    let target = target(prefix);
    let (_scheduler, _counts) = fake_eager_scheduler(
        "fake_scheduler_eager",
        prefix,
        &FOUR,
        &target.service,
        "req-9",
    );

    let got = run_checker(
        "e2e_check_run_eager",
        &topics,
        &target,
        Duration::from_secs(5),
    )
    .expect("outputs sent before the Run response are kept");

    assert_eq!(got.request_id, "req-9");
    assert_eq!(
        got.mask_comparison.expect("mask comparison").request_id,
        "req-9"
    );
    assert_eq!(
        got.pose_comparison.expect("pose comparison").request_id,
        "req-9"
    );
}

#[test]
fn only_the_specified_outputs_are_subscribed() {
    let prefix = "e2e_run_subscribed";
    let specified = [OutputKind::MarkOffset, OutputKind::ObjectGeometry];
    let topics = topics(prefix, &specified);
    let target = target(prefix);
    let (_scheduler, counts) = fake_eager_scheduler(
        "fake_scheduler_subscribed",
        prefix,
        &specified,
        &target.service,
        "req-s",
    );

    let got = run_checker(
        "e2e_check_run_subscribed",
        &topics,
        &target,
        Duration::from_secs(10),
    )
    .expect("the specified outputs are collected");

    assert_eq!(got.request_id, "req-s");
    assert_eq!(got.mark_offset, Some(mark_offset_summary("req-s", 0)));
    assert_eq!(
        got.object_geometry.expect("object geometry").request_id,
        "req-s"
    );
    assert_eq!(got.mask_comparison, None);
    assert_eq!(got.object_pose, None);
    assert_eq!(got.pose_comparison, None);

    let counts = counts.lock().unwrap();
    for (kind, count) in counts.iter() {
        if specified.contains(kind) {
            assert_eq!(*count, 1, "{kind} must be subscribed once");
        } else {
            assert_eq!(*count, 0, "{kind} must not be subscribed");
        }
    }
    assert_eq!(counts.len(), FIVE.len());
}
