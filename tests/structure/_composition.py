"""Shared constants for the structure tests of vision_system#3."""

import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[2]
DEV_ENV = ROOT / "versions" / "dev.env"
MULTI_TOML = ROOT / ".multi.toml"

# Composition list of the first release.
# Source: SYSTEM.md S5, as corrected by the table in ycpss91255-lab/multi_run#40.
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
SEMVER_RE = re.compile(r"^\d+\.\d+\.\d+$")
SEMVER_ANYWHERE_RE = re.compile(r"\d+\.\d+\.\d+")


def tag_key(repo: str) -> str:
    """Repo name -> versions/*.env key: upper-case, '-' -> '_', suffix _TAG."""
    return repo.upper().replace("-", "_") + "_TAG"


def parse_env(path):
    """Return list of (lineno, key, value) for non-blank, non-comment lines.

    Lines that are not KEY=VALUE are returned with key=None and value=raw line.
    """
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
