"""A product declaration that would build a broken or confusable plugin is refused with the rule it broke."""
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CMAKE = shutil.which("cmake") or str(Path.home() / ".local/bin/cmake")
BROWSER = "set(DANDRUM_BROWSER_ENABLED TRUE)\n"
NODE = "set(DANDRUM_NODE_EXECUTABLE node)\n"
GOOD = {"NAME": "bright-keys", "KIND": "effect", "TITLE": '"Bright Keys"', "PLUGIN_CODE": "Dbrk", "PATCH": "patch.yaml"}


# Stand-ins for what JUCE and the Patch Player provide, so that a declaration can be followed to the plugin it asks for.
STAND_INS = """
function(juce_add_plugin target)
    message(STATUS "plugin ${target}: ${ARGN}")
endfunction()
function(juce_add_binary_data target)
    cmake_parse_arguments(DATA "" "" "SOURCES" ${ARGN})
    foreach(source ${DATA_SOURCES})
        file(READ ${source} embedded)
        get_filename_component(name ${source} NAME)
        message(STATUS "embedded ${name}: ${embedded}")
    endforeach()
    add_custom_target(${target})
endfunction()
function(dandrum_configure_patch_player target)
    message(STATUS "patch player ${target}: ${ARGN}")
    add_custom_target(${target})
endfunction()
function(target_sources target)
    message(STATUS "sources of ${target}: ${ARGN}")
endfunction()
function(target_link_libraries)
endfunction()
function(target_include_directories)
endfunction()
function(target_compile_definitions target)
    message(STATUS "definitions of ${target}: ${ARGN}")
endfunction()
function(set_target_properties)
endfunction()
function(add_test)
    message(STATUS "test: ${ARGN}")
endfunction()
function(set_tests_properties)
endfunction()
function(juce_link_with_embedded_linux_subprocess)
endfunction()
function(add_executable target)
    message(STATUS "program ${target}: ${ARGN}")
endfunction()
"""
PAGE_FILES = {"dist/index.html": "<!doctype html>", "dist/app.js": "page();", "dist/app.css": "body{}",
              "public/product.js": "window.product = 1;"}


def configure(arguments, patch_name="patch.yaml", page_files=(), settings=""):
    """Configures a project holding only this declaration and returns CMake's output. `page_files` are the files
    its page has under screen/, and `settings` are CMake lines that stand for how Dandrum was configured."""
    with tempfile.TemporaryDirectory(prefix="dandrum product ") as temporary:
        project = Path(temporary)
        (project / patch_name).write_text("metadata: {name: Marked Patch}")
        for file in page_files:
            (project / "screen" / file).parent.mkdir(parents=True, exist_ok=True)
            (project / "screen" / file).write_text(PAGE_FILES[file])
        declaration = " ".join(f"{key} {value}" for key, value in arguments.items())
        (project / "CMakeLists.txt").write_text(
            "cmake_minimum_required(VERSION 3.22)\nproject(declaration NONE)\n" + STAND_INS + settings
            + f'include("{ROOT.as_posix()}/cmake/DandrumProduct.cmake")\ndandrum_add_product({declaration})\n')
        done = subprocess.run([CMAKE, "-S", str(project), "-B", str(project / "build")], capture_output=True, text=True)
        return " ".join((done.stdout + done.stderr).split())


class ProductDeclarationTest(unittest.TestCase):
    def assert_refused(self, change, reason):
        output = configure({**GOOD, **change})
        self.assertIn(reason, output)

    def test_a_valid_declaration_asks_for_a_plugin_of_its_own(self):
        output = configure(GOOD)
        self.assertIn("plugin dandrum-product-bright-keys:", output)
        self.assertIn("PLUGIN_CODE;Dbrk", output)
        self.assertIn("IS_SYNTH;FALSE", output)
        self.assertIn("PRODUCT_NAME;Bright Keys", output)
        self.assertIn("IS_SYNTH;TRUE", configure({**GOOD, "KIND": "instrument"}))
        self.assertIn("PLUGIN_CODE;Dflt", configure({**GOOD, "PLUGIN_CODE": "Dflt"}), "the example in the function's own notes is free")

    def test_a_patch_of_any_file_name_is_embedded_under_the_name_the_plugin_reads(self):
        output = configure({**GOOD, "PATCH": "sound.yaml"}, patch_name="sound.yaml")
        self.assertIn("embedded patch.yaml: metadata: {name: Marked Patch}", output)

    def test_two_products_cannot_share_a_plugin_code(self):
        with tempfile.TemporaryDirectory(prefix="dandrum product ") as temporary:
            project = Path(temporary)
            (project / "patch.yaml").write_text("modules: []")
            call = 'dandrum_add_product(NAME {} KIND effect TITLE "T" PLUGIN_CODE Dbrk PATCH patch.yaml)\n'
            (project / "CMakeLists.txt").write_text(
                "cmake_minimum_required(VERSION 3.22)\nproject(declaration NONE)\n" + STAND_INS
                + f'include("{ROOT.as_posix()}/cmake/DandrumProduct.cmake")\n' + call.format("first") + call.format("second"))
            done = subprocess.run([CMAKE, "-S", str(project), "-B", str(project / "build")], capture_output=True, text=True)
            self.assertIn("dandrum_add_product(second): PLUGIN_CODE 'Dbrk' is already used", " ".join(done.stderr.split()))

    def test_a_name_that_is_not_hyphenated_lower_case_is_refused(self):
        self.assert_refused({"NAME": "Bright_Keys"}, "NAME 'Bright_Keys' must be lower-case words joined by hyphens")

    def test_an_unknown_kind_is_refused_with_the_kinds_allowed(self):
        self.assert_refused({"KIND": "synth"}, "KIND 'synth' must be one of: instrument;effect")

    def test_a_plugin_code_another_plugin_uses_is_refused(self):
        for code in ("Dnpp", "Dnsm", "FlSl", "Dndm"):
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
        self.assert_refused({"PAGE": "screen"}, "unknown arguments PAGE;screen")

    def test_a_product_with_a_page_shows_it_in_a_web_view_where_the_build_has_one(self):
        output = configure({**GOOD, "SCREEN": "screen"}, page_files=PAGE_FILES, settings=BROWSER + NODE)
        self.assertIn("NEEDS_WEB_BROWSER;TRUE", output)
        self.assertIn("patch player dandrum-product-bright-keys: BROWSER", output)
        for file, text in PAGE_FILES.items():
            self.assertIn(f"embedded {Path(file).name}: {text}", output, "the built page and the product's details are embedded")
        self.assertIn("ProductScreenEditor.cpp", output)
        self.assertIn("DANDRUM_PRODUCT_SCREEN=1", output)
        self.assertIn("test: NAME;product-bright-keys-screen;COMMAND;node;--test;", output)
        self.assertIn("/screen/tests/page.test.mjs", output)
        self.assertIn("program dandrum-product-bright-keys-webview-test: ", output)
        self.assertIn("test: NAME;product-bright-keys-webview;", output, "the page is tried in a real web view")

    def test_a_product_with_a_page_shows_the_knobs_in_a_build_without_a_web_view(self):
        output = configure({**GOOD, "SCREEN": "screen"}, page_files=PAGE_FILES, settings=NODE)
        self.assertIn("NEEDS_WEB_BROWSER;FALSE", output)
        self.assertIn("patch player dandrum-product-bright-keys: ", output)
        self.assertNotIn("patch player dandrum-product-bright-keys: BROWSER", output)
        self.assertNotIn("embedded app.js", output)
        self.assertNotIn("ProductScreenEditor.cpp", output)
        self.assertNotIn("DANDRUM_PRODUCT_SCREEN", output)
        self.assertNotIn("webview", output)
        self.assertIn("test: NAME;product-bright-keys-screen;", output, "its page is still tested")

    def test_a_product_without_a_page_asks_for_no_web_view(self):
        output = configure(GOOD, settings=BROWSER + NODE)
        self.assertIn("NEEDS_WEB_BROWSER;FALSE", output)
        self.assertNotIn("ProductScreenEditor.cpp", output)
        self.assertNotIn("product-bright-keys-screen", output)

    def test_a_page_that_was_never_built_or_generated_is_refused_with_the_commands_that_make_it(self):
        for missing in PAGE_FILES:
            with self.subTest(missing=missing):
                output = configure({**GOOD, "SCREEN": "screen"}, page_files=[file for file in PAGE_FILES if file != missing],
                                   settings=BROWSER)
                self.assertIn(f"dandrum_add_product(bright-keys): SCREEN screen has no {missing}. Run: ./scaffold regenerate bright-keys "
                              "&& npm ci --prefix products/bright-keys/screen && npm run build --prefix products/bright-keys/screen", output)


if __name__ == "__main__":
    unittest.main()
