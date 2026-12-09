# vision_system — tests run in Docker only

e2e_image := "vision_system-e2e-check:dev"

default:
    @just --list

# every test the CI gate runs: structure tests + e2e checker tests
test: test-structure test-e2e-check

# structure tests: versions/dev.env and .multi.toml (python:3.12-slim, stdlib only)
test-structure: (_unittest "tests/structure")

# e2e checker (e2e/): Rust unit + ROS integration tests, rustfmt and clippy, in the e2e image
test-e2e-check: e2e-check-image
    docker run --rm -v "$PWD/e2e":/src/e2e:ro {{e2e_image}}

# build the e2e checker image (ROS 2 Humble + Rust + vision_interfaces)
e2e-check-image:
    docker build -t {{e2e_image}} -f e2e/Dockerfile e2e

# end-to-end acceptance tests for #3 (RED until dependencies land)
e2e: (_unittest "tests/e2e")

# workspace mounted read-only: tests must not write into the repo
_unittest dir:
    docker run --rm -e PYTHONDONTWRITEBYTECODE=1 -v "$PWD":/w:ro -w /w python:3.12-slim python -m unittest discover -s {{dir}} -v
