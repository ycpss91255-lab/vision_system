#!/usr/bin/env bash
set -euo pipefail

src="${1:-/src/e2e}"
ws="${E2E_WS:-/ws}"

rm -rf "${ws}/src/e2e"
cp -R "${src}" "${ws}/src/e2e"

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
