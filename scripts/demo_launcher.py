"""Repository-owned command-line entrypoint for Dandrum developer demos."""
import json
import os
import re
import shlex
import subprocess
import sys
from pathlib import Path


def checkouts(root):
    try:
        result = subprocess.run(["git", "-C", str(root), "worktree", "list", "--porcelain"],
                                check=True, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        paths = {Path(field[9:]) for field in result.stdout.splitlines()
                 if field.startswith("worktree ")}
        return [root] + sorted(path for path in paths if path != root
                               and (path / "src/rust-engine/Cargo.toml").is_file())
    except (OSError, subprocess.CalledProcessError):
        return [root]


BUILT = "--built"
PRODUCT_TARGET_PREFIX = "dandrum-product-"
PRODUCT_COMMAND = "dandrum_add_product"
PRODUCT_APP_KIND = "app"  # a product that is a program of its own, not a plugin
PRODUCT_LISTING_BEGIN = "# products:begin"
PRODUCT_LISTING_END = "# products:end"


def product_declaration(text):
    """The arguments of a product.cmake's dandrum_add_product call by keyword, or None when it has no such call.

    Arguments come in any order, a value may be quoted, and a quoted value may hold a bracket.
    """
    call = re.search(r"(?m)^[ \t]*" + PRODUCT_COMMAND + r"\(((?:[^()\"]|\"[^\"]*\")*)\)", text)
    if call is None:
        return None
    words = [quoted if quoted else bare for quoted, bare in re.findall(r'"([^"]*)"|([^\s"]+)', call.group(1))]
    return dict(zip(words[::2], words[1::2]))


def native_target(demo):
    return demo["target"].removesuffix("_Standalone")


def source_for(demo, roots):
    for root in roots:
        if not (root / demo["source"]).is_file():
            continue
        if demo["kind"] == "native":
            # A target is declared in the root's file or in the demo's own, which that includes.
            files = [root / "CMakeLists.txt", root / demo["source"]]
            text = "\n".join(file.read_text() for file in files if file.is_file() and file.suffix in {".txt", ".cmake"})
            target = native_target(demo)
            declared = re.search(r"(?m)^[ \t]*(?:juce_add_(?:plugin|console_app|gui_app)|add_executable)\(\s*" + re.escape(target) + r"(?:\s|\))", text)
            # A product is declared in its own folder: its source is that declaration.
            product = target.removeprefix(PRODUCT_TARGET_PREFIX)
            if not declared and target != product:
                declared = (product_declaration((root / demo["source"]).read_text()) or {}).get("NAME") == product
            if not declared:
                continue
        return root
    return None


def run(command, cwd, env=None):
    print("+ " + shlex.join(map(str, command)), flush=True)
    subprocess.run(list(map(str, command)), cwd=cwd, env=env, check=True)


def prepare_package(package):
    installed = package / "node_modules/.package-lock.json"
    if not installed.is_file() or (package / "package-lock.json").stat().st_mtime > installed.stat().st_mtime:
        run(["npm", "ci"], package)


def build_configuration(build):
    cache = build / "CMakeCache.txt"
    if not cache.is_file():
        return ""
    values = dict(re.findall(r"^(CMAKE_BUILD_TYPE|CMAKE_CONFIGURATION_TYPES):[^=]*=(.*)$", cache.read_text(), re.M))
    configurations = [value for value in values.get("CMAKE_CONFIGURATION_TYPES", "").split(";") if value]
    if configurations:
        return "Release" if "Release" in configurations else configurations[0]
    return values.get("CMAKE_BUILD_TYPE", "")


def built_program(demo, build):
    """The demo's program in a build folder, or None when it is not built."""
    parts = Path(demo["artifact"]).parts
    artifact = build / parts[0] / build_configuration(build) / Path(*parts[1:])
    candidates = [artifact, artifact.with_name(f"{artifact.name}.exe"),
                  artifact.parent / f"{artifact.name}.app/Contents/MacOS/{artifact.name}"]
    return next((path for path in candidates if path.is_file()), None)


def build_folder(demo, root):
    return root / demo.get("buildDirectory", "build/demo-webview" if demo.get("react") else "build")


class ProgramEnded(subprocess.CalledProcessError):
    """The demo itself ended with an error, after it said what it had to say."""

    def __str__(self):
        return f"{Path(self.cmd[0]).name} ended with exit code {self.returncode}."


def folder_of_run(demo, root):
    """Where a demo runs: one that is given paths takes them from where the person is, and others find their files in root."""
    return Path.cwd() if demo.get("runsInCallersFolder") else root


def run_program(command, folder):
    try:
        run(command, folder)
    except subprocess.CalledProcessError as error:
        raise ProgramEnded(error.returncode, command) from error


def launch_built(demo, root, args):
    """Runs what an earlier `./demo <name>` built. Nothing is compiled or installed."""
    program = built_program(demo, build_folder(demo, root)) if demo["kind"] == "native" else None
    if program is None:
        raise RuntimeError(f"{demo['name']} is not built. Run ./demo {demo['name']} in {root} once.")
    run_program([program, *args], folder_of_run(demo, root))


def launch(demo, root, args):
    print(f"Launching {demo['name']} from {root}", flush=True)
    if demo["kind"] == "web":
        package = (root / demo["source"]).parent
        prepare_package(package)
        run(["npm", "run", "dev", "--", *args], package)
        return
    sampler = root / "web/sampler/package.json"
    if demo.get("reactPackage"):
        package = root / demo["reactPackage"]
        prepare_package(package)
        run(["npm", "run", demo.get("reactBuildScript", "build")], package)
    if demo.get("servedFrom"):
        prepare_package(root / demo["servedFrom"])
    if sampler.is_file() and not demo.get("nativeOnly"):
        prepare_package(sampler.parent)
    build = build_folder(demo, root)
    local_cmake = Path.home() / ".local/bin/cmake"
    cmake = str(local_cmake) if local_cmake.is_file() else "cmake"
    env = dict(os.environ)
    if sys.platform.startswith("linux"):
        env["PATH"] = "/usr/bin:/bin:" + env.get("PATH", "")
    configure = [cmake, "-S", root, "-B", build]
    if demo.get("nativeOnly"):
        configure.append("-DDANDRUM_NATIVE_ONLY=ON")
    elif demo.get("react"):
        configure.append("-DDANDRUM_NATIVE_ONLY=OFF")
    configure.extend(f"-D{option}" for option in demo.get("cmakeOptions", []))
    run(configure, root, env)
    configuration = build_configuration(build)
    run([cmake, "--build", build, "--target", demo["target"], "--config", configuration or "Release"], root, env)
    executable = built_program(demo, build)
    if executable is None:
        raise RuntimeError(f"Built {demo['target']} but missing artifact: {build / demo['artifact']}")
    run_program([executable, *args], folder_of_run(demo, root))


def invoke(args, root):
    demos = json.loads((root / "scripts/demos.json").read_text())
    is_built = args[:1] == [BUILT]
    args = args[1:] if is_built else args
    demo = next((demo for demo in demos if args and demo["name"] == args[0]), None)
    unknown = args and args[0] not in {"--list", "--help", "-h"} and demo is None
    if unknown:
        print(f"Unknown demo: {args[0]}", file=sys.stderr)
    roots = [root] if unknown else checkouts(root)
    if demo:
        source = source_for(demo, roots)
        if source is None:
            need = f"{demo['source']} and the CMake target {native_target(demo)}" if demo["kind"] == "native" else demo["source"]
            print(f"Demo {demo['name']} unavailable: need {need} in this checkout or a registered Dandrum worktree.", file=sys.stderr)
            return 1
        forwarded = args[1:]
        if forwarded[:1] == ["--"]:
            forwarded = forwarded[1:]
        (launch_built if is_built else launch)(demo, source, forwarded)
        return 0
    print("Usage: ./demo <name> [-- demo arguments]")
    print(f"       ./demo {BUILT} <name> [-- demo arguments]    runs it as it was last built\n")
    for demo in demos:
        source = source_for(demo, roots)
        print(f"  {demo['name']:16} {demo['description']}\n{'':19} {source or 'unavailable'}")
    return 2 if unknown else 0


def main(args, root=Path(__file__).resolve().parents[1]):
    try:
        return invoke(args, root)
    except subprocess.CalledProcessError as error:
        print(error if isinstance(error, ProgramEnded) else f"Demo command failed: {error}", file=sys.stderr)
        return error.returncode if error.returncode > 0 else 128 - error.returncode
    except OSError as error:
        print(f"Cannot launch demo: {error}. See README.md for prerequisites.", file=sys.stderr)
        return 127
    except (ValueError, RuntimeError) as error:
        print(f"Cannot launch demo: {error}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print("Demo interrupted.", file=sys.stderr)
        return 130


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
