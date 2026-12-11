import os
import pathlib
import re
import subprocess
import tempfile
import unittest

from _composition import ROOT

SCRIPT = ROOT / "scripts" / "e2e-image-tag.sh"
JUSTFILE = ROOT / "justfile"
DOCKER_TAG_RE = re.compile(r"^[a-z0-9_][a-z0-9_.-]{0,127}$")

STUB_GIT = """#!/bin/sh
if [ -n "$STUB_GIT_FAIL" ]; then
    echo "fatal: not a git repository" >&2
    exit 128
fi
case "$*" in
    *symbolic-ref*)
        if [ -n "$STUB_DETACHED" ]; then
            echo "fatal: ref HEAD is not a symbolic ref" >&2
            exit 128
        fi
        case "$*" in
            *--short*) printf '%s\\n' "$STUB_BRANCH" ;;
            *) printf 'refs/heads/%s\\n' "$STUB_BRANCH" ;;
        esac
        ;;
    *rev-parse*--abbrev-ref*)
        if [ -n "$STUB_DETACHED" ]; then echo HEAD; else printf '%s\\n' "$STUB_BRANCH"; fi
        ;;
    *rev-parse*--symbolic-full-name*)
        if [ -n "$STUB_DETACHED" ]; then echo HEAD; else printf 'refs/heads/%s\\n' "$STUB_BRANCH"; fi
        ;;
    *branch*--show-current*)
        if [ -n "$STUB_DETACHED" ]; then echo; else printf '%s\\n' "$STUB_BRANCH"; fi
        ;;
    *)
        exit 1
        ;;
esac
"""


class E2eImageTagScript(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls._tmp = tempfile.TemporaryDirectory()
        stub = pathlib.Path(cls._tmp.name) / "git"
        stub.write_text(STUB_GIT)
        stub.chmod(0o755)
        cls.stub_dir = cls._tmp.name

    @classmethod
    def tearDownClass(cls):
        cls._tmp.cleanup()

    def derive(self, branch=None, detached=False, git_fail=False):
        self.assertTrue(SCRIPT.is_file(), f"{SCRIPT.relative_to(ROOT)} 不存在")
        env = {
            "PATH": self.stub_dir + os.pathsep + os.environ.get("PATH", ""),
            "STUB_BRANCH": branch or "",
        }
        if detached:
            env["STUB_DETACHED"] = "1"
        if git_fail:
            env["STUB_GIT_FAIL"] = "1"
        result = subprocess.run(
            ["sh", str(SCRIPT)],
            cwd=ROOT, env=env, capture_output=True, text=True,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        return result.stdout.strip()

    def test_slash_becomes_dash(self):
        self.assertEqual(self.derive("feat/13-run-request"), "feat-13-run-request")

    def test_current_branch_name(self):
        self.assertEqual(
            self.derive("build/20-image-tag-per-branch"),
            "build-20-image-tag-per-branch",
        )

    def test_lowercased(self):
        self.assertEqual(self.derive("Feat/ABC-Def"), "feat-abc-def")

    def test_allowed_characters_kept(self):
        self.assertEqual(self.derive("v1.2_rc-3"), "v1.2_rc-3")

    def test_each_disallowed_character_becomes_dash(self):
        self.assertEqual(self.derive("a b@c#d+e"), "a-b-c-d-e")

    def test_leading_dot_not_allowed(self):
        self.assertEqual(self.derive(".hidden"), "hidden")

    def test_leading_dash_not_allowed(self):
        self.assertEqual(self.derive("-x/feature"), "x-feature")

    def test_mixed_leading_dots_and_dashes_removed(self):
        self.assertEqual(self.derive(".-.-feat"), "feat")

    def test_leading_slash_not_allowed(self):
        self.assertEqual(self.derive("/feature"), "feature")

    def test_truncated_to_128(self):
        self.assertEqual(self.derive("a" * 200), "a" * 128)

    def test_truncated_after_leading_strip(self):
        self.assertEqual(self.derive("-" + "b" * 200), "b" * 128)

    def test_non_ascii_replaced(self):
        tag = self.derive("feat/中文")
        self.assertRegex(tag, DOCKER_TAG_RE)
        self.assertTrue(tag.startswith("feat-"), tag)

    def test_only_dashes_falls_back_to_dev(self):
        self.assertEqual(self.derive("---"), "dev")

    def test_only_dots_falls_back_to_dev(self):
        self.assertEqual(self.derive("..."), "dev")

    def test_only_disallowed_characters_falls_back_to_dev(self):
        self.assertEqual(self.derive("/@/"), "dev")

    def test_detached_head_falls_back_to_dev(self):
        self.assertEqual(self.derive(detached=True), "dev")

    def test_git_failure_falls_back_to_dev(self):
        self.assertEqual(self.derive(git_fail=True), "dev")

    def test_empty_branch_falls_back_to_dev(self):
        self.assertEqual(self.derive(""), "dev")

    def test_two_branches_get_different_tags(self):
        a = self.derive("feat/13-run-request")
        b = self.derive("build/20-image-tag-per-branch")
        self.assertNotEqual(a, b)


class JustfileE2eImage(unittest.TestCase):
    def setUp(self):
        self.text = JUSTFILE.read_text()

    def test_default_derived_from_script(self):
        lines = [l for l in self.text.splitlines() if re.match(r"^e2e_image\s*:=", l)]
        self.assertEqual(len(lines), 1, lines)
        self.assertRegex(
            lines[0],
            r'^e2e_image\s*:=\s*"vision_system-e2e-check:"\s*\+\s*'
            r'`sh scripts/e2e-image-tag\.sh`\s*$',
        )

    def test_no_fixed_dev_tag(self):
        self.assertNotIn("vision_system-e2e-check:dev", self.text)

    def test_overridable_variable_used_by_docker_recipes(self):
        self.assertNotRegex(self.text, r"(?m)^export\s+e2e_image")
        docker_lines = [
            l.strip() for l in self.text.splitlines()
            if "vision_system-e2e-check" in l or "e2e/Dockerfile" in l
            or l.strip().startswith("docker run --rm -v \"$PWD/e2e\"")
        ]
        build = [l for l in docker_lines if l.startswith("docker build")]
        run = [l for l in docker_lines if l.startswith("docker run")]
        self.assertTrue(build and all("-t {{e2e_image}}" in l for l in build), build)
        self.assertTrue(run and all(l.endswith("{{e2e_image}}") for l in run), run)


if __name__ == "__main__":
    unittest.main()
