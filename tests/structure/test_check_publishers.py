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


def image(width, pixels, height=1):
    return SimpleNamespace(width=width, height=height, encoding="mono8", data=bytes(pixels))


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

    def run_main(self, images, frames):
        prompt = SimpleNamespace(name="demo", image=images[1], mask=images[1])
        expected = dict(
            images=[self.script["summarize"](image) for image in images],
            prompt=dict(name="demo"),
        )
        frames = iter(frames)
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
        return result.exception.code, output.getvalue()

    def test_checks_both_images_after_dropped_frames(self):
        a, b = image(1, [0]), image(2, [0, 255])
        code, output = self.run_main((a, b), [a, a, a, b, a, b, a, b])
        self.assertIn("images.count：2／2／0", output)
        for i, frame in enumerate((a, b)):
            digest = self.script["summarize"](frame)["sha256"]
            self.assertIn(f"images[{i}].sha256：{digest}／{digest}／0", output)
        self.assertEqual(code, 0)

    def test_rejects_replaced_first_image_when_second_arrives_first(self):
        a, b, wrong = image(1, [0]), image(2, [0, 255]), image(1, [7])
        code, output = self.run_main((a, b), [b, wrong] * 8)
        self.assertIn("images[0].sha256：None／", output)
        self.assertNotEqual(code, 0)

    def test_rejects_unexpected_image_published_after_expected_ones(self):
        a, b, extra = image(1, [0]), image(2, [0, 255]), image(1, [7])
        code, output = self.run_main((a, b), [a, b, extra] * 5)
        self.assertIn("images.count：3／2／0", output)
        self.assertEqual(code, 1)

    def test_rejects_same_pixels_with_wrong_shape(self):
        a, b = image(1, [0]), image(2, [0, 255])
        reshaped = image(1, [0, 255], height=2)
        code, output = self.run_main((a, b), [a, b, reshaped] * 5)
        self.assertIn("images.count：3／2／0", output)
        self.assertEqual(code, 1)


if __name__ == "__main__":
    unittest.main()
