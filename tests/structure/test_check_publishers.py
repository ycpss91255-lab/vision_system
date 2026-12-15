import hashlib
import io
import json
import runpy
import sys
import unittest
from contextlib import redirect_stdout
from types import SimpleNamespace
from unittest.mock import Mock, patch

from _composition import ROOT


class TestCheckPublishers(unittest.TestCase):
    def setUp(self):
        modules = ("rclpy", "rclpy.qos", "sensor_msgs.msg", "vision_interfaces.msg")
        with patch.dict(sys.modules, {name: Mock() for name in modules}):
            self.script = runpy.run_path(ROOT / "e2e/script/check_publishers.py")

    def test_rejects_one_changed_pixel(self):
        pixels = bytes([1, 2, 3, 4, 5, 6])
        image = SimpleNamespace(width=2, height=1, encoding="rgb8", data=pixels)
        expected = dict(
            width=2, height=1, encoding="rgb8", sha256=hashlib.sha256(pixels).hexdigest()
        )
        check = self.script["check"]
        summarize = self.script["summarize"]
        with redirect_stdout(io.StringIO()):
            original = check("images[0]", summarize(image), expected)
            image.data = bytes([1, 2, 3, 4, 5, 7])
            changed = check("images[0]", summarize(image), expected)
        self.assertEqual((original, changed), (True, False))

    def test_checks_both_images_after_dropped_frames(self):
        a = SimpleNamespace(width=1, height=1, encoding="mono8", data=bytes([0]))
        b = SimpleNamespace(width=2, height=1, encoding="mono8", data=bytes([0, 255]))
        prompt = SimpleNamespace(name="demo", image=b, mask=b)
        images = [self.script["summarize"](image) for image in (a, b)]
        expected = dict(images=images, prompt=dict(name="demo"))
        frames = iter([a, a, a, b, a])
        callbacks = {}

        def subscribe(msg_type, topic, callback, qos):
            callbacks[topic] = callback

        def spin_once(node, timeout_sec):
            if frame := next(frames, None):
                callbacks["/demo/image"](frame)
            if "/demo/prompt" in callbacks:
                callbacks.pop("/demo/prompt")(prompt)

        rclpy = self.script["rclpy"]
        rclpy.create_node.return_value.create_subscription.side_effect = subscribe
        rclpy.spin_once.side_effect = spin_once
        output = io.StringIO()
        with (
            patch("pathlib.Path.read_text", return_value=json.dumps(expected)),
            patch("time.monotonic", side_effect=range(20)),
            redirect_stdout(output),
            self.assertRaises(SystemExit) as result,
        ):
            self.script["main"]()
        self.assertIn("images.count：2／2／0", output.getvalue())
        for i, image in enumerate(images):
            digest = image["sha256"]
            self.assertIn(f"images[{i}].sha256：{digest}／{digest}／0", output.getvalue())
        self.assertEqual(result.exception.code, 0)


if __name__ == "__main__":
    unittest.main()
