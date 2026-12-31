"""The scaffold creates a product that is registered everywhere, refuses what it cannot create safely, and keeps
generated files in step with each product's declaration."""
import contextlib
import hashlib
import io
import json
import shutil
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
sys.path.insert(0, str(ROOT / "tests/python"))
import scaffold
from test_demo_inventory import inventory_errors

COPIED = ["CMakeLists.txt", scaffold.README, "cmake", "products", scaffold.CATALOG, scaffold.TEMPLATES]


def tree(root):
    """Every file under root with a hash of its bytes, to show that nothing changed."""
    return {path.relative_to(root).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest()
            for path in sorted(root.rglob("*")) if path.is_file()}


class ScaffoldTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="dandrum scaffold ")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name) / "checkout with spaces"
        for item in COPIED:
            source, target = ROOT / item, self.root / item
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copytree(source, target) if source.is_dir() else shutil.copy(source, target)

    def run_scaffold(self, *args):
        stdout, stderr = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
            code = scaffold.main(list(args), self.root)
        return code, stdout.getvalue(), stderr.getvalue()

    def assert_refused(self, args, reason):
        before = tree(self.root)
        code, _, error = self.run_scaffold(*args)
        self.assertEqual(code, 1, error)
        self.assertIn(reason, error)
        self.assertEqual(tree(self.root), before, "a refusal changes nothing")

    def declaration(self, name):
        return json.loads((self.root / "products" / name / scaffold.DECLARATION).read_text())

    def test_a_new_instrument_is_created_registered_and_launchable(self):
        code, output, error = self.run_scaffold("new", "instrument", "bright-keys")
        self.assertEqual(code, 0, error)
        product = self.root / "products/bright-keys"
        for file in ["product.json", "product.cmake", "patch.yaml", "README.md", "tests/HostTest.cpp"]:
            self.assertTrue((product / file).is_file(), file)
            self.assertIn(f"products/bright-keys/{file}", output)
        self.assertEqual(self.declaration("bright-keys"), {
            "name": "bright-keys", "kind": "instrument", "title": "Dandrum Bright Keys",
            "description": "Dandrum Bright Keys — a new instrument product, real Rust audio",
            "pluginCode": "Dbke", "patch": "patch.yaml", "scaffoldVersion": scaffold.SCAFFOLD_VERSION})
        build = (product / "product.cmake").read_text()
        self.assertTrue(build.startswith(scaffold.GENERATED_MARK))
        self.assertIn('dandrum_add_product(NAME bright-keys KIND instrument\n    TITLE "Dandrum Bright Keys" PLUGIN_CODE Dbke PATCH patch.yaml)', build)
        self.assertIn("dandrum_add_product_host_test(NAME bright-keys)", build)
        self.assertNotIn("{{", "".join(path.read_text() for path in product.rglob("*") if path.is_file()))
        for changed in [scaffold.LISTING, scaffold.CATALOG, "README.md"]:
            self.assertIn(changed, output)
        self.assertIn("./demo bright-keys", output)
        self.assertEqual(inventory_errors(self.root), [], "the catalog guard accepts the new product")
        demos = {demo["name"]: demo for demo in json.loads((self.root / scaffold.CATALOG).read_text())}
        self.assertEqual(demos["bright-keys"]["artifact"], "dandrum-product-bright-keys_artefacts/Standalone/Dandrum Bright Keys")
        self.assertIn("./demo bright-keys", (self.root / scaffold.README).read_text())
        self.assertEqual(self.run_scaffold("check")[0], 0)

    def test_a_new_effect_starts_from_the_effect_templates(self):
        code, output, error = self.run_scaffold("new", "effect", "warm-tape", "--title", "Warm Tape", "--plugin-code", "Wtap",
                                                "--description", "Tape warmth, real Rust audio")
        self.assertEqual(code, 0, error)
        declaration = self.declaration("warm-tape")
        self.assertEqual((declaration["kind"], declaration["title"], declaration["pluginCode"], declaration["description"]),
                         ("effect", "Warm Tape", "Wtap", "Tape warmth, real Rust audio"))
        self.assertIn("direction: input, signal: audio", (self.root / "products/warm-tape/patch.yaml").read_text())
        self.assertIn("# Tape warmth, real Rust audio", (self.root / scaffold.README).read_text())
        self.assertEqual(inventory_errors(self.root), [])

    def test_scaffolding_the_filter_again_reproduces_its_declaration_and_generated_files(self):
        original = self.declaration("filter")
        kept = {file: (self.root / "products/filter" / file).read_bytes() for file in ["product.json", "product.cmake"]}
        shutil.rmtree(self.root / "products/filter")
        for shared, mark in [(scaffold.LISTING, "    filter"), (scaffold.CATALOG, '"name":"filter"'), ("README.md", "./demo filter ")]:
            path = self.root / shared
            path.write_text("\n".join(line for line in path.read_text().split("\n") if not line.startswith(mark) and mark not in line[:20]))
        code, _, error = self.run_scaffold("new", "effect", "filter", "--title", original["title"],
                                           "--plugin-code", original["pluginCode"], "--description", original["description"])
        self.assertEqual(code, 0, error)
        for file, content in kept.items():
            self.assertEqual((self.root / "products/filter" / file).read_bytes(), content, file)
        entry = lambda root: next(demo for demo in json.loads((root / scaffold.CATALOG).read_text()) if demo["name"] == "filter")
        self.assertEqual(entry(self.root), entry(ROOT))

    def test_a_dry_run_lists_the_files_and_writes_nothing(self):
        before = tree(self.root)
        code, output, error = self.run_scaffold("new", "instrument", "bright-keys", "--dry-run")
        self.assertEqual(code, 0, error)
        self.assertIn("products/bright-keys/patch.yaml", output)
        self.assertIn(scaffold.CATALOG, output)
        self.assertIn("Nothing was written", output)
        self.assertEqual(tree(self.root), before)

    def test_products_that_cannot_be_created_safely_are_refused_by_rule(self):
        cases = [
            (["new", "instrument", "Bright_Keys"], "must be lower-case words joined by hyphens, such as bright-keys"),
            (["new", "instrument", "filter"], "products/filter already exists"),
            (["new", "instrument", "groovebox"], "a demo named groovebox already exists"),
            (["new", "sequencer", "bright-keys"], "kind 'sequencer' must be one of: instrument, effect"),
            (["new", "effect", "bright-keys", "--plugin-code", "Dnpp"], "plugin code Dnpp is already used by another plugin"),
            (["new", "effect", "bright-keys", "--plugin-code", "Dflt"], "plugin code Dflt is already used by another plugin"),
            (["new", "effect", "bright-keys", "--plugin-code", "dbrk"], "must be four letters or digits starting with an upper-case letter"),
            (["new", "effect", "bright-keys", "--title", 'Bright "Keys"'], scaffold.TITLE_MESSAGE),
        ]
        cases.append((["new", "effect", "bright-keys", "--description", 'A "quoted" one'], "description must not contain a double quote"))
        for args, reason in cases:
            with self.subTest(args=args):
                self.assert_refused(args, reason)

    def test_a_shared_file_without_its_place_for_products_is_refused_before_writing(self):
        listing = self.root / scaffold.LISTING
        original = listing.read_text()
        listing.write_text(original.replace(scaffold.LISTING_END, "# end"))
        self.assert_refused(["new", "instrument", "bright-keys"], f"{scaffold.LISTING} has no '{scaffold.LISTING_END}' line")
        listing.write_text(original)
        readme = self.root / scaffold.README
        readme.write_text("\n".join(line for line in readme.read_text().split("\n") if not line.startswith("./demo ")))
        self.assert_refused(["new", "instrument", "bright-keys"], "README.md has no './demo <product>' line to add this one after")

    def test_a_failure_part_of_the_way_through_leaves_the_repository_as_it_was(self):
        before = tree(self.root)
        real, calls = scaffold.write_file, []

        def failing(path, text):
            calls.append(path)
            if len(calls) == 7:
                raise OSError("disk full")
            real(path, text)

        with patch.object(scaffold, "write_file", failing):
            code, _, error = self.run_scaffold("new", "instrument", "bright-keys")
        self.assertEqual(code, 1)
        self.assertIn("disk full", error)
        self.assertEqual(calls[5], self.root / scaffold.LISTING, "a shared file had already been rewritten")
        self.assertEqual(tree(self.root), before)
        self.assertFalse((self.root / "products/bright-keys").exists())

    def test_the_catalog_needs_a_product_entry_to_add_the_new_one_after(self):
        catalog = self.root / scaffold.CATALOG
        catalog.write_text("\n".join(line for line in catalog.read_text().split("\n") if '"source":"products/' not in line))
        self.assert_refused(["new", "instrument", "bright-keys"], "scripts/demos.json has no product entry to add this one after")

    def test_a_product_added_after_the_last_catalog_entry_keeps_the_catalog_valid(self):
        catalog = self.root / scaffold.CATALOG
        demos = json.loads(catalog.read_text())
        products = [demo for demo in demos if demo["source"].startswith("products/")]
        lines = ["  " + json.dumps(demo, ensure_ascii=False, separators=(",", ":"))
                 for demo in [demo for demo in demos if demo not in products] + products]
        catalog.write_text("[\n" + ",\n".join(lines) + "\n]\n")
        self.assertEqual(self.run_scaffold("new", "effect", "warm-tape")[0], 0)
        self.assertEqual(json.loads(catalog.read_text())[-1]["name"], "warm-tape")
        self.assertEqual(self.run_scaffold("check")[0], 0)

    def test_no_free_plugin_code_is_refused_with_the_way_out(self):
        taken = {"Dfil", *(f"Dfi{digit}" for digit in range(2, 10))}
        with self.assertRaisesRegex(scaffold.Refusal, "no free plugin code could be derived from 'fila'; pass --plugin-code"):
            scaffold.derived_code("fila", taken)

    def test_a_derived_plugin_code_avoids_one_in_use(self):
        self.assertEqual(self.run_scaffold("new", "effect", "fila")[0], 0)
        self.assertEqual(self.run_scaffold("new", "effect", "filb")[0], 0)
        first, second = self.declaration("fila")["pluginCode"], self.declaration("filb")["pluginCode"]
        self.assertEqual(first, "Dfil")
        self.assertNotEqual(first, second)
        self.assertRegex(second, r"^[A-Z][A-Za-z0-9]{3}$")

    def test_regenerating_follows_the_declaration_and_leaves_hand_owned_files_alone(self):
        self.run_scaffold("new", "instrument", "bright-keys")
        product = self.root / "products/bright-keys"
        hand_owned = {file: (product / file).read_bytes() for file in ["patch.yaml", "README.md", "tests/HostTest.cpp"]}
        declaration = self.declaration("bright-keys")
        declaration.update(title="Brighter Keys", description="Brighter, real Rust audio")
        (product / "product.json").write_text(json.dumps(declaration, indent=2) + "\n")
        self.assertEqual(self.run_scaffold("check")[0], 1, "the generated files are now out of date")
        code, output, error = self.run_scaffold("regenerate", "bright-keys")
        self.assertEqual(code, 0, error)
        self.assertIn('TITLE "Brighter Keys"', (product / "product.cmake").read_text())
        demos = {demo["name"]: demo for demo in json.loads((self.root / scaffold.CATALOG).read_text())}
        self.assertEqual(demos["bright-keys"]["artifact"], "dandrum-product-bright-keys_artefacts/Standalone/Brighter Keys")
        self.assertEqual(demos["bright-keys"]["description"], "Brighter, real Rust audio")
        self.assertIn("# Brighter, real Rust audio", (self.root / scaffold.README).read_text())
        self.assertNotIn("Dandrum Bright Keys — a new instrument product", (self.root / scaffold.README).read_text())
        for file, content in hand_owned.items():
            self.assertEqual((product / file).read_bytes(), content, f"{file} is hand-owned")
        self.assertEqual(self.run_scaffold("check")[0], 0)
        before = tree(self.root)
        code, output, _ = self.run_scaffold("regenerate", "--all")
        self.assertEqual(code, 0)
        self.assertIn("Nothing to change", output)
        self.assertEqual(tree(self.root), before, "a second run changes no file")

    def test_regenerating_refuses_to_overwrite_a_file_that_is_not_generated(self):
        build = self.root / "products/filter/product.cmake"
        build.write_text("dandrum_add_product(NAME filter KIND effect TITLE \"Mine\" PLUGIN_CODE Dflt PATCH patch.yaml)\n")
        self.assert_refused(["regenerate", "filter"], "products/filter/product.cmake is not marked as generated")
        self.assert_refused(["regenerate", "no-such-product"], "products/no-such-product has no product.json")

    def test_check_names_a_hand_edited_generated_file_and_the_command_that_repairs_it(self):
        build = self.root / "products/filter/product.cmake"
        build.write_text(build.read_text().replace("PLUGIN_CODE Dflt", "PLUGIN_CODE Dxxx"))
        code, _, error = self.run_scaffold("check")
        self.assertEqual(code, 1)
        self.assertIn("products/filter/product.cmake is not what products/filter/product.json generates", error)
        self.assertIn("./scaffold regenerate filter", error)

    def test_check_names_a_stale_registration(self):
        catalog = self.root / scaffold.CATALOG
        catalog.write_text(catalog.read_text().replace("Standalone/Dandrum Filter", "Standalone/Old Filter"))
        code, _, error = self.run_scaffold("check")
        self.assertEqual(code, 1)
        self.assertIn("scripts/demos.json: the entry for filter is not what products/filter/product.json generates", error)

    def test_check_names_a_template_that_drifted_from_its_reference_product(self):
        template = self.root / "scripts/scaffold-templates/instrument/patch.yaml"
        template.write_text(template.read_text() + "# a change made to the template alone\n")
        code, _, error = self.run_scaffold("check")
        self.assertEqual(code, 1)
        self.assertIn("products/starter-instrument/patch.yaml differs from scripts/scaffold-templates/instrument/patch.yaml", error)

    def test_a_product_from_a_newer_scaffold_is_refused(self):
        declaration = self.declaration("filter")
        declaration["scaffoldVersion"] = scaffold.SCAFFOLD_VERSION + 1
        (self.root / "products/filter/product.json").write_text(json.dumps(declaration, indent=2) + "\n")
        self.assert_refused(["regenerate", "filter"],
                            f"products/filter was generated by scaffold version {scaffold.SCAFFOLD_VERSION + 1}; this is version {scaffold.SCAFFOLD_VERSION}")

    def test_check_reports_a_product_it_cannot_read_and_a_missing_reference_product(self):
        declaration = self.declaration("filter")
        declaration["scaffoldVersion"] = scaffold.SCAFFOLD_VERSION + 1
        (self.root / "products/filter/product.json").write_text(json.dumps(declaration, indent=2) + "\n")
        shutil.rmtree(self.root / "products/starter-effect")
        (self.root / "products/starter-instrument" / scaffold.DECLARATION).write_text("{ not json")
        code, _, error = self.run_scaffold("check")
        self.assertEqual(code, 1)
        self.assertEqual(error.count("products/starter-instrument/product.json is not valid JSON"), 1)
        self.assertIn(f"products/filter was generated by scaffold version {scaffold.SCAFFOLD_VERSION + 1}", error)
        self.assertIn("products/starter-effect, the reference effect the templates are tested through, is missing", error)

    def test_a_declaration_that_cannot_be_read_is_named_with_its_fault(self):
        declaration = self.root / "products/filter" / scaffold.DECLARATION
        good = declaration.read_text()
        cases = [
            ("{ not json", "products/filter/product.json is not valid JSON"),
            (json.dumps({key: value for key, value in json.loads(good).items() if key != "kind"}), "products/filter/product.json has no 'kind'"),
            (good.replace('"name": "filter"', '"name": "another"'), "products/filter/product.json names the product 'another'; the name must be its folder's, 'filter'"),
            ("[]", "products/filter/product.json has no 'name'"),
            (good.replace('"scaffoldVersion": 1', '"scaffoldVersion": "1"'), "products/filter/product.json: scaffoldVersion must be a whole number"),
            (good.replace('"scaffoldVersion": 1', '"scaffoldVersion": true'), "products/filter/product.json: scaffoldVersion must be a whole number"),
            (b'{"name": "\xff"}', "products/filter/product.json is not valid JSON"),
            ("[" * 100000, "products/filter/product.json is not valid JSON"),
            (good.replace('"patch": "patch.yaml"', '"patch": "x.yaml) message(FATAL_ERROR"'), "patch 'x.yaml) message(FATAL_ERROR' must be a file name of letters, digits and . _ -"),
            (good.replace('"patch": "patch.yaml"', '"patch": "../../CMakeLists.txt"'), "must be a file name of letters, digits and . _ -"),
        ]
        for text, reason in cases:
            with self.subTest(reason=reason):
                declaration.write_bytes(text) if isinstance(text, bytes) else declaration.write_text(text)
                for args in (["check"], ["regenerate", "filter"], ["regenerate", "--all"], ["new", "effect", "warm-tape"]):
                    before = tree(self.root)
                    code, _, error = self.run_scaffold(*args)
                    self.assertEqual(code, 1, args)
                    self.assertIn(reason, error)
                    self.assertNotIn("Traceback", error)
                    self.assertEqual(tree(self.root), before)

    def test_a_title_that_the_build_or_a_path_would_misread_is_refused(self):
        for title in ["Odd ${CMAKE_SOURCE_DIR}", "Semi;colon", "Back\\slash", "Sla/sh", "Tab\there", " Leading", "Trailing ",
                      "Dot.", "Dash-", "Paren (x)", "It's", "A & B", "   "]:
            with self.subTest(title=title):
                self.assert_refused(["new", "effect", "warm-tape", "--title", title], scaffold.TITLE_MESSAGE)
        self.assertEqual(self.run_scaffold("new", "effect", "warm-tape", "--title", "Warm Tape 2.0 - Mk II")[0], 0)

    def test_a_failed_creation_does_not_claim_to_have_created_files(self):
        with patch.object(scaffold, "write_file", side_effect=OSError("disk full")):
            code, output, error = self.run_scaffold("new", "instrument", "bright-keys")
        self.assertEqual(code, 1)
        self.assertNotIn("Created:", output)
        self.assertIn("Nothing was changed", error)

    def test_the_name_and_plugin_code_rules_are_the_build_functions(self):
        build = (ROOT / "cmake/DandrumProduct.cmake").read_text()
        self.assertIn(f'"^{scaffold.NAME_RULE}$"', build)
        self.assertIn(f'"^{scaffold.CODE_RULE}$"', build)

    def test_regenerate_needs_a_name_or_all_and_not_both(self):
        for args in [("regenerate",), ("regenerate", "filter", "--all")]:
            with self.subTest(args=args):
                code, _, error = self.run_scaffold(*args)
                self.assertEqual(code, 2)
                self.assertIn("regenerate takes a product name or --all", error)

    def test_usage_is_printed_for_no_or_unknown_commands(self):
        for args in [(), ("--help",), ("rename", "a", "b")]:
            with self.subTest(args=args):
                code, output, error = self.run_scaffold(*args)
                self.assertIn("./scaffold new <instrument|effect> <name>", output + error)
        self.assertEqual(self.run_scaffold()[0], 0)
        self.assertEqual(self.run_scaffold("rename", "a", "b")[0], 2)

    def test_the_repository_is_current(self):
        stderr = io.StringIO()
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(stderr):
            code = scaffold.main(["check"], ROOT)
        self.assertEqual(code, 0, stderr.getvalue())


if __name__ == "__main__":
    unittest.main()
