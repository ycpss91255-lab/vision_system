import shlex
import unittest

from _composition import ROOT

TEST_SH = ROOT / "e2e" / "script" / "test.sh"
PACKAGES = ("e2e_check", "e2e_image_publisher", "prompt_publisher", "e2e_stand_in")


def colcon_build_commands(text):
    commands = []
    for line in text.splitlines():
        try:
            words = shlex.split(line, comments=True)
        except ValueError:
            continue
        if words[:2] == ["colcon", "build"]:
            commands.append(words)
    return commands


def selected_packages(words):
    selected, collecting = set(), False
    for word in words[2:]:
        if word.startswith("--"):
            collecting = word in ("--packages-select", "--packages-up-to")
            continue
        if collecting:
            selected.add(word)
    return selected


class TestColconBuildsE2ePackages(unittest.TestCase):
    def test_test_sh_builds_every_e2e_package(self):
        commands = colcon_build_commands(TEST_SH.read_text())
        self.assertTrue(commands, "test.sh has no colcon build")
        built = set()
        for words in commands:
            built |= selected_packages(words)
        missing = [p for p in PACKAGES if p not in built]
        self.assertEqual(missing, [], "test.sh does not colcon build these packages")


if __name__ == "__main__":
    unittest.main()
