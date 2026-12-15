import hashlib
import json
import time
from collections import Counter
from pathlib import Path

import rclpy
from rclpy.qos import DurabilityPolicy, QoSProfile, qos_profile_sensor_data
from sensor_msgs.msg import Image
from vision_interfaces.msg import Prompt

SIGHTINGS = 3


def summarize(image):
    return dict(
        width=image.width,
        height=image.height,
        encoding=image.encoding,
        sha256=hashlib.sha256(image.data).hexdigest(),
    )


def check(path, actual, expected):
    if isinstance(expected, dict):
        return all([check(f"{path}.{k}", actual.get(k), v) for k, v in expected.items()])
    print(f"{path}：{actual}／{expected}／0")
    return actual == expected


def main():
    expected = json.loads(Path("expected.json").read_text())
    rclpy.init()
    node = rclpy.create_node("check_publishers")
    required = {frame["sha256"] for frame in expected["images"]}
    images = {}
    sightings = Counter()
    prompts = []

    def collect(image):
        frame = summarize(image)
        images[tuple(frame.values())] = frame
        sightings[frame["sha256"]] += 1

    def complete():
        return prompts and all(sightings[digest] >= SIGHTINGS for digest in required)

    node.create_subscription(Image, "/demo/image", collect, qos_profile_sensor_data)
    qos = QoSProfile(depth=1, durability=DurabilityPolicy.TRANSIENT_LOCAL)
    node.create_subscription(Prompt, "/demo/prompt", prompts.append, qos)
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        rclpy.spin_once(node, timeout_sec=0.1)
        if complete():
            break
    valid = check("images.count", len(images), len(expected["images"]))
    received = {frame["sha256"]: frame for frame in images.values()}
    for i, frame in enumerate(expected["images"]):
        valid &= check(f"images[{i}]", received.get(frame["sha256"], {}), frame)
    if not complete():
        raise SystemExit("Timed out waiting for all images and prompt")
    prompt = prompts[0]
    mask = summarize(prompt.mask)
    mask.update(pixels_0=prompt.mask.data.count(0), pixels_255=prompt.mask.data.count(255))
    actual = dict(name=prompt.name, image=summarize(prompt.image), mask=mask)
    valid &= check("prompt", actual, expected["prompt"])
    rclpy.shutdown()
    raise SystemExit(0 if valid else 1)


if __name__ == "__main__":
    main()
