#!/usr/bin/env bash
# Runs inside the e2e image: build e2e_check with colcon next to
# vision_interfaces, run every Rust test of the e2e workspace, then lint
# it (rustfmt check, clippy with warnings as errors).
# /src/e2e is the repo's e2e/ mounted read-only; everything written stays
# in the container.
set -euo pipefail

src="${1:-/src/e2e}"
ws="${E2E_WS:-/ws}"

rm -rf "${ws}/src/e2e"
# Fresh mtimes: the image pre-built stub sources of the same paths, and
# preserved (older) timestamps would make cargo reuse those stub builds.
cp -R "${src}" "${ws}/src/e2e"

# ROS setup scripts read unset variables.
set +u
# shellcheck disable=SC1091
source /opt/ros/humble/setup.bash
# shellcheck disable=SC1091
source "${ws}/install/setup.bash"
set -u

cd "${ws}"
echo "== colcon build e2e_check"
colcon build --base-paths src --packages-select e2e_check --event-handlers console_direct+

echo "== cargo test (e2e_core, e2e_check)"
cargo test --workspace --locked --no-fail-fast --manifest-path "${ws}/src/e2e/Cargo.toml"

echo "== cargo fmt --check"
cargo fmt --all --check --manifest-path "${ws}/src/e2e/Cargo.toml"

echo "== cargo clippy (warnings are errors)"
cargo clippy --workspace --all-targets --locked --manifest-path "${ws}/src/e2e/Cargo.toml" -- -D warnings
