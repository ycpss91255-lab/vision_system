"""versions/dev.env: the single place module image versions are written."""

import collections
import unittest

from _composition import (
    COMPOSITION, DEV_ENV, KEY_RE, SEMVER_RE, parse_env, tag_key,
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

    def test_values_are_semver(self):
        bad = [(n, k, v) for n, k, v in self.entries
               if k is not None and not SEMVER_RE.match(v)]
        self.assertEqual(bad, [], "values must be x.y.z")

    def test_no_duplicate_keys(self):
        counts = collections.Counter(k for _, k, _ in self.entries if k)
        dups = sorted(k for k, c in counts.items() if c > 1)
        self.assertEqual(dups, [], "duplicate keys in versions/dev.env")


class TestDevEnvMatchesComposition(unittest.TestCase):
    def test_key_set_equals_composition(self):
        self.assertTrue(DEV_ENV.is_file(), f"missing file: {DEV_ENV}")
        keys = {k for _, k, _ in parse_env(DEV_ENV) if k}
        expected = {tag_key(r) for r in COMPOSITION}
        self.assertEqual(keys, expected,
                         "dev.env keys must equal keys derived from composition")


class TestTagKeyRule(unittest.TestCase):
    def test_examples(self):
        self.assertEqual(tag_key("seggpt-rs"), "SEGGPT_RS_TAG")
        self.assertEqual(tag_key("vision_depth"), "VISION_DEPTH_TAG")
        self.assertEqual(tag_key("realsense_ros2"), "REALSENSE_ROS2_TAG")

    def test_composition_has_ten_repos(self):
        self.assertEqual(len(COMPOSITION), 10)


if __name__ == "__main__":
    unittest.main()
