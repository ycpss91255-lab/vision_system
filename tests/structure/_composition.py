import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[2]
DEV_ENV = ROOT / "versions" / "dev.env"
MULTI_TOML = ROOT / ".multi.toml"

COMPOSITION = frozenset({
    "pipeline_scheduler",
    "vision_preprocess",
    "seggpt-rs",
    "vision_segmentation",
    "vision_depth",
    "mask_compare",
    "object_pose",
    "pose_compare",
    "visualizer",
    "realsense_ros2",
})

KEY_RE = re.compile(r"^[A-Z][A-Z0-9_]*_TAG$")
DEV_TAG_RE = re.compile(r"^(0\.0\.0|v[0-9]+\.[0-9]+\.[0-9]+(-rc[0-9]+)?)$")
SEMVER_ANYWHERE_RE = re.compile(r"[0-9]+\.[0-9]+\.[0-9]+")


def tag_key(repo: str) -> str:
    return repo.upper().replace("-", "_") + "_TAG"


def parse_env(path):
    entries = []
    for n, raw in enumerate(path.read_text().splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if "=" not in line:
            entries.append((n, None, raw))
            continue
        key, value = line.split("=", 1)
        entries.append((n, key, value))
    return entries


def env_keys(path):
    return {k for _, k, _ in parse_env(path) if k}
