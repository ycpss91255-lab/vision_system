import collections
import unittest

from _composition import (
    COMPOSITION, DEV_ENV, DEV_TAG_RE, KEY_RE, env_keys, parse_env, tag_key,
)


class TestDevEnvFormat(unittest.TestCase):
    def setUp(self):
        self.assertTrue(DEV_ENV.is_file(), f"missing file: {DEV_ENV}")
        self.entries = parse_env(DEV_ENV)

    def test_not_empty(self):
        self.assertTrue(self.entries, "versions/dev.env has no entries")

    def test_every_line_is_key_value(self):
        bad = [(n, v) for n, k, v in self.entries if k is None]
        self.assertEqual(bad, [], "lines not in KEY=VALUE form")

    def test_keys_match_tag_pattern(self):
        bad = [(n, k) for n, k, _ in self.entries
               if k is not None and not KEY_RE.match(k)]
        self.assertEqual(bad, [], "keys must match ^[A-Z][A-Z0-9_]*_TAG$")

    def test_values_follow_tag_rule(self):
        bad = [(n, k, v) for n, k, v in self.entries
               if k is not None and not DEV_TAG_RE.match(v)]
        self.assertEqual(bad, [], "values must be 0.0.0, vX.Y.Z or vX.Y.Z-rcN")

    def test_no_duplicate_keys(self):
        counts = collections.Counter(k for _, k, _ in self.entries if k)
        dups = sorted(k for k, c in counts.items() if c > 1)
        self.assertEqual(dups, [], "duplicate keys in versions/dev.env")


class TestDevEnvMatchesComposition(unittest.TestCase):
    def test_key_set_equals_composition(self):
        self.assertTrue(DEV_ENV.is_file(), f"missing file: {DEV_ENV}")
        expected = {tag_key(r) for r in COMPOSITION}
        self.assertEqual(env_keys(DEV_ENV), expected,
                         "dev.env keys must equal keys derived from composition")


class TestDevTagValueRule(unittest.TestCase):
    def test_accepts(self):
        for value in ("0.0.0", "v1.2.3", "v0.1.0-rc1", "v10.20.30-rc12"):
            with self.subTest(value=value):
                self.assertRegex(value, DEV_TAG_RE)

    def test_rejects(self):
        for value in ("0.1.0", "1.2.3", "latest", "v0.1.0-beta1",
                      "v0.1.0-rc", "v0.1.0-rc1-extra", "v0.1", "V0.1.0",
                      "v0.0.0-rc1 ", " v0.1.0", ""):
            with self.subTest(value=value):
                self.assertNotRegex(value, DEV_TAG_RE)


class TestDevEnvPins(unittest.TestCase):
    def setUp(self):
        self.assertTrue(DEV_ENV.is_file(), f"missing file: {DEV_ENV}")
        self.values = {k: v for _, k, v in parse_env(DEV_ENV) if k}

    def test_vision_preprocess_pinned_to_rc1(self):
        self.assertEqual(self.values.get("VISION_PREPROCESS_TAG"), "v0.1.0-rc1")

    def test_vision_segmentation_pinned_to_rc1(self):
        self.assertEqual(self.values.get("VISION_SEGMENTATION_TAG"), "v0.1.0-rc1")

    def test_pipeline_scheduler_pinned_to_rc2(self):
        self.assertEqual(self.values.get("PIPELINE_SCHEDULER_TAG"), "v0.2.0-rc2")


class TestTagKeyRule(unittest.TestCase):
    def test_examples(self):
        self.assertEqual(tag_key("seggpt-rs"), "SEGGPT_RS_TAG")
        self.assertEqual(tag_key("vision_depth"), "VISION_DEPTH_TAG")
        self.assertEqual(tag_key("realsense_ros2"), "REALSENSE_ROS2_TAG")

    def test_composition_has_ten_repos(self):
        self.assertEqual(len(COMPOSITION), 10)


if __name__ == "__main__":
    unittest.main()
