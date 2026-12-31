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
function(juce_add_gui_app target)
    message(STATUS "app ${target}: ${ARGN}")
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


APP = {"NAME": "bright-keys", "KIND": "app", "TITLE": '"Bright Keys"', "PATCH": "patch.yaml"}
CORE_FILES = {"core/Cargo.toml": "[package]", "core/Cargo.lock": "version = 4", "core/src/lib.rs": "",
              "core/src/calls/shout.rs": "", "generated/bindings.rs": ""}


def configure(arguments, patch_name="patch.yaml", page_files=(), settings="", other_files=()):
    """Configures a project holding only this declaration and returns CMake's output. `page_files` are the files
    its page has under screen/, `other_files` are further files of the product, and `settings` are CMake lines
    that stand for how Dandrum was configured."""
    with tempfile.TemporaryDirectory(prefix="dandrum product ") as temporary:
        project = Path(temporary)
        (project / patch_name).write_text("metadata: {name: Marked Patch}")
        for file in other_files:
            (project / file).parent.mkdir(parents=True, exist_ok=True)
            (project / file).write_text(CORE_FILES[file])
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
        self.assert_refused({"KIND": "synth"}, "KIND 'synth' must be one of: instrument;effect;app")

    def test_an_app_is_a_program_of_its_own_with_dandrums_main_and_no_plugin(self):
        output = configure(APP, settings=NODE)
        self.assertIn("app dandrum-product-bright-keys: COMPANY_NAME;Dandrum;PRODUCT_NAME;Bright Keys", output)
        self.assertNotIn("plugin dandrum-product-bright-keys", output)
        self.assertIn("sources of dandrum-product-bright-keys: PRIVATE;", output)
        sources = output.split("sources of dandrum-product-bright-keys: PRIVATE;")
        self.assertTrue(any("src/product-app/Main.cpp" in part.split(" ")[0] for part in sources[1:]), "the app's main is Dandrum's")
        self.assertIn("DANDRUM_PRODUCT_TITLE=\"Bright Keys\"", output)
        self.assertIn("DANDRUM_PRODUCT_IS_APP=1", output)
        self.assertIn("DANDRUM_PRODUCT_IS_PLUGIN=0", output)
        self.assertIn("embedded patch.yaml: metadata: {name: Marked Patch}", output)

    def test_a_products_code_is_dandrums_own_compiled_with_it_on_every_build(self):
        """A product has no copy of the plugin or window code, so a change to Dandrum's reaches it at the next build."""
        for arguments, sources in [(GOOD, ["src/patch-player/ProductEntry.cpp"]),
                                   ({**GOOD, "SCREEN": "screen"}, ["src/patch-player/ProductEntry.cpp", "src/patch-player/ProductScreenEditor.cpp"]),
                                   (APP, ["src/patch-player/ProductEntry.cpp", "src/product-app/ProductApp.cpp", "src/product-app/Main.cpp"])]:
            output = configure(arguments, page_files=PAGE_FILES, settings=BROWSER)
            listed = [part.split(" ")[0] for part in output.split("sources of dandrum-product-bright-keys: PRIVATE;")[1:]]
            for source in sources:
                with self.subTest(kind=arguments["KIND"], source=source):
                    named = [path for group in listed for path in group.split(";") if path.endswith(source)]
                    self.assertEqual(len(named), 1, listed)
                    self.assertTrue(Path(named[0]).resolve().is_relative_to(ROOT), "the source is in Dandrum's tree, not the product's")
                    self.assertTrue(Path(named[0]).is_file())

    def test_a_plugin_is_told_that_it_is_one(self):
        output = configure(GOOD)
        self.assertIn("DANDRUM_PRODUCT_IS_APP=0", output)
        self.assertIn("DANDRUM_PRODUCT_IS_PLUGIN=1", output)
        self.assertIn("DANDRUM_PRODUCT_IS_EFFECT=1", output)
        self.assertIn("DANDRUM_PRODUCT_IS_EFFECT=0", configure({**GOOD, "KIND": "instrument"}))

    def test_an_app_has_no_plugin_code_and_a_plugin_needs_one(self):
        self.assertIn("dandrum_add_product(bright-keys): an app is not a plugin and takes no PLUGIN_CODE",
                      configure({**APP, "PLUGIN_CODE": "Dbrk"}))
        arguments = {key: value for key, value in GOOD.items() if key != "PLUGIN_CODE"}
        self.assertIn("PLUGIN_CODE is required", configure(arguments))

    def test_an_apps_test_starts_it_without_a_page_or_a_display(self):
        with tempfile.TemporaryDirectory(prefix="dandrum product ") as temporary:
            project = Path(temporary)
            (project / "patch.yaml").write_text("modules: []")
            (project / "tests").mkdir()
            (project / "tests/AppTest.cpp").write_text("int main() {}")
            for file, text in PAGE_FILES.items():
                (project / "screen" / file).parent.mkdir(parents=True, exist_ok=True)
                (project / "screen" / file).write_text(text)
            (project / "CMakeLists.txt").write_text(
                "cmake_minimum_required(VERSION 3.22)\nproject(declaration NONE)\n" + STAND_INS + BROWSER
                + f'include("{ROOT.as_posix()}/cmake/DandrumProduct.cmake")\n'
                + 'dandrum_add_product(NAME solo KIND app TITLE "Solo" PATCH patch.yaml SCREEN screen)\n'
                + "dandrum_add_product_app_test(NAME solo)\ndandrum_add_product_app_test(NAME other)\n")
            done = subprocess.run([CMAKE, "-S", str(project), "-B", str(project / "build")], capture_output=True, text=True)
            output = " ".join((done.stdout + done.stderr).split())
        self.assertIn("app dandrum-product-solo: COMPANY_NAME;Dandrum;PRODUCT_NAME;Solo;NEEDS_WEB_BROWSER;TRUE", output)
        self.assertIn("patch player dandrum-product-solo: BROWSER", output)
        self.assertIn("program dandrum-product-solo-app-test: ", output)
        self.assertIn("patch player dandrum-product-solo-app-test: ", output)
        self.assertNotIn("patch player dandrum-product-solo-app-test: BROWSER", output, "the test needs no web view")
        self.assertIn("test: NAME;product-solo-app;COMMAND;dandrum-product-solo-app-test", output)
        self.assertIn("program dandrum-product-solo-webview-test: ", output, "and its page is tried in a real web view")
        self.assertIn("patch player dandrum-product-solo-webview-test: BROWSER", output)
        self.assertIn("dandrum_add_product_app_test(other): needs the app other and its tests/AppTest.cpp", output)

    def test_a_product_with_a_core_builds_and_tests_its_rust(self):
        output = configure({**GOOD, "SCREEN": "screen", "CORE": "core"}, page_files=PAGE_FILES, settings=BROWSER + NODE,
                           other_files=CORE_FILES)
        self.assertIn("test: NAME;product-bright-keys-core;", output)
        self.assertIn("test;--locked;--manifest-path;", output)
        self.assertIn("/core/Cargo.toml", output)
        self.assertIn("dandrum_add_product(bright-keys): CORE core has no Cargo.toml. Run: ./scaffold add core bright-keys",
                      configure({**GOOD, "CORE": "core"}))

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
