import json
import re
import tomllib
import unittest

from _composition import ROOT

EXAMPLE = ROOT / "example"


class TestE2eRecipes(unittest.TestCase):
    def recipe(self, name):
        text = (ROOT / "justfile").read_text()
        match = re.search(rf"^{name}:[^\n]*(?:\n[ \t]+[^\n]*)*", text, re.MULTILINE)
        self.assertIsNotNone(match, f"missing recipe: {name}")
        return match.group()

    def test_e2e_is_separate_from_system_acceptance(self):
        self.assertNotIn("tests/e2e", self.recipe("e2e"))

    def test_acceptance_runs_system_tests(self):
        self.assertIn("tests/e2e", self.recipe("acceptance"))


class TestE2eExample(unittest.TestCase):
    def test_expected_pixel_hashes(self):
        expected = json.loads((EXAMPLE / "expected.json").read_text())
        images = expected["images"]
        self.assertEqual(len(images), len(list((EXAMPLE / "images").glob("*.png"))))
        entries = {f"images[{i}]": image for i, image in enumerate(images)}
        for key in ("image", "mask"):
            entries[f"prompt.{key}"] = expected["prompt"][key]
        for path, entry in entries.items():
            with self.subTest(path=path):
                self.assertIn("sha256", entry)
                self.assertIsInstance(entry["sha256"], str)
                self.assertRegex(entry["sha256"], r"\A[0-9a-fA-F]{64}\Z")

    def test_example_inputs_and_expected_results(self):
        self.assertTrue(EXAMPLE.is_dir(), "missing example/")
        for name in ("expected.toml", "prompts.toml"):
            with self.subTest(name=name):
                self.assertTrue((EXAMPLE / name).is_file())
        images = EXAMPLE / "images"
        self.assertTrue(images.is_dir())
        self.assertTrue(any(p.is_file() for p in images.glob("*.png")))

    def test_single_step_scheduler_config(self):
        for path in EXAMPLE.rglob("*.toml"):
            config = tomllib.loads(path.read_text())
            if "pipeline" in config and "step" in config:
                self.assertEqual(len(config["step"]), 1, path)
                return
        self.fail("missing single-step pipeline config in example/")

    def test_every_example_file_is_smaller_than_64_kib(self):
        self.assertTrue(EXAMPLE.is_dir(), "missing example/")
        for path in EXAMPLE.rglob("*"):
            if path.is_file():
                with self.subTest(path=path):
                    self.assertLess(path.stat().st_size, 64 * 1024)


if __name__ == "__main__":
    unittest.main()
