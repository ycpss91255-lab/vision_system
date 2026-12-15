import hashlib
import io
import runpy
import sys
import unittest
from contextlib import redirect_stdout
from types import SimpleNamespace
from unittest.mock import Mock, patch

from _composition import ROOT


class TestCheckPublishers(unittest.TestCase):
    def test_rejects_one_changed_pixel(self):
        modules = ("rclpy", "rclpy.qos", "sensor_msgs.msg", "vision_interfaces.msg")
        with patch.dict(sys.modules, {name: Mock() for name in modules}):
            script = runpy.run_path(ROOT / "e2e/script/check_publishers.py")

        pixels = bytes([1, 2, 3, 4, 5, 6])
        image = SimpleNamespace(width=2, height=1, encoding="rgb8", data=pixels)
        expected = dict(
            width=2, height=1, encoding="rgb8", sha256=hashlib.sha256(pixels).hexdigest()
        )
        check = script["check"]
        summarize = script["summarize"]
        with redirect_stdout(io.StringIO()):
            original = check("images[0]", summarize(image), expected)
            image.data = bytes([1, 2, 3, 4, 5, 7])
            changed = check("images[0]", summarize(image), expected)
        self.assertEqual((original, changed), (True, False))


if __name__ == "__main__":
    unittest.main()
