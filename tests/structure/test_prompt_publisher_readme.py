import pathlib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
README = ROOT / "e2e" / "prompt_publisher" / "README.md"


class TestPromptPublisherReadme(unittest.TestCase):
    def setUp(self):
        self.assertTrue(README.is_file(), f"missing file: {README}")
        self.text = README.read_text(encoding="utf-8")

    def test_documents_config_format(self):
        self.assertIn("[[prompt]]", self.text)
        for key in ("name", "image", "mask", "topic"):
            self.assertIn(f"{key} =", self.text, f"config key {key} not shown")

    def test_documents_usage(self):
        self.assertIn("prompt_publisher --config", self.text)

    def test_warns_real_prompts_stay_local(self):
        self.assertIn("本機", self.text)
        self.assertIn("commit", self.text)


class TestTopReadmeLinksPromptPublisher(unittest.TestCase):
    def test_top_readme_links_package_readme(self):
        text = (ROOT / "README.md").read_text(encoding="utf-8")
        self.assertIn("(e2e/prompt_publisher/README.md)", text)


if __name__ == "__main__":
    unittest.main()
