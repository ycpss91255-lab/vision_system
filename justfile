# vision_system — tests run in Docker only (python:3.12-slim, stdlib only)

default:
    @just --list

# structure tests: versions/dev.env and .multi.toml
test:
    docker run --rm -e PYTHONDONTWRITEBYTECODE=1 -v "$PWD":/w -w /w python:3.12-slim python -m unittest discover -s tests/structure -v

# end-to-end acceptance tests for #3 (RED until dependencies land)
e2e:
    docker run --rm -e PYTHONDONTWRITEBYTECODE=1 -v "$PWD":/w -w /w python:3.12-slim python -m unittest discover -s tests/e2e -v
