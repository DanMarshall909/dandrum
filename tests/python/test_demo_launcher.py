import contextlib
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import demo_launcher as launcher


class DemoLauncherTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="dandrum demos ")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name) / "checkout with spaces"
        (self.root / "scripts").mkdir(parents=True)
        shutil.copy(ROOT / "scripts/demos.json", self.root / "scripts/demos.json")
        self.addCleanup(os.chdir, Path.cwd())
        os.chdir(self.root)

    def invoke(self, *args):
        stdout, stderr = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
            code = launcher.main(list(args), self.root)
        return code, stdout.getvalue(), stderr.getvalue()

    def test_list_help_and_unknown_name(self):
        for args in [(), ("--list",), ("--help",), ("-h",)]:
            with self.subTest(args=args):
                code, output, error = self.invoke(*args)
                self.assertEqual(code, 0, error)
                for name in ["tb303", "sampler", "drums", "react303", "trigger", "filter-slint", "filter-jive", "trigger-slint"]:
                    self.assertIn(name, output)
                self.assertIn("silent mock", output)
                self.assertIn("embedded WebView", output)
                self.assertIn("unavailable", output)
        code, output, error = self.invoke("does-not-exist")
        self.assertEqual(code, 2)
        self.assertIn("does-not-exist", error)
        self.assertIn("Usage: ./demo", output)

    def test_resolve_local_then_sorted_compatible_worktrees(self):
        other = Path(self.temp.name) / "z other checkout"
        first = Path(self.temp.name) / "a first checkout"
        for checkout in [other, first]:
            (checkout / "web/trigger").mkdir(parents=True)
            (checkout / "web/trigger/package.json").write_text('{}')
            (checkout / "src/rust-engine").mkdir(parents=True)
            (checkout / "src/rust-engine/Cargo.toml").write_text('[package]')
        porcelain = f"worktree {other}\nHEAD abc\n\nworktree {first}\nHEAD def\n\n"
        with patch("subprocess.run") as run:
            run.return_value.stdout = porcelain
            code, output, error = self.invoke()
            self.assertEqual(code, 0, error)
            self.assertIn(str(first), output)
            self.assertNotIn(str(other), output)
            (self.root / "web/trigger").mkdir(parents=True)
            (self.root / "web/trigger/package.json").write_text('{}')
            code, output, error = self.invoke()
            self.assertIn(str(self.root), output)
            self.assertNotIn(str(first), output)
        (first / "src/rust-engine/Cargo.toml").unlink()
        with patch("subprocess.run") as run:
            run.return_value.stdout = porcelain
            (self.root / "web/trigger/package.json").unlink()
            _, output, _ = self.invoke()
            self.assertIn(str(other), output)
            self.assertNotIn(str(first), output)

    def test_native_availability_requires_its_target(self):
        (self.root / "CMakeLists.txt").write_text('juce_add_plugin(other PRODUCT_NAME "Other")')
        with patch("subprocess.run") as run:
            run.return_value.stdout = ""
            code, _, error = self.invoke("drums")
            self.assertEqual(code, 1)
            self.assertIn("unavailable", error)
            (self.root / "CMakeLists.txt").write_text('juce_add_console_app(dandrum-drum-machine-demo PRODUCT_NAME "Drums")')
            code, output, error = self.invoke()
            self.assertEqual(code, 0, error)
            self.assertEqual(output.count(str(self.root)), 1)

    def test_a_native_target_may_be_declared_in_the_demos_own_cmake_file(self):
        (self.root / "CMakeLists.txt").write_text("include(cmake/StudioTargets.cmake)")
        source = self.root / "cmake/StudioTargets.cmake"
        source.parent.mkdir(parents=True, exist_ok=True)
        source.write_text("add_executable(dandrum-studio-player-test test.cpp)")
        with patch("subprocess.run") as run:
            run.return_value.stdout = ""
            code, _, error = self.invoke("studio")
            self.assertEqual(code, 1)
            self.assertIn("dandrum-studio", error.replace("dandrum-studio-player-test", ""), "the missing target is named")
            source.write_text('juce_add_gui_app(dandrum-studio PRODUCT_NAME "dandrum-studio")')
            code, output, error = self.invoke()
            self.assertEqual(code, 0, error)
            self.assertEqual(output.count(str(self.root)), 1)

    def test_every_native_demo_of_this_checkout_is_available(self):
        root = Path(__file__).resolve().parents[2]
        demos = json.loads((root / "scripts/demos.json").read_text())
        lost = [demo["name"] for demo in demos if demo["kind"] == "native" and launcher.source_for(demo, [root]) is None]
        self.assertEqual(lost, [], "each is found in the checkout that lists it")

    def test_what_is_built_runs_with_nothing_compiled_or_installed(self):
        self.native_fixture("studio")
        commands = []
        with self.recorded_tools(commands):
            code, _, error = self.invoke(launcher.BUILT, "studio", "--", "render", "/music/my studio", "--bars", "4")
        self.assertEqual(code, 0, error)
        self.assertEqual(len(commands), 1, "the program alone is run")
        self.assertEqual(json.loads((self.root / "launched.json").read_text())[1], ["render", "/music/my studio", "--bars", "4"])

    def test_a_path_given_to_a_studio_is_from_where_the_person_is(self):
        self.native_fixture("studio")
        here = self.root / "my studio"
        here.mkdir()
        os.chdir(here)
        for words in [(launcher.BUILT, "studio"), ("studio",)]:
            with self.recorded_tools([]):
                code, _, error = self.invoke(*words, "--", "versions", ".")
            self.assertEqual(code, 0, error)
            self.assertEqual(json.loads((here / "launched.json").read_text()), [str(here), ["versions", "."]])
            (here / "launched.json").unlink()

    def test_what_is_not_built_says_how_to_build_it(self):
        self.native_fixture("studio").unlink()
        commands = []
        with self.recorded_tools(commands):
            code, _, error = self.invoke(launcher.BUILT, "studio")
        self.assertEqual(code, 1)
        self.assertEqual(commands, [])
        self.assertIn("./demo studio", error)

    def test_a_product_is_available_when_its_own_folder_declares_it(self):
        demo = {"name": "filter", "kind": "native", "source": "products/filter/product.cmake",
                "target": "dandrum-product-filter_Standalone"}
        (self.root / "CMakeLists.txt").write_text("include(products/products.cmake)\n")
        declaration = self.root / "products/filter/product.cmake"
        declaration.parent.mkdir(parents=True)
        declaration.write_text('dandrum_add_product(NAME other KIND effect TITLE "Other" PLUGIN_CODE Doth PATCH patch.yaml)\n')
        self.assertIsNone(launcher.source_for(demo, [self.root]), "another product's declaration is not this demo")
        declaration.write_text('# The filter.\ndandrum_add_product(NAME filter KIND effect\n    TITLE "Dandrum Filter" PLUGIN_CODE Dflt PATCH patch.yaml)\n')
        self.assertEqual(launcher.source_for(demo, [self.root]), self.root)
        # An app is launched as its own program, under the product's target with no standalone suffix.
        app = {"name": "filter", "kind": "native", "source": "products/filter/product.cmake", "target": "dandrum-product-filter"}
        declaration.write_text('dandrum_add_product(NAME filter KIND app\n    TITLE "Dandrum Filter" PATCH patch.yaml)\n')
        self.assertEqual(launcher.source_for(app, [self.root]), self.root)
        declaration.write_text('dandrum_add_product(KIND effect TITLE "Dandrum Filter (Stereo)" PLUGIN_CODE Dflt\n    PATCH patch.yaml NAME filter)\n')
        self.assertEqual(launcher.source_for(demo, [self.root]), self.root, "arguments come in any order")

    def test_direct_cmake_executable_is_discovered_without_juce(self):
        source = self.root / "ui/slint/README.md"
        source.parent.mkdir(parents=True)
        source.write_text("Silent UI catalog")
        demo = {"kind": "native", "source": "ui/slint/README.md", "target": "dandrum-slint-catalog"}
        cmake = self.root / "CMakeLists.txt"
        cmake.write_text("add_executable(dandrum-slint-catalog)\n")
        self.assertEqual(launcher.source_for(demo, [self.root]), self.root)
        cmake.write_text("add_executable(dandrum-slint-catalog main.cpp)\n")
        self.assertEqual(launcher.source_for(demo, [self.root]), self.root)
        for declaration in ["add_executable(other main.cpp)", "# add_executable(dandrum-slint-catalog main.cpp)"]:
            cmake.write_text(declaration + "\n")
            self.assertIsNone(launcher.source_for(demo, [self.root]))

    def test_slint_catalog_uses_isolated_native_build_and_forwards_arguments(self):
        artifact = self.native_fixture("slint-library", "build/slint-library", "Release")
        (self.root / "CMakeLists.txt").write_text("add_executable(dandrum-slint-catalog)\n")
        build = self.root / "build/slint-library"
        (build / "CMakeCache.txt").write_text("CMAKE_BUILD_TYPE:STRING=Release\n")
        default_cache = self.root / "build/CMakeCache.txt"
        default_cache.write_text("CMAKE_BUILD_TYPE:STRING=Debug\n")
        self.web_fixture("web/sampler")
        commands = []
        with self.recorded_tools(commands):
            code, _, error = self.invoke("slint-library", "--", "argument with spaces")
        self.assertEqual(code, 0, error)
        self.assertEqual(commands[0][0][1:], ["-S", str(self.root), "-B", str(build),
                         "-DDANDRUM_NATIVE_ONLY=ON", "-DDANDRUM_SLINT_LIBRARY_ONLY=ON", "-DCMAKE_BUILD_TYPE=Release"])
        self.assertEqual(commands[1][0][1:], ["--build", str(build), "--target", "dandrum-slint-catalog", "--config", "Release"])
        self.assertEqual(commands[2][0], [str(artifact), "argument with spaces"])
        self.assertEqual(default_cache.read_text(), "CMAKE_BUILD_TYPE:STRING=Debug\n")
        self.assertFalse((self.root / "web/sampler/node_modules").exists())

    def test_advanced_sampler_uses_native_build_and_preserves_forwarded_state(self):
        artifact = self.native_fixture("sampler-slint", "build/advanced-sampler", "Release")
        (self.root / "build/advanced-sampler/CMakeCache.txt").write_text("CMAKE_BUILD_TYPE:STRING=Release\n")
        (self.root / "CMakeLists.txt").write_text("add_executable(dandrum-advanced-sampler)\n")
        self.web_fixture("web/sampler")
        commands = []
        with self.recorded_tools(commands):
            code, _, error = self.invoke("sampler-slint", "--", "--state", "loop")
        self.assertEqual(code, 0, error)
        self.assertEqual(commands[0][0][1:], ["-S", str(self.root), "-B", str(self.root / "build/advanced-sampler"),
                         "-DDANDRUM_NATIVE_ONLY=ON", "-DDANDRUM_ADVANCED_SAMPLER_ONLY=ON", "-DCMAKE_BUILD_TYPE=Release"])
        self.assertEqual(commands[1][0][1:], ["--build", str(self.root / "build/advanced-sampler"), "--target", "dandrum-advanced-sampler", "--config", "Release"])
        self.assertEqual(commands[2][0], [str(artifact), "--state", "loop"])
        self.assertFalse((self.root / "web/sampler/node_modules").exists())

    def test_missing_sources_and_git_do_not_start_preparation(self):
        with patch("subprocess.run", side_effect=FileNotFoundError("git")) as run:
            code, _, error = self.invoke("trigger")
            self.assertEqual(code, 1)
            self.assertIn("web/trigger/package.json", error)
            self.assertEqual(run.call_count, 1)
        with patch("subprocess.run") as run:
            code, _, _ = self.invoke("unknown")
            self.assertEqual(code, 2)
            run.assert_not_called()

    def native_fixture(self, name="drums", build="build", configuration=""):
        entry = next(item for item in json.loads((self.root / "scripts/demos.json").read_text()) if item["name"] == name)
        target = entry["target"].removesuffix("_Standalone")
        (self.root / "CMakeLists.txt").write_text(f'juce_add_console_app({target} PRODUCT_NAME "Demo")')
        source = self.root / entry["source"]
        if not source.exists():
            source.parent.mkdir(parents=True, exist_ok=True)
            source.write_text("Demo source")
        parts = Path(entry["artifact"]).parts
        artifact = self.root / build / parts[0] / configuration / Path(*parts[1:])
        artifact.parent.mkdir(parents=True, exist_ok=True)
        artifact.write_text('#!/usr/bin/env python3\nimport json, os, sys\nfrom pathlib import Path\nPath("launched.json").write_text(json.dumps([os.getcwd(), sys.argv[1:]]))\n')
        artifact.chmod(0o755)
        return artifact

    def recorded_tools(self, commands):
        real_run = subprocess.run

        def run(command, **kwargs):
            if command[0] == "git":
                return subprocess.CompletedProcess(command, 0, stdout="")
            commands.append((command, kwargs))
            if Path(command[0]).name in {"cmake", "cmake.exe"} or command[0] == "npm":
                return subprocess.CompletedProcess(command, 0)
            return real_run(command, **kwargs)

        return patch("subprocess.run", side_effect=run)

    def test_native_build_launch_and_argument_forwarding(self):
        artifact = self.native_fixture()
        commands = []
        with self.recorded_tools(commands), patch.object(sys, "platform", "linux"):
            code, output, error = self.invoke("drums", "--", "--midi-input", "port with spaces")
        self.assertEqual(code, 0, error)
        self.assertIn(str(self.root), output)
        self.assertEqual(json.loads((self.root / "launched.json").read_text()), [str(self.root), ["--midi-input", "port with spaces"]])
        self.assertEqual(commands[0][0][1:], ["-S", str(self.root), "-B", str(self.root / "build")])
        self.assertEqual(commands[1][0][1:], ["--build", str(self.root / "build"), "--target", "dandrum-drum-machine-demo", "--config", "Release"])
        self.assertEqual(commands[2][0][0], str(artifact))
        for _, options in commands:
            self.assertEqual(options["cwd"], self.root)
        self.assertTrue(commands[0][1]["env"]["PATH"].startswith("/usr/bin:/bin:"))

    def test_empty_single_config_cache_launches_default_artifact(self):
        artifact = self.native_fixture()
        (self.root / "build/CMakeCache.txt").write_text('// ignored comment\nOTHER:STRING=value\nCMAKE_BUILD_TYPE:STRING=\n')
        commands = []
        with self.recorded_tools(commands):
            code, _, error = self.invoke("drums")
        self.assertEqual(code, 0, error)
        self.assertEqual(commands[-1][0], [str(artifact)])

    def test_native_configured_artifact_wins_over_stale_default(self):
        cases = [("sampler", "CMAKE_BUILD_TYPE:STRING=Debug", "Debug"),
                 ("drums", "CMAKE_BUILD_TYPE:STRING=RelWithDebInfo", "RelWithDebInfo"),
                 ("sampler", "CMAKE_CONFIGURATION_TYPES:STRING=Debug;Release", "Release"),
                 ("drums", "CMAKE_CONFIGURATION_TYPES:STRING=Debug;Release", "Release"),
                 ("sampler", "CMAKE_CONFIGURATION_TYPES:STRING=Debug", "Debug")]
        for name, cache, config in cases:
            with self.subTest(name=name, cache=cache):
                artifact = self.native_fixture(name)
                parts = artifact.relative_to(self.root / "build").parts
                configured = self.root / "build" / parts[0] / config / Path(*parts[1:])
                configured.parent.mkdir(parents=True, exist_ok=True)
                artifact.rename(configured)
                artifact.write_text('#!/usr/bin/env python3\nfrom pathlib import Path\nPath("stale.json").write_text("wrong app")\n')
                artifact.chmod(0o755)
                (self.root / "build/CMakeCache.txt").write_text(cache + '\n')
                commands = []
                with self.recorded_tools(commands), patch.object(sys, "platform", "darwin"):
                    code, _, error = self.invoke(name, "hello world")
                self.assertEqual(code, 0, error)
                self.assertEqual(commands[-1][0], [str(configured), "hello world"])
                self.assertEqual(commands[1][0][-2:], ["--config", config])
                self.assertEqual(json.loads((self.root / "launched.json").read_text()), [str(self.root), ["hello world"]])
                self.assertFalse((self.root / "stale.json").exists())

    def web_fixture(self, package="web/trigger"):
        directory = self.root / package
        directory.mkdir(parents=True, exist_ok=True)
        (directory / "package.json").write_text('{"scripts":{"dev":"vite"}}')
        (directory / "package-lock.json").write_text('{}')
        return directory

    def test_native_app_bundle_and_exe_artifact_paths(self):
        for name, build, product in [("tb303", "build", "Dandrum"),
                                     ("trigger-slint", "build/filter-ui-spikes", "Dandrum Trigger Slint")]:
            for layout in [f"{product}.app/Contents/MacOS/{product}", f"{product}.exe"]:
                with self.subTest(name=name, layout=layout):
                    self.assert_platform_artifact(name, build, layout)

    def assert_platform_artifact(self, name, build, layout):
        artifact = self.native_fixture(name, build)
        moved = artifact.parent / layout
        moved.parent.mkdir(parents=True, exist_ok=True)
        artifact.rename(moved)
        commands = []
        with self.recorded_tools(commands):
            code, _, error = self.invoke(name)
        self.assertEqual(code, 0, error)
        self.assertEqual(commands[-1][0], [str(moved)])
        moved.unlink()

    def test_browser_dependencies_and_argument_forwarding(self):
        package = self.web_fixture()
        commands = []
        with self.recorded_tools(commands):
            code, _, error = self.invoke("trigger", "--port", "9876")
        self.assertEqual(code, 0, error)
        self.assertEqual([cmd for cmd, _ in commands], [["npm", "ci"], ["npm", "run", "dev", "--", "--port", "9876"]])
        self.assertTrue(all(options["cwd"] == package for _, options in commands))
        (package / "node_modules").mkdir()
        (package / "node_modules/.package-lock.json").write_text('{}')
        commands.clear()
        with self.recorded_tools(commands):
            code, _, error = self.invoke("trigger")
        self.assertEqual(code, 0, error)
        self.assertEqual([cmd for cmd, _ in commands], [["npm", "run", "dev", "--"]])

    def test_embedded_react_uses_isolated_webview_build_and_required_dependency(self):
        self.native_fixture("react303", "build/demo-webview")
        self.web_fixture("web/tb303")
        sampler = self.web_fixture("web/sampler")
        commands = []
        with self.recorded_tools(commands):
            code, _, error = self.invoke("react303")
        self.assertEqual(code, 0, error)
        self.assertEqual(commands[0][0], ["npm", "ci"])
        self.assertEqual(commands[0][1]["cwd"], sampler)
        self.assertEqual(commands[1][0][1:], ["-S", str(self.root), "-B", str(self.root / "build/demo-webview"), "-DDANDRUM_NATIVE_ONLY=OFF"])
        self.assertEqual(commands[2][0][3:5], ["--target", "dandrum-plugin_Standalone"])

    def test_full_react_sampler_prepares_shell_and_selects_native_bundle(self):
        self.native_fixture("react-trigger", "build/trigger-webview")
        shell = self.web_fixture("web/trigger")
        self.web_fixture("web/sampler")
        commands = []
        with self.recorded_tools(commands):
            code, _, error = self.invoke("react-trigger")
        self.assertEqual(code, 0, error)
        self.assertTrue(any(command == ["npm", "ci"] and options["cwd"] == shell
                            for command, options in commands))
        self.assertTrue(any(command == ["npm", "run", "build:native"] and options["cwd"] == shell
                            for command, options in commands))
        configure = next(command for command, _ in commands if "-S" in command)
        self.assertIn("-DDANDRUM_TRIGGER_REACT=ON", configure)
        self.assertIn("-DDANDRUM_NATIVE_ONLY=OFF", configure)

    def test_studio_installs_what_it_is_served_with_and_opens_the_folder_given(self):
        self.native_fixture("studio")
        runtime = self.web_fixture("web/studio-runtime")
        commands = []
        with self.recorded_tools(commands):
            code, _, error = self.invoke("studio", "--", "/music/my studio")
        self.assertEqual(code, 0, error)
        npm = [(command, options["cwd"]) for command, options in commands if command[0] == "npm"]
        self.assertEqual(npm, [(["npm", "ci"], runtime)], "installed, and not built")
        self.assertEqual(json.loads((self.root / "launched.json").read_text())[1], ["/music/my studio"])

    def test_native_build_metadata_is_generic_and_skips_browser_dependencies(self):
        catalog = self.root / "scripts/demos.json"
        demos = json.loads(catalog.read_text())
        next(demo for demo in demos if demo["name"] == "drums").update(
            nativeOnly=True, buildDirectory="build/filter-ui-spikes",
            cmakeOptions=["DANDRUM_BUILD_FILTER_UI_SPIKES=ON", "CMAKE_BUILD_TYPE=Release"])
        catalog.write_text(json.dumps(demos))
        build = self.root / "build/filter-ui-spikes"
        artifact = self.native_fixture(build="build/filter-ui-spikes", configuration="Release")
        (build / "CMakeCache.txt").write_text("CMAKE_BUILD_TYPE:STRING=Release\n")
        default_cache = self.root / "build/CMakeCache.txt"
        default_cache.write_text("CMAKE_BUILD_TYPE:STRING=Debug\n")
        self.web_fixture("web/sampler")
        commands = []
        with self.recorded_tools(commands):
            code, _, error = self.invoke("drums", "--", "--input", "source with spaces.wav")
        self.assertEqual(code, 0, error)
        self.assertEqual(commands[0][0][1:], ["-S", str(self.root), "-B", str(build),
                         "-DDANDRUM_NATIVE_ONLY=ON", "-DDANDRUM_BUILD_FILTER_UI_SPIKES=ON", "-DCMAKE_BUILD_TYPE=Release"])
        self.assertEqual(commands[1][0][1:], ["--build", str(build), "--target", "dandrum-drum-machine-demo", "--config", "Release"])
        self.assertEqual(commands[2][0], [str(artifact), "--input", "source with spaces.wav"])
        self.assertEqual(json.loads((self.root / "launched.json").read_text()),
                         [str(self.root), ["--input", "source with spaces.wav"]])
        self.assertEqual(default_cache.read_text(), "CMAKE_BUILD_TYPE:STRING=Debug\n")

    def test_optional_build_metadata_preserves_react_flags_and_dependency_preparation(self):
        catalog = self.root / "scripts/demos.json"
        demos = json.loads(catalog.read_text())
        next(demo for demo in demos if demo["name"] == "react303").update(
            buildDirectory="build/custom-webview", cmakeOptions=["CMAKE_BUILD_TYPE=Debug"])
        catalog.write_text(json.dumps(demos))
        self.native_fixture("react303", "build/custom-webview", "Debug")
        self.web_fixture("web/sampler")
        (self.root / "build/custom-webview/CMakeCache.txt").write_text("CMAKE_BUILD_TYPE:STRING=Debug\n")
        commands = []
        with self.recorded_tools(commands):
            code, _, error = self.invoke("react303")
        self.assertEqual(code, 0, error)
        self.assertEqual(commands[0][0], ["npm", "ci"])
        self.assertEqual(commands[1][0][1:], ["-S", str(self.root), "-B", str(self.root / "build/custom-webview"),
                         "-DDANDRUM_NATIVE_ONLY=OFF", "-DCMAKE_BUILD_TYPE=Debug"])
        self.assertEqual(commands[2][0][-2:], ["--config", "Debug"])

    def test_filter_spikes_launch_their_registered_artifacts_and_forward_arguments(self):
        for name, product in [("filter-slint", "Dandrum Filter Slint"), ("filter-jive", "Dandrum Filter JIVE")]:
            with self.subTest(name=name):
                self.native_fixture(name, "build/filter-ui-spikes", "Release")
                build = self.root / "build/filter-ui-spikes"
                (build / "CMakeCache.txt").write_text("CMAKE_BUILD_TYPE:STRING=Release\n")
                commands = []
                with self.recorded_tools(commands):
                    code, _, error = self.invoke(name, "--", "argument with spaces")
                self.assertEqual(code, 0, error)
                expected = build / f"dandrum-{name}_artefacts/Release/Standalone" / product
                self.assertEqual(commands[-1][0], [str(expected), "argument with spaces"])
                self.assertEqual(json.loads((self.root / "launched.json").read_text()),
                                 [str(self.root), ["argument with spaces"]])

    def test_gui_preview_discovers_declaring_worktree_and_launches_isolated_artifact(self):
        # A README alone, including one beside a different GUI target, is insufficient.
        source = self.root / "spikes/trigger-slint/README.md"
        source.parent.mkdir(parents=True)
        source.write_text("Silent preview")
        (self.root / "CMakeLists.txt").write_text('juce_add_gui_app(other PRODUCT_NAME "Other")')
        other = Path(self.temp.name) / "preview checkout with spaces"
        shutil.copytree(self.root, other)
        (other / "CMakeLists.txt").write_text('juce_add_gui_app(dandrum-trigger-slint PRODUCT_NAME "Dandrum Trigger Slint")')
        (other / "src/rust-engine").mkdir(parents=True)
        (other / "src/rust-engine/Cargo.toml").write_text('[package]')
        original = self.root
        self.root = other
        artifact = self.native_fixture("trigger-slint", "build/filter-ui-spikes", "Release")
        (other / "CMakeLists.txt").write_text('juce_add_gui_app(dandrum-trigger-slint PRODUCT_NAME "Dandrum Trigger Slint")')
        build = other / "build/filter-ui-spikes"
        (build / "CMakeCache.txt").write_text("CMAKE_BUILD_TYPE:STRING=Release\n")
        self.web_fixture("web/sampler")
        self.root = original
        commands = []
        real_run = subprocess.run

        def run(command, **options):
            if command[0] == "git":
                return subprocess.CompletedProcess(command, 0, stdout=f"worktree {other}\nHEAD abc\n")
            commands.append(command)
            if Path(command[0]).name in {"cmake", "cmake.exe"}:
                return subprocess.CompletedProcess(command, 0)
            return real_run(command, **options)

        with patch("subprocess.run", side_effect=run):
            code, output, error = self.invoke("trigger-slint", "--", "argument with spaces")
        self.assertEqual(code, 0, error)
        self.assertIn(f"Launching trigger-slint from {other}", output)
        self.assertEqual(commands[0][1:], ["-S", str(other), "-B", str(build),
                         "-DDANDRUM_NATIVE_ONLY=ON", "-DDANDRUM_BUILD_TRIGGER_SLINT=ON", "-DCMAKE_BUILD_TYPE=Release"])
        self.assertEqual(commands[1][1:], ["--build", str(build), "--target", "dandrum-trigger-slint", "--config", "Release"])
        self.assertEqual(commands[2], [str(artifact), "argument with spaces"])
        self.assertEqual(json.loads((other / "launched.json").read_text()), [str(other), ["argument with spaces"]])
        self.assertFalse((original / "build").exists())

    def assert_native_failures(self, name, build="build", configuration=""):
        artifact = self.native_fixture(name, build, configuration)
        if configuration:
            (self.root / build / "CMakeCache.txt").write_text(f"CMAKE_BUILD_TYPE:STRING={configuration}\n")
        for fail_at, status in [("configure", 7), ("build", 8), ("app", 9), ("app", -15)]:
            commands = []

            def run(command, **options):
                if command[0] == "git":
                    return subprocess.CompletedProcess(command, 0, stdout="")
                commands.append(command)
                stage = "app" if command[0] == str(artifact) else "build" if "--build" in command else "configure"
                if stage == fail_at:
                    raise subprocess.CalledProcessError(status, command)
                return subprocess.CompletedProcess(command, 0)

            with self.subTest(stage=fail_at, status=status), patch("subprocess.run", side_effect=run):
                code, _, error = self.invoke(name)
                self.assertEqual(code, status if status > 0 else 128 - status)
                self.assertIn(f"ended with exit code {status}" if fail_at == "app" else "failed", error.lower())
                self.assertEqual(len(commands), {"configure": 1, "build": 2, "app": 3}[fail_at])

    def test_preparation_and_child_failures_stop_and_preserve_exit_codes(self):
        self.assert_native_failures("drums")
        self.web_fixture()
        with patch("subprocess.run") as run:
            run.side_effect = [subprocess.CompletedProcess(["git"], 0, stdout=""), subprocess.CalledProcessError(17, ["npm", "ci"])]
            code, _, error = self.invoke("trigger")
            self.assertEqual(code, 17)
            self.assertIn("npm", error)
            self.assertEqual(run.call_count, 2)

    def test_native_only_failures_stop_before_launching_or_preserve_child_status(self):
        self.web_fixture("web/sampler")
        self.assert_native_failures("filter-slint", "build/filter-ui-spikes", "Release")

    def test_missing_command_artifact_and_interruption_are_actionable(self):
        artifact = self.native_fixture()
        with patch("subprocess.run") as run:
            run.side_effect = [subprocess.CompletedProcess(["git"], 0, stdout=""), FileNotFoundError("cmake is missing")]
            code, _, error = self.invoke("drums")
            self.assertEqual(code, 127)
            self.assertIn("cmake", error)
        artifact.unlink()
        with self.recorded_tools([]):
            code, _, error = self.invoke("drums")
        self.assertEqual(code, 1)
        self.assertIn("missing artifact", error)
        self.assertIn("dandrum-drum-machine-demo", error)
        with patch("subprocess.run", side_effect=KeyboardInterrupt):
            code, _, error = self.invoke("drums")
        self.assertEqual(code, 130)
        self.assertNotIn("Traceback", error)


if __name__ == "__main__":
    unittest.main()
