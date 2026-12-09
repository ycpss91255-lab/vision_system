import unittest

from _system import require_system


class TestAcceptance(unittest.TestCase):
    def test_2d_mask_comparison_within_tolerance(self):
        require_system(self, "2D MaskComparison")

    def test_3d_same_request_id(self):
        require_system(self, "3D request_id")

    def test_action_log_status_and_duration(self):
        require_system(self, "action log")

    def test_single_command_starts_system(self):
        require_system(self, "just up", fixtures=False)


if __name__ == "__main__":
    unittest.main()
