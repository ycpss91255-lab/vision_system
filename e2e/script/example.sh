#!/usr/bin/env bash
set -eo pipefail
source /opt/ros/humble/setup.bash
source /ws/install/setup.bash
cp -R /src/e2e /ws/src/e2e
cargo build --quiet --locked --workspace --bins --manifest-path /ws/src/e2e/Cargo.toml
export PATH="$CARGO_TARGET_DIR/debug:$PATH"
cd /example
e2e_stand_in --config stand_in.toml --ros-args -p scheduler.node:=/pipeline_scheduler \
    -p scheduler.step:=offset -p scheduler.wiring.enabled:=false -p scheduler.input_buffer:=1 &
e2e_image_publisher --input images --topic /demo/image --rate-hz 5 --frame-id camera &
prompt_publisher --config prompts.toml &
status=0
python3 /src/e2e/script/check_publishers.py || status=1
e2e_check --expected expected.toml --timeout-secs 20 --pipeline demo \
    --run-service /pipeline_scheduler/run --output mark_offset=/demo/offset/mark_offset || status=1
exit "$status"
