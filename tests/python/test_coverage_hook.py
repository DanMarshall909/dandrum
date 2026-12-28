"""Prove which commits the pre-commit hook sends through the Rust coverage gate."""
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HOOK = ROOT / ".githooks/pre-commit"
GATE_EXIT = 23


class CoverageHookTest(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="dandrum hook ")
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name) / "checkout with spaces"
        self.root.mkdir()
        self.git("init", "-q")
        self.git("config", "user.name", "Hook test")
        self.git("config", "user.email", "hook-test@example.invalid")
        self.git("config", "core.hooksPath", str(self.root / "no-hooks"))
        self.write("scripts/check-rust-coverage", f"#!/usr/bin/env bash\necho gate-ran\nexit {GATE_EXIT}\n")
        (self.root / "scripts/check-rust-coverage").chmod(0o755)
        self.write("src/rust-engine/src/old.rs", "pub fn old() {}\n" * 20)
        self.git("add", "--all")
        self.git("commit", "-qm", "Baseline")

    def git(self, *args):
        subprocess.run(["git", *args], cwd=self.root, check=True, capture_output=True, text=True)

    def write(self, relative, content):
        path = self.root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content)

    def invoke(self):
        return subprocess.run(["bash", str(HOOK)], cwd=self.root, capture_output=True, text=True)

    def assert_gate_ran(self, reason):
        result = self.invoke()
        self.assertEqual(result.returncode, GATE_EXIT, f"because {reason}: {result.stderr}")
        self.assertIn("gate-ran", result.stdout)

    def test_a_documentation_only_commit_skips_the_gate_and_says_so(self):
        for path in ("README.md", "docs/a note.md", "openspec/changes/x/.openspec.yaml", "spec-tests.map"):
            self.write(path, "text\n")
        self.git("add", "--all")
        result = self.invoke()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertNotIn("gate-ran", result.stdout)
        self.assertIn("coverage gate: skipped", result.stdout)

    def test_any_other_path_runs_the_gate(self):
        for path in ("src/rust-engine/src/new name.rs", "coverage-allowlist.txt", "docs/example.yaml",
                     "examples/patches/a.yaml", "scripts/tool.py", "docs/openspec/x.rs"):
            with self.subTest(path=path):
                self.write(path, "text\n")
                self.write("README.md", f"beside {path}\n")
                self.git("add", "--all")
                self.assert_gate_ran(f"{path} may affect the engine")
                self.git("reset", "-q", "--hard")

    def test_deleting_or_renaming_engine_source_runs_the_gate(self):
        self.git("mv", "src/rust-engine/src/old.rs", "old.md")
        self.assert_gate_ran("the engine lost a source file")

    def test_nothing_staged_runs_the_gate(self):
        self.assert_gate_ran("an amend or empty commit does not show what changed")

    def test_engine_sources_never_read_the_files_the_hook_skips(self):
        skipped = re.compile(r'"[^"\n]*(?:\.md|openspec/|spec-tests\.map)[^"\n]*"')
        readers = [
            f"{path.relative_to(ROOT)}: {match.group(0)}"
            for folder in ("src", "tests")
            for path in (ROOT / "src/rust-engine" / folder).rglob("*.rs")
            for match in skipped.finditer(path.read_text())
        ]
        self.assertEqual(readers, [], "because the coverage hook skips commits that touch only these files")


if __name__ == "__main__":
    unittest.main()
