use std::fs;
use std::path::Path;

#[test]
fn readme_documents_usage_and_local_only_images() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md");
    let text = fs::read_to_string(&path).unwrap_or_default();
    for option in [
        "--input",
        "--topic",
        "--rate-hz",
        "--frame-id",
        "--camera-info",
        "--camera-info-topic",
    ] {
        assert!(text.contains(option), "README does not mention {option}");
    }
    assert!(
        text.contains("只放本機"),
        "README lacks the local-only reminder"
    );
}
