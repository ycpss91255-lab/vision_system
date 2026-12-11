use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use e2e_check::e2e_core::{Collected, OutputKind};
use e2e_check::rclrs::*;
use e2e_check::{run_and_collect, RunError, RunTarget, Topics};
use ros_env::pipeline_scheduler_msgs::srv::{Run, Run_Request, Run_Response};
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

fn target(prefix: &str) -> RunTarget {
    RunTarget {
        service: format!("/{prefix}/run"),
        pipeline: "vision_v1".into(),
    }
}

fn header(request_id: &str) -> RequestHeader {
    RequestHeader {
        request_id: request_id.into(),
        ..Default::default()
    }
}

fn mask_array(request_id: &str, centroid_distance: f64) -> MaskComparisonArray {
    MaskComparisonArray {
        header: header(request_id),
        comparisons: vec![MaskComparison {
            prompt_name_a: "a".into(),
            prompt_name_b: "b".into(),
            centroid_distance,
            ..Default::default()
        }],
    }
}

fn geometry_array(request_id: &str) -> ObjectGeometryArray {
    ObjectGeometryArray {
        header: header(request_id),
        geometries: vec![ObjectGeometry {
            prompt_name: "a".into(),
            ..Default::default()
        }],
    }
}

fn pose_array(request_id: &str) -> ObjectPoseArray {
    ObjectPoseArray {
        header: header(request_id),
        poses: vec![ObjectPose {
            prompt_name: "a".into(),
            ..Default::default()
        }],
    }
}

fn pose_cmp_array(request_id: &str, distance: f64) -> PoseComparisonArray {
    PoseComparisonArray {
        header: header(request_id),
        comparisons: vec![PoseComparison {
            prompt_name: "a".into(),
            distance,
            ..Default::default()
        }],
    }
}

struct Background {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Drop for Background {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn fake_pipeline(name: &str, topics: Topics, ids: Vec<(&'static str, f64)>) -> Background {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let name = name.to_string();
    let handle = thread::spawn(move || {
        let context = Context::default_from_env().expect("pipeline context");
        let executor = context.create_basic_executor();
        let node = executor.create_node(name.as_str()).expect("pipeline node");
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
        while !flag.load(Ordering::SeqCst) {
            for (id, value) in &ids {
                mask.publish(mask_array(id, *value)).unwrap();
                geometry.publish(geometry_array(id)).unwrap();
                pose.publish(pose_array(id)).unwrap();
                pose_cmp.publish(pose_cmp_array(id, *value)).unwrap();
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
    let topics = topics("e2e_run_accepted");
    let target = target("e2e_run_accepted");
    let _pipeline = fake_pipeline(
        "fake_pipeline_accepted",
        topics.clone(),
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

    let received = received.lock().unwrap();
    assert_eq!(received.len(), 1, "exactly one Run request");
    let request = &received[0];
    assert_eq!(request.pipeline, "vision_v1");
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
fn rejected_request_is_an_error_carrying_the_reason() {
    let topics = topics("e2e_run_rejected");
    let target = target("e2e_run_rejected");
    let _pipeline = fake_pipeline(
        "fake_pipeline_rejected",
        topics.clone(),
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
    let topics = topics("e2e_run_empty_id");
    let target = target("e2e_run_empty_id");
    let _pipeline = fake_pipeline(
        "fake_pipeline_empty_id",
        topics.clone(),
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
    let topics = topics("e2e_run_unmatched");
    let target = target("e2e_run_unmatched");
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
        RunError::Unmatched { missing } => assert_eq!(
            missing,
            &OutputKind::ALL
                .into_iter()
                .map(|k| (k, topics.get(k).to_string()))
                .collect::<Vec<_>>()
        ),
        other => panic!("expected unmatched topics, got {other:?}"),
    }
    let msg = err.to_string();
    for kind in OutputKind::ALL {
        assert!(msg.contains(topics.get(kind)), "{msg}");
    }
    assert!(
        received.lock().unwrap().is_empty(),
        "no Run request may be sent"
    );
}

#[test]
fn missing_run_service_times_out() {
    let topics = topics("e2e_run_no_service");
    let target = target("e2e_run_no_service");
    let _pipeline = fake_pipeline(
        "fake_pipeline_no_service",
        topics.clone(),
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

fn fake_eager_scheduler(
    name: &str,
    topics: Topics,
    service: &str,
    request_id: &'static str,
) -> Background {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let name = name.to_string();
    let service = service.to_string();
    let handle = thread::spawn(move || {
        let context = Context::default_from_env().expect("scheduler context");
        let mut executor = context.create_basic_executor();
        let node = executor.create_node(name.as_str()).expect("scheduler node");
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
        let _service = node
            .create_service::<Run, _>(service.as_str(), move |_request: Run_Request| {
                let deadline = Instant::now() + Duration::from_secs(5);
                loop {
                    let counts = [
                        mask.get_subscription_count().unwrap(),
                        geometry.get_subscription_count().unwrap(),
                        pose.get_subscription_count().unwrap(),
                        pose_cmp.get_subscription_count().unwrap(),
                    ];
                    if counts.iter().all(|c| *c >= 1) {
                        break;
                    }
                    assert!(
                        Instant::now() < deadline,
                        "scheduler publishers never saw the checker: {counts:?}"
                    );
                    thread::sleep(Duration::from_millis(10));
                }
                mask.publish(mask_array(request_id, 12.0)).unwrap();
                geometry.publish(geometry_array(request_id)).unwrap();
                pose.publish(pose_array(request_id)).unwrap();
                pose_cmp.publish(pose_cmp_array(request_id, 12.0)).unwrap();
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
    Background {
        stop,
        handle: Some(handle),
    }
}

#[test]
fn outputs_published_before_the_response_arrives_are_still_collected() {
    let topics = topics("e2e_run_eager");
    let target = target("e2e_run_eager");
    let _scheduler = fake_eager_scheduler(
        "fake_scheduler_eager",
        topics.clone(),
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
