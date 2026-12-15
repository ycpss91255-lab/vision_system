#!/usr/bin/env bash
set -euo pipefail

network="vision-e2e-$$"
scheduler="vision-scheduler-$$"
runner="vision-check-$$"
image="vision_system-e2e-check:run-$$"
runtime="vision_system-scheduler:run-$$"

cleanup() {
    status=$?
    set +e
    trap '' INT TERM HUP
    if ((status)); then
        docker logs "$scheduler" 2>&1
    fi
    docker container rm -f "$runner" "$scheduler" >/dev/null 2>&1 || status=1
    docker network rm "$network" >/dev/null || status=1
    docker image rm "$image" "$runtime" >/dev/null 2>&1 || status=1
    if ((status)); then
        echo 'E2E FAIL'
    else
        echo 'E2E PASS'
    fi
    exit "$status"
}
trap cleanup EXIT
trap 'exit 1' INT TERM HUP

source versions/dev.env
source_image="ghcr.io/ycpss91255-lab/pipeline_scheduler:${PIPELINE_SCHEDULER_TAG}"
docker image inspect "$source_image" >/dev/null 2>&1 || docker pull "$source_image"
docker tag "$source_image" "$runtime"
docker build -q -t "$image" -f e2e/Dockerfile e2e >/dev/null
docker network create "$network" >/dev/null
options=(--network "$network" -e ROS_DOMAIN_ID=42 -e ROS_LOCALHOST_ONLY=0 -v "$PWD/example:/example:ro")
docker run -d --name "$scheduler" "${options[@]}" "$runtime" pipeline_scheduler --ros-args \
    -p 'pipelines.configs:=[/example/pipeline.toml]' -p action_log.path:=/dev/shm/action.jsonl -p scheduler.tick_ms:=50 >/dev/null
docker run --name "$runner" "${options[@]}" -v "$PWD/e2e:/src/e2e:ro" "$image" bash /src/e2e/script/example.sh
