import shlex
import unittest

from _composition import ROOT

JUSTFILE = ROOT / "justfile"
E2E_IMAGE_REF = "{{e2e_image}}"


def e2e_docker_runs(text):
    runs = []
    for n, raw in enumerate(text.splitlines(), 1):
        line = raw.strip()
        if not line.startswith("docker run"):
            continue
        words = shlex.split(line)
        if E2E_IMAGE_REF in words:
            runs.append((n, words))
    return runs


def network_value(words):
    for i, word in enumerate(words):
        if word == "--network" and i + 1 < len(words):
            return words[i + 1]
        if word.startswith("--network="):
            return word.split("=", 1)[1]
    return None


class TestE2eRunNetwork(unittest.TestCase):
    def setUp(self):
        self.assertTrue(JUSTFILE.is_file(), f"missing file: {JUSTFILE}")
        self.runs = e2e_docker_runs(JUSTFILE.read_text())

    def test_e2e_image_is_run(self):
        self.assertTrue(self.runs, "no docker run of the e2e image in justfile")

    def test_e2e_run_uses_network_none(self):
        bad = [(n, " ".join(w)) for n, w in self.runs if network_value(w) != "none"]
        self.assertEqual(bad, [], "e2e docker run without --network none")


class TestNetworkValue(unittest.TestCase):
    def test_separate_flag(self):
        self.assertEqual(network_value(["docker", "run", "--network", "none", "img"]), "none")

    def test_equals_flag(self):
        self.assertEqual(network_value(["docker", "run", "--network=none", "img"]), "none")

    def test_missing(self):
        self.assertIsNone(network_value(["docker", "run", "--rm", "img"]))

    def test_other_network(self):
        self.assertEqual(network_value(["docker", "run", "--network", "host", "img"]), "host")


if __name__ == "__main__":
    unittest.main()
