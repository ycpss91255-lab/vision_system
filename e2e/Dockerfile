FROM ghcr.io/ycpss91255-lab/ros_node-rs:main-rust-base@sha256:cd90cf81536daa27aff6331cb735f2f40000ad889e7ec74af7f161f7aa157a35

SHELL ["/bin/bash", "-o", "pipefail", "-c"]

ARG VISION_INTERFACES_REF=v0.2.1
ARG PIPELINE_SCHEDULER_REF=v0.2.0-rc2

ENV E2E_WS=/ws \
    CARGO_TARGET_DIR=/ws/target \
    ROS_LOCALHOST_ONLY=1

WORKDIR /ws

RUN git clone --branch "${VISION_INTERFACES_REF}" --depth 1 \
      https://github.com/ycpss91255-lab/vision_interfaces.git src/vision_interfaces \
 && source /opt/ros/humble/setup.bash \
 && colcon build --base-paths src/vision_interfaces --event-handlers console_direct+ \
 && rm -rf build log

RUN git clone --branch "${PIPELINE_SCHEDULER_REF}" --depth 1 \
      https://github.com/ycpss91255-lab/pipeline_scheduler.git src/pipeline_scheduler \
 && source /opt/ros/humble/setup.bash \
 && source /ws/install/setup.bash \
 && colcon build --base-paths src/pipeline_scheduler/pipeline_scheduler_msgs --event-handlers console_direct+ \
 && rm -rf build log

COPY Cargo.toml Cargo.lock src/e2e/
COPY core/Cargo.toml src/e2e/core/
COPY ros/Cargo.toml ros/package.xml src/e2e/ros/
COPY image_publisher/Cargo.toml image_publisher/package.xml src/e2e/image_publisher/
COPY prompt_publisher/Cargo.toml prompt_publisher/package.xml src/e2e/prompt_publisher/
COPY stand_in/Cargo.toml stand_in/package.xml src/e2e/stand_in/
RUN mkdir -p src/e2e/stand_in/src && echo 'fn main() {}' > src/e2e/stand_in/src/main.rs
RUN mkdir -p src/e2e/core/src src/e2e/ros/src src/e2e/image_publisher/src src/e2e/prompt_publisher/src \
 && touch src/e2e/core/src/lib.rs src/e2e/ros/src/lib.rs src/e2e/image_publisher/src/lib.rs src/e2e/prompt_publisher/src/lib.rs \
 && echo 'fn main() {}' > src/e2e/ros/src/main.rs \
 && echo 'fn main() {}' > src/e2e/image_publisher/src/main.rs \
 && echo 'fn main() {}' > src/e2e/prompt_publisher/src/main.rs \
 && source /opt/ros/humble/setup.bash \
 && source /ws/install/setup.bash \
 && cargo fetch --locked --manifest-path src/e2e/Cargo.toml \
 && cargo build --workspace --tests --locked --manifest-path src/e2e/Cargo.toml \
 && rm -rf src/e2e

ENV CARGO_NET_OFFLINE=true

COPY --chmod=0755 script/test.sh /usr/local/bin/e2e-test
COPY --chmod=0755 script/lint.sh /usr/local/bin/e2e-lint

ENTRYPOINT []
CMD ["e2e-test"]
