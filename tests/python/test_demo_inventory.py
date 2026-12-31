"""Catch catalog drift when independently launchable Dandrum demos change."""
import json
import re
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
from demo_launcher import (PRODUCT_APP_KIND, PRODUCT_COMMAND, PRODUCT_LISTING_BEGIN, PRODUCT_LISTING_END, PRODUCT_TARGET_PREFIX,
                           product_declaration)




def product_errors(root, demos, targets):
    """Products are declared in their own folders, so the root CMake file does not name them."""
    errors = []
    listing = root / "products/products.cmake"
    listed = []
    if listing.is_file():
        block = re.search(rf"{PRODUCT_LISTING_BEGIN}\n(.*?){PRODUCT_LISTING_END}", listing.read_text(), re.S)
        listed = block.group(1).split() if block else []
    folders = sorted(path.name for path in (root / "products").glob("*") if path.is_dir())
    for name in folders:
        declaration_file = root / "products" / name / "product.cmake"
        if not declaration_file.is_file():
            errors.append(f"product folder has no product.cmake: {name}")
            continue
        if name not in listed:
            errors.append(f"product folder is not listed in products/products.cmake: {name}")
            continue
        declaration = product_declaration(declaration_file.read_text())
        if declaration is None:
            errors.append(f"products/{name}/product.cmake does not call {PRODUCT_COMMAND}")
            continue
        missing = [key for key in ("NAME", "TITLE") if key not in declaration]
        if missing:
            errors.append(f"products/{name}/product.cmake declares no {' or '.join(missing)}")
            continue
        if declaration["NAME"] != name:
            errors.append(f"product in products/{name} is declared under another name: {declaration['NAME']}")
            continue
        target = PRODUCT_TARGET_PREFIX + name
        if target not in targets:
            errors.append(f"unregistered native demo: {target}")
            continue
        # An app is a program of its own; a plugin is launched in its standalone form.
        app = declaration.get("KIND") == PRODUCT_APP_KIND
        expected_target = target if app else f"{target}_Standalone"
        expected = f"{target}_artefacts/{declaration['TITLE']}" if app else f"{target}_artefacts/Standalone/{declaration['TITLE']}"
        for demo in demos:
            if demo.get("target", "").removesuffix("_Standalone") != target:
                continue
            if demo["target"] != expected_target:
                errors.append(f"wrong target for {demo['name']}: expected {expected_target}")
            elif demo["artifact"] != expected:
                errors.append(f"wrong artifact for {demo['name']}: expected {expected}")
    for name in listed:
        if name not in folders:
            errors.append(f"products/products.cmake lists a product with no folder: {name}")
    return errors


def inventory_errors(root):
    demos = json.loads((root / "scripts/demos.json").read_text())
    errors = []
    names = [demo["name"] for demo in demos]
    if len(set(names)) != len(names):
        errors.append("duplicate demo names")
    targets = {demo["target"].removesuffix("_Standalone"): demo for demo in demos if demo["kind"] == "native"}
    for kind, body in re.findall(r"^[ \t]*juce_add_(plugin|console_app|gui_app)\((.*?)\)", (root / "CMakeLists.txt").read_text(), re.S | re.M):
        target = body.split()[0]
        if kind == "plugin" and not re.search(r'\bFORMATS\b[^"]*\bStandalone\b', body):
            continue
        if target not in targets:
            errors.append(f"unregistered native demo: {target}")
            continue
        product = re.search(r'PRODUCT_NAME\s+"([^"]+)"', body).group(1)
        expected = f"{target}_artefacts/Standalone/{product}" if kind == "plugin" else f"{target}_artefacts/{product if kind == 'gui_app' else target}"
        for demo in demos:
            if demo.get("target", "").removesuffix("_Standalone") == target and demo["artifact"] != expected:
                errors.append(f"wrong artifact for {demo['name']}: expected {expected}")
    errors += product_errors(root, demos, targets)
    # Plain CMake UI executables need catalog entries too. Test/smoke programs
    # whose declared sources live under tests/ are verification targets, not demos.
    for body in re.findall(r"^[ \t]*add_executable\((.*?)\)", (root / "CMakeLists.txt").read_text(), re.S | re.M):
        if not body.split():
            continue
        target = body.split()[0]
        if re.search(r"\b(?:ALIAS|IMPORTED)\b|(?:^|[\s/])tests/", body):
            continue
        if target not in targets:
            errors.append(f"unregistered native demo: {target}")
    sources = {demo["source"] for demo in demos if demo["kind"] == "web"}
    for manifest in sorted((root / "web").glob("*/package.json")):
        if "dev" in json.loads(manifest.read_text()).get("scripts", {}):
            source = manifest.relative_to(root).as_posix()
            if source not in sources:
                errors.append(f"unregistered browser demo: {source}")
    return errors


class DemoInventoryTest(unittest.TestCase):
    def test_repository_demo_inventory_is_registered(self):
        self.assertEqual(inventory_errors(ROOT), [], "Update scripts/demos.json when demos change")

    def test_filter_spikes_register_isolated_native_only_standalone_demos(self):
        demos = {demo["name"]: demo for demo in json.loads((ROOT / "scripts/demos.json").read_text())}
        for name, product in [("filter-slint", "Dandrum Filter Slint"), ("filter-jive", "Dandrum Filter JIVE")]:
            with self.subTest(name=name):
                self.assertIn(name, demos)
                demo = demos[name]
                target = f"dandrum-{name}"
                self.assertEqual(demo["kind"], "native")
                self.assertEqual(demo["source"], "spikes/filter-ui/README.md")
                self.assertEqual(demo["target"], f"{target}_Standalone")
                self.assertEqual(demo["artifact"], f"{target}_artefacts/Standalone/{product}")
                self.assertTrue(demo["nativeOnly"])
                self.assertEqual(demo["buildDirectory"], "build/filter-ui-spikes")
                self.assertEqual(demo["cmakeOptions"], ["DANDRUM_BUILD_FILTER_UI_SPIKES=ON", "CMAKE_BUILD_TYPE=Release"])

    def test_trigger_slint_registers_silent_isolated_native_gui_preview(self):
        demos = {demo["name"]: demo for demo in json.loads((ROOT / "scripts/demos.json").read_text())}
        self.assertIn("trigger-slint", demos)
        demo = demos["trigger-slint"]
        self.assertIn("silent macro preview", demo["description"])
        self.assertEqual(demo["kind"], "native")
        self.assertEqual(demo["source"], "spikes/trigger-slint/README.md")
        self.assertEqual(demo["target"], "dandrum-trigger-slint")
        self.assertEqual(demo["artifact"], "dandrum-trigger-slint_artefacts/Dandrum Trigger Slint")
        self.assertTrue(demo["nativeOnly"])
        self.assertEqual(demo["buildDirectory"], "build/filter-ui-spikes")
        self.assertEqual(demo["cmakeOptions"], ["DANDRUM_BUILD_TRIGGER_SLINT=ON", "CMAKE_BUILD_TYPE=Release"])

    def test_slint_library_registers_a_silent_isolated_plain_cmake_catalog(self):
        demos = {demo["name"]: demo for demo in json.loads((ROOT / "scripts/demos.json").read_text())}
        self.assertIn("slint-library", demos)
        demo = demos["slint-library"]
        self.assertIn("silent UI catalog", demo["description"])
        self.assertEqual(demo["kind"], "native")
        self.assertEqual(demo["source"], "ui/slint/README.md")
        self.assertEqual(demo["target"], "dandrum-slint-catalog")
        self.assertEqual(demo["artifact"], "slint-catalog/dandrum-slint-catalog")
        self.assertTrue(demo["nativeOnly"])
        self.assertEqual(demo["buildDirectory"], "build/slint-library")
        self.assertEqual(demo["cmakeOptions"], ["DANDRUM_SLINT_LIBRARY_ONLY=ON", "CMAKE_BUILD_TYPE=Release"])
        self.assertIsNotNone(re.search(r"add_executable\(dandrum-slint-catalog\)", (ROOT / "CMakeLists.txt").read_text()), "Root CMake must declare the catalog target")

    def test_guard_names_missing_native_and_browser_demos_and_wrong_artifacts(self):
        with tempfile.TemporaryDirectory(prefix="dandrum inventory ") as temporary:
            root = Path(temporary)
            (root / "scripts").mkdir()
            shutil.copy(ROOT / "scripts/demos.json", root / "scripts/demos.json")
            shutil.copy(ROOT / "CMakeLists.txt", root / "CMakeLists.txt")
            self.assertEqual(inventory_errors(root), [])
            original = (root / "CMakeLists.txt").read_text()
            (root / "CMakeLists.txt").write_text(original + '\nadd_executable(new-native-demo main.cpp)\n')
            self.assertEqual(inventory_errors(root), ["unregistered native demo: new-native-demo"])
            (root / "CMakeLists.txt").write_text(original + '\nadd_executable(new-unit-test tests/cpp/new.cpp)\n')
            self.assertEqual(inventory_errors(root), [])
            (root / "CMakeLists.txt").write_text(original + '\njuce_add_console_app(new-demo PRODUCT_NAME "New Demo")\n')
            self.assertEqual(inventory_errors(root), ["unregistered native demo: new-demo"])
            (root / "CMakeLists.txt").write_text(original + '\njuce_add_plugin(new-plugin\n FORMATS\n  VST3 Standalone\n PRODUCT_NAME "New Plugin")\n')
            self.assertEqual(inventory_errors(root), ["unregistered native demo: new-plugin"])
            (root / "CMakeLists.txt").write_text(original + '\njuce_add_gui_app(new-gui PRODUCT_NAME "New GUI")\n')
            self.assertEqual(inventory_errors(root), ["unregistered native demo: new-gui"])
            gui = original
            if not re.search(r'juce_add_gui_app\(\s*dandrum-trigger-slint\s', original):
                gui += '\njuce_add_gui_app(dandrum-trigger-slint PRODUCT_NAME "Dandrum Trigger Slint")\n'
            (root / "CMakeLists.txt").write_text(gui)
            self.assertEqual(inventory_errors(root), [])
            catalog = root / "scripts/demos.json"
            demos = json.loads(catalog.read_text())
            next(demo for demo in demos if demo["name"] == "trigger-slint")["artifact"] = "stale/gui"
            catalog.write_text(json.dumps(demos))
            self.assertEqual(inventory_errors(root), ["wrong artifact for trigger-slint: expected dandrum-trigger-slint_artefacts/Dandrum Trigger Slint"])
            shutil.copy(ROOT / "scripts/demos.json", catalog)
            (root / "CMakeLists.txt").write_text(original)
            package = root / "web/new-preview/package.json"
            package.parent.mkdir(parents=True)
            package.write_text('{"scripts":{"dev":"vite"}}')
            self.assertEqual(inventory_errors(root), ["unregistered browser demo: web/new-preview/package.json"])
            package.unlink()
            demos = json.loads((root / "scripts/demos.json").read_text())
            demos[0]["artifact"] = "stale/path"
            (root / "scripts/demos.json").write_text(json.dumps(demos))
            self.assertEqual(inventory_errors(root), ["wrong artifact for tb303: expected dandrum-plugin_artefacts/Standalone/Dandrum"])

    def test_guard_names_unregistered_misregistered_and_unlisted_products(self):
        with tempfile.TemporaryDirectory(prefix="dandrum products ") as temporary:
            root = Path(temporary)
            (root / "scripts").mkdir()
            shutil.copy(ROOT / "scripts/demos.json", root / "scripts/demos.json")
            shutil.copy(ROOT / "CMakeLists.txt", root / "CMakeLists.txt")
            product = root / "products/alpha/product.cmake"
            product.parent.mkdir(parents=True)
            product.write_text('dandrum_add_product(NAME alpha KIND effect\n    TITLE "Alpha Echo" PLUGIN_CODE Dalp PATCH patch.yaml)\n')
            listing = root / "products/products.cmake"
            listing.write_text("set(DANDRUM_PRODUCTS\n    # products:begin\n    alpha\n    # products:end\n)\n")
            self.assertEqual(inventory_errors(root), ["unregistered native demo: dandrum-product-alpha"])
            catalog = root / "scripts/demos.json"
            demos = json.loads(catalog.read_text())
            entry = {"name": "alpha", "description": "Alpha", "kind": "native", "source": "products/alpha/product.cmake",
                     "target": "dandrum-product-alpha_Standalone", "artifact": "stale/alpha"}
            catalog.write_text(json.dumps(demos + [entry]))
            self.assertEqual(inventory_errors(root), ["wrong artifact for alpha: expected dandrum-product-alpha_artefacts/Standalone/Alpha Echo"])
            entry["artifact"] = "dandrum-product-alpha_artefacts/Standalone/Alpha Echo"
            catalog.write_text(json.dumps(demos + [entry]))
            self.assertEqual(inventory_errors(root), [])
            listing.write_text("set(DANDRUM_PRODUCTS\n    # products:begin\n    # products:end\n)\n")
            self.assertEqual(inventory_errors(root), ["product folder is not listed in products/products.cmake: alpha"])
            listing.write_text("set(DANDRUM_PRODUCTS\n    # products:begin\n    alpha\n    beta\n    # products:end\n)\n")
            self.assertEqual(inventory_errors(root), ["products/products.cmake lists a product with no folder: beta"])
            # An app is launched as its own program, where a plugin is launched in its standalone form.
            listing.write_text("set(DANDRUM_PRODUCTS\n    # products:begin\n    alpha\n    # products:end\n)\n")
            product.write_text('dandrum_add_product(NAME alpha KIND app TITLE "Alpha Echo" PATCH patch.yaml)\n')
            self.assertEqual(inventory_errors(root), ["wrong target for alpha: expected dandrum-product-alpha"])
            entry["target"] = "dandrum-product-alpha"
            catalog.write_text(json.dumps(demos + [entry]))
            self.assertEqual(inventory_errors(root), ["wrong artifact for alpha: expected dandrum-product-alpha_artefacts/Alpha Echo"])
            entry["artifact"] = "dandrum-product-alpha_artefacts/Alpha Echo"
            catalog.write_text(json.dumps(demos + [entry]))
            self.assertEqual(inventory_errors(root), [])
            entry.update(target="dandrum-product-alpha_Standalone", artifact="dandrum-product-alpha_artefacts/Standalone/Alpha Echo")
            catalog.write_text(json.dumps(demos + [entry]))
            product.write_text('dandrum_add_product(NAME gamma KIND effect TITLE "Alpha Echo" PLUGIN_CODE Dalp PATCH patch.yaml)\n')
            listing.write_text("set(DANDRUM_PRODUCTS\n    # products:begin\n    alpha\n    # products:end\n)\n")
            self.assertEqual(inventory_errors(root), ["product in products/alpha is declared under another name: gamma"])
            good = [entry]
            for text, artifact_title in [('dandrum_add_product(KIND effect TITLE Alpha NAME alpha PLUGIN_CODE Dalp PATCH patch.yaml)\n', "Alpha"),
                                         ('dandrum_add_product(NAME alpha KIND effect TITLE "Alpha (Stereo)" PLUGIN_CODE Dalp PATCH patch.yaml)\n', "Alpha (Stereo)")]:
                with self.subTest(declaration=text):
                    product.write_text(text)
                    entry["artifact"] = f"dandrum-product-alpha_artefacts/Standalone/{artifact_title}"
                    catalog.write_text(json.dumps(demos + good))
                    self.assertEqual(inventory_errors(root), [])
            product.write_text("# nothing declared yet\n")
            self.assertEqual(inventory_errors(root), ["products/alpha/product.cmake does not call dandrum_add_product"])
            product.write_text("dandrum_add_product(NAME alpha KIND effect PLUGIN_CODE Dalp PATCH patch.yaml)\n")
            self.assertEqual(inventory_errors(root), ["products/alpha/product.cmake declares no TITLE"])
            product.unlink()
            self.assertEqual(inventory_errors(root), ["product folder has no product.cmake: alpha"])

    def test_the_filter_product_is_a_launchable_demo(self):
        demos = {demo["name"]: demo for demo in json.loads((ROOT / "scripts/demos.json").read_text())}
        self.assertIn("filter", demos)
        self.assertEqual(demos["filter"]["target"], "dandrum-product-filter_Standalone")
        self.assertEqual(demos["filter"]["source"], "products/filter/product.cmake")
        self.assertTrue((ROOT / "products/filter/product.cmake").is_file())


if __name__ == "__main__":
    unittest.main()
