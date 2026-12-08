# vision_system — tests run in Docker only (python:3.12-slim, stdlib only)

default:
    @just --list

# structure tests: versions/dev.env and .multi.toml
test: (_unittest "tests/structure")

# end-to-end acceptance tests for #3 (RED until dependencies land)
e2e: (_unittest "tests/e2e")

# workspace mounted read-only: tests must not write into the repo
_unittest dir:
    docker run --rm -e PYTHONDONTWRITEBYTECODE=1 -v "$PWD":/w:ro -w /w python:3.12-slim python -m unittest discover -s {{dir}} -v
