"""A product declaration that would build a broken or confusable plugin is refused with the rule it broke."""
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CMAKE = shutil.which("cmake") or str(Path.home() / ".local/bin/cmake")
GOOD = {"NAME": "bright-keys", "KIND": "effect", "TITLE": '"Bright Keys"', "PLUGIN_CODE": "Dbrk", "PATCH": "patch.yaml"}


def configure(arguments):
    """Configures a project holding only this declaration and returns CMake's output."""
    with tempfile.TemporaryDirectory(prefix="dandrum product ") as temporary:
        project = Path(temporary)
        (project / "patch.yaml").write_text("modules: []\n")
        declaration = " ".join(f"{key} {value}" for key, value in arguments.items())
        (project / "CMakeLists.txt").write_text(
            "cmake_minimum_required(VERSION 3.22)\nproject(declaration NONE)\n"
            f'include("{ROOT.as_posix()}/cmake/DandrumProduct.cmake")\ndandrum_add_product({declaration})\n')
        done = subprocess.run([CMAKE, "-S", str(project), "-B", str(project / "build")], capture_output=True, text=True)
        return " ".join((done.stdout + done.stderr).split())


class ProductDeclarationTest(unittest.TestCase):
    def assert_refused(self, change, reason):
        output = configure({**GOOD, **change})
        self.assertIn(reason, output)

    def test_a_valid_declaration_reaches_the_plugin_build(self):
        # Without JUCE the first thing a valid declaration fails on is the plugin itself.
        self.assertIn('Unknown CMake command "juce_add_plugin"', configure(GOOD))

    def test_a_name_that_is_not_hyphenated_lower_case_is_refused(self):
        self.assert_refused({"NAME": "Bright_Keys"}, "NAME 'Bright_Keys' must be lower-case words joined by hyphens")

    def test_an_unknown_kind_is_refused_with_the_kinds_allowed(self):
        self.assert_refused({"KIND": "synth"}, "KIND 'synth' must be one of: instrument;effect")

    def test_a_plugin_code_another_plugin_uses_is_refused(self):
        for code in ("Dnpp", "Dnsm", "FlSl"):
            with self.subTest(code=code):
                self.assert_refused({"PLUGIN_CODE": code}, f"PLUGIN_CODE '{code}' is already used by another plugin")

    def test_a_malformed_plugin_code_is_refused(self):
        self.assert_refused({"PLUGIN_CODE": "dbrk"}, "must be four letters or digits starting with an upper-case letter")

    def test_a_missing_patch_is_refused_by_path(self):
        self.assert_refused({"PATCH": "missing.yaml"}, "missing.yaml does not exist")

    def test_a_missing_title_is_refused(self):
        arguments = {key: value for key, value in GOOD.items() if key != "TITLE"}
        self.assertIn("TITLE is required", configure(arguments))

    def test_an_unknown_argument_is_refused(self):
        self.assert_refused({"SCREEN": "screen"}, "unknown arguments SCREEN;screen")


if __name__ == "__main__":
    unittest.main()
