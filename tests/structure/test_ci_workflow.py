""".github/workflows/ci.yaml: the `gate` check required by the merge queue.

python:3.12-slim has no YAML parser, so this checks the file line by line
using indentation. It expects ordinary block-style YAML.
"""

import re
import unittest

from _composition import ROOT

CI_YAML = ROOT / ".github" / "workflows" / "ci.yaml"


def _indent(line):
    return len(line) - len(line.lstrip(" "))


def _children(lines, parent_re, indent=0):
    """Return {key: body_lines} for the mapping under the first line at
    `indent` matching `parent_re`. Body lines keep their original text."""
    start = None
    for i, line in enumerate(lines):
        if _indent(line) == indent and re.match(parent_re, line.strip()):
            start = i
            break
    if start is None:
        return None
    block = []
    for line in lines[start + 1:]:
        if line.strip() and _indent(line) <= indent:
            break
        block.append(line)
    content = [l for l in block if l.strip() and not l.strip().startswith("#")]
    if not content:
        return {}
    child_indent = min(_indent(l) for l in content)
    children, current = {}, None
    for line in block:
        if not line.strip() or line.strip().startswith("#"):
            continue
        if _indent(line) == child_indent:
            m = re.match(r"""^["']?([\w-]+)["']?\s*:(.*)$""", line.strip())
            current = m.group(1) if m else None
            if current is not None:
                children[current] = [m.group(2)]
        elif current is not None:
            children[current].append(line)
    return children


class TestCiWorkflow(unittest.TestCase):
    def setUp(self):
        self.assertTrue(CI_YAML.is_file(), f"missing file: {CI_YAML}")
        self.lines = CI_YAML.read_text().splitlines()

    def _triggers(self):
        on = _children(self.lines, r"""^["']?on["']?\s*:""")
        self.assertIsNotNone(on, "missing top-level `on:` mapping")
        return on

    def test_triggers_pull_request(self):
        self.assertIn("pull_request", self._triggers())

    def test_triggers_merge_group(self):
        self.assertIn("merge_group", self._triggers(),
                      "merge queue needs the `merge_group` trigger")

    def test_push_branches_include_main(self):
        on = self._triggers()
        self.assertIn("push", on)
        text = "\n".join(on["push"])
        m = re.search(r"branches\s*:(.*?)(?:\n\s*[\w-]+\s*:|\Z)", text, re.S)
        self.assertIsNotNone(m, "push needs a `branches:` filter")
        branches = re.findall(r"""[\w./*-]+""", m.group(1))
        self.assertIn("main", branches)

    def _gate(self):
        jobs = _children(self.lines, r"^jobs\s*:")
        self.assertIsNotNone(jobs, "missing top-level `jobs:` mapping")
        self.assertIn("gate", jobs, "missing job id `gate`")
        return jobs["gate"]

    def test_gate_has_runs_on(self):
        self.assertTrue(any(re.match(r"\s*runs-on\s*:\s*\S", l)
                            for l in self._gate()),
                        "job `gate` needs `runs-on:`")

    def test_gate_runs_just_test(self):
        self.assertTrue(any(re.search(r"\brun\s*:.*\bjust test\b", l)
                            for l in self._gate()),
                        "a step of job `gate` must `run: just test`")

    # `just test` builds the e2e image on a cold runner: base image pull,
    # vision_interfaces colcon build, Rust dependency build (~40 s locally
    # with the base image present; several minutes on a fresh runner).
    MIN_GATE_TIMEOUT_MINUTES = 20

    def test_gate_timeout_covers_a_cold_e2e_image_build(self):
        values = [m.group(1) for l in self._gate()
                  if (m := re.match(r"\s*timeout-minutes\s*:\s*(\d+)\s*$", l))]
        self.assertEqual(len(values), 1,
                         "job `gate` needs one integer `timeout-minutes:`")
        self.assertGreaterEqual(int(values[0]), self.MIN_GATE_TIMEOUT_MINUTES)


if __name__ == "__main__":
    unittest.main()
