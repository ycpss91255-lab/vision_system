import re
import unittest

from _composition import ROOT

DOCKERFILE = ROOT / "e2e" / "Dockerfile"
EXPECTED_REF = "v0.2.0-rc2"
REF_ARG_RE = re.compile(r"^\s*ARG\s+PIPELINE_SCHEDULER_REF=(\S+)\s*$", re.MULTILINE)


class PipelineSchedulerRefTest(unittest.TestCase):
    def test_dockerfile_declares_ref_exactly_once(self):
        refs = REF_ARG_RE.findall(DOCKERFILE.read_text())
        self.assertEqual(len(refs), 1, refs)

    def test_dockerfile_pins_expected_ref(self):
        refs = REF_ARG_RE.findall(DOCKERFILE.read_text())
        self.assertEqual(refs, [EXPECTED_REF])


if __name__ == "__main__":
    unittest.main()
