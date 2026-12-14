use e2e_check::e2e_core::OutputKind;
use e2e_check::{Topics, TopicsError};

fn pairs(list: &[(OutputKind, &str)]) -> Vec<(OutputKind, String)> {
    list.iter().map(|(k, t)| (*k, t.to_string())).collect()
}

#[test]
fn new_keeps_the_outputs_in_the_given_order() {
    let given = pairs(&[
        (OutputKind::MarkOffset, "/t/d"),
        (OutputKind::MaskComparison, "/t/a"),
    ]);
    let topics = Topics::new(given.clone()).expect("valid outputs");
    assert_eq!(topics.outputs(), given.as_slice());
    assert_eq!(
        topics.kinds(),
        vec![OutputKind::MarkOffset, OutputKind::MaskComparison]
    );
}

#[test]
fn new_rejects_an_empty_list() {
    assert_eq!(Topics::new(Vec::new()), Err(TopicsError::Empty));
}

#[test]
fn new_rejects_a_repeated_output() {
    let got = Topics::new(pairs(&[
        (OutputKind::MarkOffset, "/t/d"),
        (OutputKind::ObjectPose, "/t/c"),
        (OutputKind::MarkOffset, "/t/other"),
    ]));
    assert_eq!(
        got,
        Err(TopicsError::RepeatedOutput(OutputKind::MarkOffset))
    );
}

#[test]
fn new_rejects_a_repeated_topic() {
    let got = Topics::new(pairs(&[
        (OutputKind::MaskComparison, "/t/shared"),
        (OutputKind::MarkOffset, "/t/shared"),
    ]));
    assert_eq!(got, Err(TopicsError::RepeatedTopic("/t/shared".into())));
}

#[test]
fn errors_name_the_repeated_output_or_topic() {
    let output = TopicsError::RepeatedOutput(OutputKind::MarkOffset).to_string();
    assert!(output.contains("mark_offset"), "{output}");
    let topic = TopicsError::RepeatedTopic("/t/shared".into()).to_string();
    assert!(topic.contains("/t/shared"), "{topic}");
    let empty = TopicsError::Empty.to_string();
    assert!(!empty.is_empty());
}
