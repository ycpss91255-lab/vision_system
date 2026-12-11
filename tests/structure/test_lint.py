import re
import shlex
import unittest

from _composition import ROOT

JUSTFILE = ROOT / "justfile"
DOCKERFILE = ROOT / "e2e" / "Dockerfile"
SCRIPT_DIR = ROOT / "e2e" / "script"
LINT_SH = SCRIPT_DIR / "lint.sh"
TEST_SH = SCRIPT_DIR / "test.sh"

RECIPE_RE = re.compile(r"^@?([A-Za-z_][\w-]*)([^:=]*?):(?!=)(.*)$")
DEP_RE = re.compile(r"\(\s*([A-Za-z_][\w-]*)[^)]*\)|([A-Za-z_][\w-]*)")


def logical_lines(text):
    out, buf = [], ""
    for raw in text.splitlines():
        if raw.rstrip().endswith("\\"):
            buf += raw.rstrip()[:-1] + " "
            continue
        out.append(buf + raw)
        buf = ""
    if buf:
        out.append(buf)
    return out


def parse_justfile(text):
    recipes, current = {}, None
    for line in logical_lines(text):
        if not line.strip():
            continue
        if line[0] in " \t":
            if current is not None:
                recipes[current]["body"].append(line.strip())
            continue
        current = None
        m = RECIPE_RE.match(line)
        if m is None:
            continue
        name = m.group(1)
        deps = [a or b for a, b in DEP_RE.findall(m.group(3))]
        recipes[name] = {"deps": deps, "body": []}
        current = name
    return recipes


def reachable(recipes, start):
    seen, stack = set(), [start]
    while stack:
        name = stack.pop()
        if name in seen or name not in recipes:
            continue
        seen.add(name)
        stack.extend(recipes[name]["deps"])
    return seen


def commands(text):
    return [l.strip() for l in logical_lines(text)
            if l.strip() and not l.strip().startswith("#")]


def is_fmt_check(cmd):
    words = shlex.split(cmd)
    return (words[:2] == ["cargo", "fmt"]
            and "--all" in words and "--check" in words)


def is_clippy_deny(cmd):
    words = shlex.split(cmd)
    if words[:2] != ["cargo", "clippy"] or "--" not in words:
        return False
    head = words[:words.index("--")]
    tail = words[words.index("--") + 1:]
    return (all(f in head for f in ("--workspace", "--all-targets", "--locked"))
            and tail == ["-D", "warnings"])


def mentions(cmd, tool):
    return re.match(rf"cargo\s+{tool}\b", cmd) is not None


class TestLintRecipe(unittest.TestCase):
    def setUp(self):
        self.recipes = parse_justfile(JUSTFILE.read_text())

    def test_justfile_has_lint_recipe(self):
        self.assertIn("lint", set(self.recipes), "justfile needs a `lint` recipe")

    def test_lint_builds_e2e_image_first(self):
        self.assertIn("lint", set(self.recipes), "justfile needs a `lint` recipe")
        self.assertIn("e2e-check-image", reachable(self.recipes, "lint"),
                      "`lint` must depend on `e2e-check-image`")

    def _lint_run(self):
        self.assertIn("lint", set(self.recipes), "justfile needs a `lint` recipe")
        runs = [l for l in self.recipes["lint"]["body"]
                if re.search(r"\bdocker\s+run\b", l) and "{{e2e_image}}" in l]
        self.assertEqual(len(runs), 1,
                         "`lint` must `docker run` the {{e2e_image}} once")
        after = runs[0].split("{{e2e_image}}", 1)[1].split()
        self.assertTrue(after, "`lint` must pass a command to the e2e image")
        return after[0]

    def _installed_commands(self):
        installed = {}
        for line in logical_lines(DOCKERFILE.read_text()):
            words = line.split()
            if not words or words[0].upper() != "COPY":
                continue
            args = [w for w in words[1:] if not w.startswith("--")]
            if len(args) == 2:
                dest = args[1]
                installed[dest] = args[0]
                installed[dest.rsplit("/", 1)[-1]] = args[0]
        return installed

    def test_lint_runs_lint_script_in_e2e_image(self):
        cmd = self._lint_run()
        if cmd.endswith("script/lint.sh"):
            return
        installed = self._installed_commands()
        self.assertIn(cmd, installed,
                      f"`{cmd}` is not installed by e2e/Dockerfile")
        self.assertEqual(installed[cmd], "script/lint.sh",
                         f"`{cmd}` must be e2e/script/lint.sh")


class TestLintScript(unittest.TestCase):
    def setUp(self):
        self.assertTrue(LINT_SH.is_file(), f"missing file: {LINT_SH}")
        self.text = LINT_SH.read_text()
        self.cmds = commands(self.text)

    def test_exits_non_zero_on_failure(self):
        self.assertTrue(any(re.match(r"set\s+-\w*e", c) for c in self.cmds),
                        "lint.sh must `set -e` so any failure exits non-zero")

    def test_runs_fmt_check(self):
        self.assertTrue(any(is_fmt_check(c) for c in self.cmds),
                        "lint.sh must run `cargo fmt --all --check`")

    def test_runs_clippy_deny_warnings(self):
        self.assertTrue(
            any(is_clippy_deny(c) for c in self.cmds),
            "lint.sh must run `cargo clippy --workspace --all-targets "
            "--locked -- -D warnings`")

    def test_fmt_runs_before_clippy(self):
        fmt = [i for i, c in enumerate(self.cmds) if is_fmt_check(c)]
        clippy = [i for i, c in enumerate(self.cmds) if is_clippy_deny(c)]
        self.assertEqual((len(fmt), len(clippy)), (1, 1),
                         "lint.sh must run fmt and clippy once each")
        self.assertLess(fmt[0], clippy[0], "fmt must run before clippy")


class TestTestRunsLint(unittest.TestCase):
    def setUp(self):
        self.recipes = parse_justfile(JUSTFILE.read_text())

    def test_test_reaches_lint(self):
        self.assertIn("test", self.recipes)
        self.assertIn("lint", reachable(self.recipes, "test"),
                      "`just test` must run `lint`")

    def test_test_sh_no_longer_runs_fmt(self):
        cmds = commands(TEST_SH.read_text())
        self.assertFalse(any(mentions(c, "fmt") for c in cmds),
                         "test.sh must leave `cargo fmt` to lint.sh")

    def test_test_sh_no_longer_runs_clippy(self):
        cmds = commands(TEST_SH.read_text())
        self.assertFalse(any(mentions(c, "clippy") for c in cmds),
                         "test.sh must leave `cargo clippy` to lint.sh")


class TestParser(unittest.TestCase):
    def test_recipes_and_deps(self):
        text = (
            'img := "x"\n'
            "test: a (b \"c\") d\n"
            "a: d\n"
            "    echo a \\\n"
            "      more\n"
            "_b dir:\n"
            "    echo {{dir}}\n"
            "d:\n"
        )
        r = parse_justfile(text)
        self.assertNotIn("img", r)
        self.assertEqual(r["test"]["deps"], ["a", "b", "d"])
        self.assertEqual(r["a"]["body"], ["echo a        more"])
        self.assertEqual(reachable(r, "test"), {"test", "a", "d"})

    def test_clippy_matcher(self):
        self.assertTrue(is_clippy_deny(
            "cargo clippy --workspace --all-targets --locked "
            '--manifest-path "${ws}/Cargo.toml" -- -D warnings'))
        self.assertFalse(is_clippy_deny(
            "cargo clippy --workspace --all-targets -- -D warnings"))
        self.assertFalse(is_clippy_deny(
            "cargo clippy --workspace --all-targets --locked"))


if __name__ == "__main__":
    unittest.main()
