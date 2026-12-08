# e2e checker test image (#3). Build context: e2e/.
#   ROS 2 Humble + Rust 1.85 + rosidl_generator_rs (shared rust-base image),
#   vision_interfaces built from source at a fixed tag, and the checker's
#   crates pre-fetched and pre-built, so `just test-e2e-check` only compiles
#   the e2e sources (mounted read-only at /src/e2e, copied in by
#   script/test.sh). No user layer: runs as root; ENTRYPOINT [] so ROS is
#   sourced explicitly.
# Shared rust-base image, pinned by digest: ros_node-rs has no release tag
# yet, and main-rust-base moves with every merge to its main. Once a
# release exists, switch to ros_node-rs:<tag>-rust-base. To update the pin:
#   docker buildx imagetools inspect ghcr.io/ycpss91255-lab/ros_node-rs:main-rust-base
# and copy the top-level (multi-arch index) Digest below.
FROM ghcr.io/ycpss91255-lab/ros_node-rs:main-rust-base@sha256:cd90cf81536daa27aff6331cb735f2f40000ad889e7ec74af7f161f7aa157a35

SHELL ["/bin/bash", "-o", "pipefail", "-c"]

ARG VISION_INTERFACES_REF=v0.1.0

ENV E2E_WS=/ws \
    CARGO_TARGET_DIR=/ws/target \
    ROS_LOCALHOST_ONLY=1

WORKDIR /ws

# Interface package: same colcon workspace as e2e_check; the image's
# rosidl_generator_rs emits the Rust crate that ros-env picks up.
RUN git clone --branch "${VISION_INTERFACES_REF}" --depth 1 \
      https://github.com/ycpss91255-lab/vision_interfaces.git src/vision_interfaces \
 && source /opt/ros/humble/setup.bash \
 && colcon build --base-paths src/vision_interfaces --event-handlers console_direct+ \
 && rm -rf build log

# Dependencies only (stub sources): this layer is rebuilt when a manifest
# or Cargo.lock changes, not when e2e code changes.
COPY Cargo.toml Cargo.lock src/e2e/
COPY core/Cargo.toml src/e2e/core/
COPY ros/Cargo.toml ros/package.xml src/e2e/ros/
RUN mkdir -p src/e2e/core/src src/e2e/ros/src \
 && touch src/e2e/core/src/lib.rs src/e2e/ros/src/lib.rs \
 && echo 'fn main() {}' > src/e2e/ros/src/main.rs \
 && source /opt/ros/humble/setup.bash \
 && source /ws/install/setup.bash \
 && cargo fetch --locked --manifest-path src/e2e/Cargo.toml \
 && cargo build --workspace --tests --locked --manifest-path src/e2e/Cargo.toml \
 && rm -rf src/e2e

ENV CARGO_NET_OFFLINE=true

COPY --chmod=0755 script/test.sh /usr/local/bin/e2e-test

ENTRYPOINT []
CMD ["e2e-test"]
