e2e_image := "vision_system-e2e-check:" + `sh scripts/e2e-image-tag.sh`

default:
    @just --list

test: test-structure test-e2e-check lint

test-structure: (_unittest "tests/structure")

test-e2e-check: e2e-check-image
    docker run --rm --network none -v "$PWD/e2e":/src/e2e:ro {{e2e_image}}

lint: e2e-check-image
    docker run --rm --network none -v "$PWD/e2e":/src/e2e:ro {{e2e_image}} e2e-lint

e2e-check-image:
    docker build -t {{e2e_image}} -f e2e/Dockerfile e2e

[no-exit-message]
e2e:
    @bash scripts/e2e.sh

acceptance: (_unittest "tests/e2e")

_unittest dir:
    docker run --rm -e PYTHONDONTWRITEBYTECODE=1 -v "$PWD":/w:ro -w /w python:3.12-slim python -m unittest discover -s {{dir}} -v
