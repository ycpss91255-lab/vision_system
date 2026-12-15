import os
import subprocess
import unittest

from _composition import ROOT

STUBS = (
    "source",
    "cp",
    "cargo",
    "cd",
    "e2e_stand_in",
    "e2e_image_publisher",
    "prompt_publisher",
)


def run_checks(publisher_status, checker_status):
    env = dict(os.environ, CARGO_TARGET_DIR="/nonexistent")
    for name in STUBS:
        env[f"BASH_FUNC_{name}%%"] = "() { :; }"
    env["BASH_FUNC_python3%%"] = f"() {{ return {publisher_status}; }}"
    env["BASH_FUNC_e2e_check%%"] = f"() {{ echo checker-ran; return {checker_status}; }}"
    return subprocess.run(
        ["bash", "e2e/script/example.sh"],
        cwd=ROOT,
        env=env,
        capture_output=True,
        text=True,
        timeout=30,
    )


class TestE2eContainerScript(unittest.TestCase):
    def test_passes_only_when_both_checks_pass(self):
        self.assertEqual(run_checks(0, 0).returncode, 0)
        self.assertNotEqual(run_checks(1, 0).returncode, 0)
        self.assertNotEqual(run_checks(0, 1).returncode, 0)

    def test_publisher_failure_still_reports_the_scheduler_items(self):
        self.assertIn("checker-ran", run_checks(1, 0).stdout)


if __name__ == "__main__":
    unittest.main()
