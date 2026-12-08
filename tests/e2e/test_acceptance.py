"""End-to-end acceptance gates of ycpss91255-lab/vision_system#3.

RED skeleton: every test must fail (not skip) until the dependencies land:
multi_run#41/#42, vision_interfaces#1 and the module images listed in #2.
"""

import unittest

from _system import require_system


class TestAcceptance(unittest.TestCase):
    def test_2d_mask_comparison_within_tolerance(self):
        """Fixed image + two example sets -> MaskComparison values within
        tolerance of tests/e2e/fixtures/expected.toml."""
        require_system(self, "2D MaskComparison")

    def test_3d_same_request_id(self):
        """One request yields ObjectGeometry, ObjectPose and PoseComparison,
        all carrying the same request_id."""
        require_system(self, "3D request_id")

    def test_action_log_status_and_duration(self):
        """The action log shows status and elapsed time for every step."""
        require_system(self, "action log")

    def test_single_command_starts_system(self):
        """`just up` alone starts the whole system on a just+docker+git host."""
        require_system(self, "just up", fixtures=False)


if __name__ == "__main__":
    unittest.main()
