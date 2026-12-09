import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[2]
JUSTFILE = ROOT / "justfile"
FIXTURES = ROOT / "tests" / "e2e" / "fixtures"
EXPECTED = FIXTURES / "expected.toml"

DEPENDS = ("依賴 multi_run#41/#42、vision_interfaces#1、模組映像 "
           "(ycpss91255-lab/multi_run#41, #42; "
           "ycpss91255-lab/vision_interfaces#1; module images, see #2)")


UP_RECIPE_RE = re.compile(r"^@?up(?:[ \t]+[^:\n]*)?:(?!=)", re.M)


def has_up_recipe() -> bool:
    if not JUSTFILE.is_file():
        return False
    return UP_RECIPE_RE.search(JUSTFILE.read_text()) is not None


def missing_prerequisites(*, fixtures: bool = True):
    missing = []
    if not has_up_recipe():
        missing.append("justfile recipe `up` (one command starts the system)")
    if fixtures:
        if not FIXTURES.is_dir():
            missing.append(f"fixtures dir {FIXTURES.relative_to(ROOT)}")
        if not EXPECTED.is_file():
            missing.append(f"expected values {EXPECTED.relative_to(ROOT)}")
    return missing


def require_system(testcase, gate: str, *, fixtures: bool = True):
    missing = missing_prerequisites(fixtures=fixtures)
    if missing:
        testcase.fail(f"[{gate}] system cannot start; missing: "
                      + "; ".join(missing) + f". {DEPENDS}")
    testcase.fail(f"[{gate}] e2e driver not implemented: needs request/response "
                  f"types from vision_interfaces#1. {DEPENDS}")
