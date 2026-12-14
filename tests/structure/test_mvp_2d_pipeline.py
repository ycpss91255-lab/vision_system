import pathlib
import re
import tomllib
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
CONFIG = ROOT / "pipelines" / "mvp_2d.toml"
FIXTURES = pathlib.Path(__file__).resolve().parent / "fixtures" / "mvp_2d"
MODULES_DIR = FIXTURES / "modules"
SOURCES = FIXTURES / "sources.toml"

MSG_TYPE_RE = re.compile(r"^[^/\s]+/msg/[^/\s]+$")

TOP_KEYS = {"pipeline", "modules", "step", "input", "wire", "output"}
PIPELINE_KEYS = {"name", "mode", "timeout_ms", "select_by", "default_branch"}
PIPELINE_REQUIRED = {"name", "mode", "timeout_ms"}
MODULES_KEYS = {"paths"}
STEP_KEYS = {"name", "module", "mode", "after", "timeout_ms", "branch"}
STEP_REQUIRED = {"name", "module"}
INPUT_KEYS = {"name", "topic", "type", "to"}
WIRE_KEYS = {"from", "to", "topic"}
WIRE_REQUIRED = {"from", "to"}
OUTPUT_KEYS = {"name", "from"}
MODES = {"realtime", "on_request"}

MODULE_TOP_KEYS = {"module", "inputs", "outputs", "request_params"}
PORT_KEYS = {"port", "type"}

EXPECTED_STEPS = {
    "frame_source": "frame_source",
    "seg_a": "seggpt",
    "seg_b": "seggpt",
    "offset": "geometry_compensation_ros",
}
EXPECTED_WIRES = {
    ("frame_source.frame", "seg_a.frame"),
    ("frame_source.frame", "seg_b.frame"),
    ("seg_a.segmentation", "offset.mark_a"),
    ("seg_b.segmentation", "offset.mark_b"),
}
EXPECTED_OUTPUTS = {"mark_offset": "offset.result"}
CAMERA_INPUT_PORTS = {"color"}
PROMPT_TARGETS = {"seg_a.prompt", "seg_b.prompt"}
SEGGPT_BASIS = "https://github.com/ycpss91255-lab/seggpt_ros/issues/3"


def load_toml(path):
    with path.open("rb") as f:
        return tomllib.load(f)


def split_endpoint(text):
    step, sep, port = text.partition(".")
    return step, port, bool(sep and step and port)


def load_modules():
    modules = {}
    for path in sorted(MODULES_DIR.glob("*/module.toml")):
        data = load_toml(path)
        name = data["module"]["name"]
        modules[name] = {
            "dir": path.parent.name,
            "data": data,
            "inputs": {p["port"]: p["type"] for p in data.get("inputs", [])},
            "outputs": {p["port"]: p["type"] for p in data.get("outputs", [])},
        }
    return modules


class TestMvp2dModuleFixtures(unittest.TestCase):
    def setUp(self):
        self.modules = load_modules()

    def test_fixture_modules_exist(self):
        self.assertEqual(set(self.modules), set(EXPECTED_STEPS.values()))

    def test_fixture_dir_matches_module_name(self):
        for name, mod in self.modules.items():
            with self.subTest(module=name):
                self.assertEqual(mod["dir"], name)

    def test_fixture_modules_follow_contract(self):
        for name, mod in self.modules.items():
            data = mod["data"]
            with self.subTest(module=name):
                self.assertLessEqual(set(data), MODULE_TOP_KEYS)
                self.assertEqual(set(data["module"]), {"name"})
                self.assertTrue(name)
                for side in ("inputs", "outputs"):
                    ports = data.get(side, [])
                    names = [p.get("port") for p in ports]
                    self.assertEqual(len(names), len(set(names)),
                                     f"{name}: duplicate {side} port")
                    for p in ports:
                        self.assertEqual(set(p), PORT_KEYS)
                        self.assertTrue(p["port"])
                        self.assertRegex(p["type"], MSG_TYPE_RE)
                self.assertFalse(set(mod["inputs"]) & set(mod["outputs"]),
                                 f"{name}: port is both input and output")

    def test_every_fixture_has_source(self):
        self.assertTrue(SOURCES.is_file(), f"missing file: {SOURCES}")
        entries = load_toml(SOURCES).get("module", [])
        by_name = {e.get("name"): e for e in entries}
        self.assertEqual(len(by_name), len(entries), "duplicate source entry")
        self.assertEqual(set(by_name), set(self.modules))
        for name, entry in by_name.items():
            with self.subTest(module=name):
                self.assertEqual(
                    set(entry), {"name", "status", "repo", "ref", "path", "basis"})
                self.assertIn(entry["status"], {"固定", "暫定"})
                self.assertTrue(entry["repo"].startswith("ycpss91255-lab/"))
                if entry["status"] == "固定":
                    self.assertTrue(entry["ref"], "固定 needs a ref")
                    self.assertTrue(entry["path"], "固定 needs a path")
                else:
                    self.assertTrue(entry["basis"].startswith("https://github.com/"),
                                    "暫定 needs a link to the decision")

    def test_seggpt_source_points_to_decision(self):
        entries = load_toml(SOURCES).get("module", [])
        by_name = {e.get("name"): e for e in entries}
        self.assertIn("seggpt", by_name)
        self.assertEqual(by_name["seggpt"].get("basis"), SEGGPT_BASIS)


class TestMvp2dPipeline(unittest.TestCase):
    def setUp(self):
        self.assertTrue(CONFIG.is_file(), f"missing file: {CONFIG}")
        self.config = load_toml(CONFIG)
        self.modules = load_modules()
        self.steps = {s.get("name"): s for s in self.config.get("step", [])}

    def _port_type(self, endpoint, side):
        step, port, ok = split_endpoint(endpoint)
        self.assertTrue(ok, f"bad endpoint {endpoint!r}")
        self.assertIn(step, self.steps, f"{endpoint}: unknown step")
        module = self.modules.get(self.steps[step].get("module"))
        self.assertIsNotNone(module, f"{endpoint}: no module.toml for step")
        ports = module[side]
        self.assertIn(port, ports, f"{endpoint}: not an {side[:-1]} port")
        return ports[port]

    def _assert_timeout(self, value):
        self.assertIs(type(value), int, "timeout_ms must be an integer")
        self.assertGreater(value, 0)

    def test_only_known_sections_and_keys(self):
        self.assertLessEqual(set(self.config), TOP_KEYS)
        self.assertLessEqual(set(self.config["pipeline"]), PIPELINE_KEYS)
        self.assertLessEqual(PIPELINE_REQUIRED, set(self.config["pipeline"]))
        self.assertLessEqual(set(self.config.get("modules", {})), MODULES_KEYS)
        for s in self.config.get("step", []):
            self.assertLessEqual(set(s), STEP_KEYS)
            self.assertLessEqual(STEP_REQUIRED, set(s))
        for i in self.config.get("input", []):
            self.assertEqual(set(i), INPUT_KEYS)
        for w in self.config.get("wire", []):
            self.assertLessEqual(set(w), WIRE_KEYS)
            self.assertLessEqual(WIRE_REQUIRED, set(w))
        for o in self.config.get("output", []):
            self.assertEqual(set(o), OUTPUT_KEYS)

    def test_pipeline_header(self):
        p = self.config["pipeline"]
        self.assertEqual(p["name"], "mvp_2d")
        self.assertIn(p["mode"], MODES)
        self._assert_timeout(p["timeout_ms"])
        self.assertNotIn("select_by", p)
        self.assertNotIn("default_branch", p)

    def test_steps(self):
        steps = self.config.get("step", [])
        self.assertEqual(len(steps), len(self.steps), "duplicate step name")
        self.assertEqual({n: s.get("module") for n, s in self.steps.items()},
                         EXPECTED_STEPS)
        for name, s in self.steps.items():
            with self.subTest(step=name):
                if "mode" in s:
                    self.assertIn(s["mode"], MODES)
                if "timeout_ms" in s:
                    self._assert_timeout(s["timeout_ms"])
                self.assertNotIn("branch", s)

    def test_wires(self):
        wires = self.config.get("wire", [])
        pairs = [(w["from"], w["to"]) for w in wires]
        self.assertEqual(len(pairs), len(set(pairs)), "duplicate wire")
        self.assertEqual(set(pairs), EXPECTED_WIRES)

    def test_wire_types_match_module_toml(self):
        for i, w in enumerate(self.config.get("wire", [])):
            with self.subTest(wire=i):
                self.assertEqual(self._port_type(w["from"], "outputs"),
                                 self._port_type(w["to"], "inputs"))

    def test_fan_out_topics_consistent(self):
        topics = {}
        for w in self.config.get("wire", []):
            topics.setdefault(w["from"], set()).add(w.get("topic"))
        for src, found in topics.items():
            with self.subTest(output=src):
                self.assertEqual(len(found), 1, f"{src}: different topics")

    def test_inputs_match_module_toml(self):
        for i in self.config.get("input", []):
            with self.subTest(input=i.get("name")):
                self.assertTrue(i["name"])
                self.assertTrue(i["topic"].startswith("/"),
                                "input topic must be absolute")
                self.assertRegex(i["type"], MSG_TYPE_RE)
                self.assertEqual(i["type"], self._port_type(i["to"], "inputs"))

    def test_input_names_and_topics_unique(self):
        inputs = self.config.get("input", [])
        names = [i["name"] for i in inputs]
        topics = [i["topic"] for i in inputs]
        self.assertEqual(len(names), len(set(names)))
        self.assertEqual(len(topics), len(set(topics)))

    def test_external_inputs_cover_camera_and_prompts(self):
        targets = {i["to"] for i in self.config.get("input", [])}
        for port in CAMERA_INPUT_PORTS:
            self.assertIn(f"frame_source.{port}", targets)
        self.assertLessEqual(PROMPT_TARGETS, targets)

    def test_external_inputs_only_feed_frame_source_and_prompts(self):
        for i in self.config.get("input", []):
            with self.subTest(input=i["name"]):
                step = split_endpoint(i["to"])[0]
                self.assertTrue(step == "frame_source" or i["to"] in PROMPT_TARGETS,
                                f"{i['to']} should not be an external input")

    def test_every_input_port_connected_once(self):
        targets = [w["to"] for w in self.config.get("wire", [])]
        targets += [i["to"] for i in self.config.get("input", [])]
        for name, s in self.steps.items():
            module = self.modules[s["module"]]
            for port in module["inputs"]:
                endpoint = f"{name}.{port}"
                with self.subTest(input=endpoint):
                    self.assertEqual(targets.count(endpoint), 1)

    def test_outputs_only_mark_offset(self):
        outputs = {o["name"]: o["from"] for o in self.config.get("output", [])}
        self.assertEqual(len(outputs), len(self.config.get("output", [])))
        self.assertEqual(outputs, EXPECTED_OUTPUTS)
        for endpoint in outputs.values():
            self._port_type(endpoint, "outputs")


if __name__ == "__main__":
    unittest.main()
