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
echo "== cargo fmt --check"
cargo fmt --all --check --manifest-path "${ws}/src/e2e/Cargo.toml"

echo "== cargo clippy (warnings are errors)"
cargo clippy --workspace --all-targets --locked --manifest-path "${ws}/src/e2e/Cargo.toml" -- -D warnings
