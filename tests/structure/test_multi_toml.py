""".multi.toml: which modules the system is made of (D33).

Shape follows ycpss91255-lab/multi_run#26:

    [groups.vision.<instance>]
    repo = "<repo name>"
    version = "<KEY in versions/*.env>"
"""

import re
import tomllib
import unittest

from _composition import (
    COMPOSITION, DEV_ENV, MULTI_TOML, ROOT, SEMVER_ANYWHERE_RE, env_keys,
    tag_key,
)


def _load():
    with MULTI_TOML.open("rb") as f:
        return tomllib.load(f)


class TestMultiToml(unittest.TestCase):
    def setUp(self):
        self.assertTrue(MULTI_TOML.is_file(), f"missing file: {MULTI_TOML}")
        self.text = MULTI_TOML.read_text()

    def test_parses(self):
        try:
            _load()
        except tomllib.TOMLDecodeError as e:
            self.fail(f".multi.toml is not valid TOML: {e}")

    def _instances(self):
        data = _load()
        self.assertIn("groups", data, "missing [groups]")
        self.assertIn("vision", data["groups"], "missing [groups.vision]")
        vision = data["groups"]["vision"]
        self.assertIsInstance(vision, dict)
        self.assertTrue(vision, "[groups.vision] has no instances")
        return vision

    def test_instances_have_repo_and_version(self):
        for name, inst in self._instances().items():
            with self.subTest(instance=name):
                self.assertIsInstance(inst, dict)
                self.assertIn("repo", inst)
                self.assertIn("version", inst)
                self.assertIsInstance(inst["repo"], str)
                self.assertIsInstance(inst["version"], str)

    def test_repo_set_equals_composition(self):
        repos = {i.get("repo") for i in self._instances().values()}
        self.assertEqual(repos, set(COMPOSITION))

    def test_version_is_key_of_own_repo(self):
        for name, inst in self._instances().items():
            with self.subTest(instance=name):
                self.assertEqual(inst.get("version"), tag_key(inst.get("repo", "")),
                                 "version must name the dev.env key, not a value")

    def test_versions_exist_in_dev_env(self):
        self.assertTrue(DEV_ENV.is_file(), f"missing file: {DEV_ENV}")
        keys = env_keys(DEV_ENV)
        for name, inst in self._instances().items():
            with self.subTest(instance=name):
                self.assertIn(inst.get("version"), keys)

    def test_no_version_strings(self):
        found = SEMVER_ANYWHERE_RE.findall(self.text)
        self.assertEqual(found, [],
                         "versions belong only in versions/*.env, not .multi.toml")

    def test_readme_marks_multi_toml_as_draft(self):
        readme = ROOT / "README.md"
        self.assertTrue(readme.is_file(), f"missing file: {readme}")
        paragraphs = re.split(r"\n\s*\n", readme.read_text(encoding="utf-8"))
        marked = [
            p for p in paragraphs
            if ".multi.toml" in p and "草稿" in p and "multi_run#41" in p
        ]
        self.assertTrue(
            marked,
            "README.md must say in one paragraph that .multi.toml is a 草稿 "
            "(draft) awaiting multi_run#41",
        )


if __name__ == "__main__":
    unittest.main()
