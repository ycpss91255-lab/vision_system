import os
import subprocess
import unittest

from _composition import ROOT

FAKE_DOCKER = """() {
    echo "call $*" >&3
    case "$*" in
    "logs "*) echo scheduler-log >&2 ;;
    "run --name "*) return "$CHECK_STATUS" ;;
    "network rm "*) return "$NETWORK_RM_STATUS" ;;
    "container rm "*) if [ "$INTERRUPT_CLEANUP" = 1 ]; then kill -TERM $$; fi ;;
    esac
}"""


def run_e2e(check_status=0, network_rm_status=0, interrupt_cleanup=0):
    env = dict(
        os.environ,
        CHECK_STATUS=str(check_status),
        NETWORK_RM_STATUS=str(network_rm_status),
        INTERRUPT_CLEANUP=str(interrupt_cleanup),
    )
    env["BASH_FUNC_docker%%"] = FAKE_DOCKER
    done = subprocess.run(
        ["bash", "-c", "exec 3>&1; exec bash scripts/e2e.sh"],
        cwd=ROOT,
        env=env,
        capture_output=True,
        text=True,
        timeout=30,
    )
    return done.returncode, done.stdout.splitlines(), done.stdout + done.stderr


class TestE2eScript(unittest.TestCase):
    def assert_cleaned(self, lines):
        for prefix in ("call container rm -f ", "call network rm ", "call image rm "):
            self.assertTrue(any(line.startswith(prefix) for line in lines), prefix)

    def test_success_cleans_up_and_prints_pass_last(self):
        status, lines, _ = run_e2e()
        self.assertEqual(status, 0)
        self.assertEqual(lines[-1], "E2E PASS")
        self.assert_cleaned(lines)

    def test_failed_check_keeps_its_status_and_shows_scheduler_logs(self):
        status, lines, output = run_e2e(check_status=3)
        self.assertEqual(status, 3)
        self.assertEqual(lines[-1], "E2E FAIL")
        self.assertNotIn("E2E PASS", output)
        self.assertIn("scheduler-log", output)
        self.assert_cleaned(lines)

    def test_failed_cleanup_is_a_failure(self):
        status, lines, output = run_e2e(network_rm_status=1)
        self.assertNotEqual(status, 0)
        self.assertEqual(lines[-1], "E2E FAIL")
        self.assertNotIn("E2E PASS", output)

    def test_a_signal_during_cleanup_does_not_leave_resources(self):
        _, lines, _ = run_e2e(interrupt_cleanup=1)
        self.assert_cleaned(lines)


if __name__ == "__main__":
    unittest.main()
