#!/usr/bin/env python3
"""Product-scoped build/test/package and release-version routing for JoyOffice."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]
PRODUCTS = {"joyword": ("joyword", "joyword-cli"), "joydeck": ("joydeck", "joydeck-cli"),
            "joysheet": ("joysheet", "joysheet-cli")}
GUI_PACKAGES = {"joyword": {"joyword", "joyword-ui-gpui"}, "joydeck": {"joydeck", "joydeck-ui-gpui"},
                "joysheet": {"joysheet", "joysheet-ui-gpui", "joysheet-platform"}}
VALIDATION_FEATURES = {"joydeck": "joydeck/validation", "joysheet": "joysheet/automation"}

def manifest_version(product, root=ROOT):
    if product not in {name for pair in PRODUCTS.values() for name in pair}:
        raise ValueError("unknown application: " + product)
    root = Path(root)
    with (root / "apps" / product / "Cargo.toml").open("rb") as manifest:
        version = tomllib.load(manifest).get("package", {}).get("version")
    if version == {"workspace": True}:
        with (root / "Cargo.toml").open("rb") as manifest:
            version = tomllib.load(manifest).get("workspace", {}).get("package", {}).get("version")
    if isinstance(version, str) and version:
        return version
    raise ValueError("missing product version: " + product)

def release_target(tag=None, product=None, version=None, root=ROOT):
    if tag:
        match = re.fullmatch(r"(?:(joyword|joydeck|joysheet)-)?v(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?)", tag)
        if not match:
            raise ValueError("unsupported product release tag: " + tag)
        routed, requested = match[1] or "joyword", match[2]
        if product and product != routed:
            raise ValueError("tag does not belong to requested product")
    else:
        if product not in PRODUCTS or not version:
            raise ValueError("manual release requires product and version")
        routed, requested = product, version
    if not re.fullmatch(r"(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)", requested):
        raise ValueError("normal releases require a major.minor.patch version without suffixes")
    if requested != manifest_version(routed, root):
        raise ValueError("release version does not match apps/" + routed + "/Cargo.toml")
    if manifest_version(PRODUCTS[routed][1], root) != requested:
        raise ValueError("CLI version does not match its product application")
    return {"product": routed, "version": requested,
            "tag": tag or routed + "-v" + requested}

def metadata():
    return json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--format-version", "1"], cwd=ROOT, text=True, encoding='utf-8'))

def product_packages(data, product, headless=False):
    if product not in PRODUCTS:
        raise ValueError("unknown product: " + product)
    members = set(data["workspace_members"])
    packages = {p["id"]: p for p in data["packages"]}
    chosen = {i for i in members if packages[i]["name"] == product or
              packages[i]["name"].startswith(product + "-")}
    if headless:
        chosen = {i for i in chosen if packages[i]["name"] not in GUI_PACKAGES[product]}
    # Include the shared libraries actually consumed by this product, not all
    # joyoffice-* packages and never another product's private crates.
    nodes = {p["id"]: p for p in data["resolve"]["nodes"]}
    queue = list(chosen)
    visited = set()
    while queue:
        key = queue.pop()
        if key in visited:
            continue
        visited.add(key)
        node = nodes.get(key, {})
        for dependency in node.get("deps", []):
            dep = dependency["pkg"]
            if dep not in members:
                continue
            name = packages[dep]["name"]
            if name.startswith("joyoffice-") and name != "joyoffice-xtask":
                chosen.add(dep)
                queue.append(dep)
            elif name == product or name.startswith(product + "-"):
                if headless and name in GUI_PACKAGES[product]:
                    raise ValueError("headless product depends on GUI package: " + name)
                chosen.add(dep)
                queue.append(dep)
            else:
                raise ValueError(product + " depends on another product: " + name)
    # Inspect the selected normal/build closure, including registry dependencies.
    # Removing a UI package from the test list must not conceal a transitive GUI edge.
    if headless:
        queue, seen = list(chosen), set()
        while queue:
            key = queue.pop()
            if key in seen:
                continue
            seen.add(key)
            name = packages[key]["name"]
            if name == "gpui" or name.startswith(("gpui-", "gpui_")):
                raise ValueError("headless product depends on GPUI: " + name)
            for dep in nodes.get(key, {}).get("deps", []):
                kinds = dep.get("dep_kinds", [{"kind": None}])
                if any(k.get("kind") != "dev" for k in kinds):
                    queue.append(dep["pkg"])
    if not chosen:
        raise ValueError("no workspace packages for " + product)
    return sorted(packages[i]["name"] for i in chosen)

def native_environment():
    env = os.environ.copy()
    env['PYTHONUTF8'] = '1'
    if sys.platform == 'win32' and not any((Path(p) / 'cmake.exe').is_file() for p in env.get('PATH', '').split(os.pathsep)):
        vswhere = Path(env.get('ProgramFiles(x86)', 'C:/Program Files (x86)')) / 'Microsoft Visual Studio/Installer/vswhere.exe'
        if vswhere.is_file():
            install = subprocess.check_output([str(vswhere), '-latest', '-products', '*', '-property', 'installationPath'], text=True, encoding='utf-8').strip()
            cmake = Path(install) / 'Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin'
            if (cmake / 'cmake.exe').is_file():
                env['PATH'] = str(cmake) + os.pathsep + env.get('PATH', '')
    return env



def run(command):
    print("+ " + " ".join(str(v) for v in command), flush=True)
    subprocess.run(command, cwd=ROOT, env=native_environment(), check=True)

def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    version = sub.add_parser("release-version")
    version.add_argument("--tag")
    version.add_argument("--product", choices=PRODUCTS)
    version.add_argument("--version")
    version.add_argument("--github-output", type=Path)
    for name in ("ci", "smoke", "inventory", "bench", "wasm"):
        command = sub.add_parser(name)
        command.add_argument("product", choices=["joysheet"])
        command.add_argument("--stage", choices=["M" + str(n) for n in range(9)], default="M8")
        command.add_argument("--engine-only", action="store_true")
        command.add_argument("--headless", action="store_true")
    for name in ("check", "test", "build", "package", "packages", "stage", "run"):
        command = sub.add_parser(name)
        command.add_argument("product", choices=PRODUCTS)
        command.add_argument("--headless", action="store_true")
        command.add_argument("--validation", action="store_true", help="Enable product native acceptance commands")
        command.add_argument("--release", action="store_true")
        command.add_argument("--target")
        if name == "stage":
            command.add_argument("stage", choices=["M" + str(n) for n in range(15)])
    args, extra = parser.parse_known_args(argv)
    if args.command in {"ci", "smoke", "inventory", "bench", "wasm"}:
        if extra:
            parser.error("unrecognized arguments: " + " ".join(extra))
        run([sys.executable, "scripts/joysheet/project.py", args.command,
             "--stage", args.stage, *(["--engine-only"] if args.engine_only or args.headless else [])])
        return
    if args.command == "release-version":
        if extra:
            parser.error("unrecognized arguments: " + " ".join(extra))
        result = release_target(args.tag, args.product, args.version)
        if args.github_output:
            with args.github_output.open("a", encoding="utf-8") as stream:
                for key, value in result.items():
                    stream.write(key + "=" + value + "\n")
        print(json.dumps(result))
        return
    if args.command == "package" and args.headless:
        parser.error("headless-only package output is not implemented; build --headless is available")
    if args.validation and (args.product not in VALIDATION_FEATURES or args.headless):
        parser.error("--validation requires a supported desktop product")
    data = metadata()
    packages = product_packages(data, args.product, args.headless)
    if args.command == "packages":
        print(json.dumps(packages))
        return
    selected = [item for name in packages for item in ("-p", name)]
    options = (["--release"] if args.release else []) + (["--target", args.target] if args.target else [])
    if args.validation:
        options += ["--features", VALIDATION_FEATURES[args.product]]
    if (
        args.product == "joydeck"
        and sys.platform == "darwin"
        and "target_directory" in data
        and args.command in {"build", "run", "check", "test"}
    ):
        target = args.target or os.environ.get("CARGO_BUILD_TARGET")
        if target is None or target in {"aarch64-apple-darwin", "x86_64-apple-darwin"}:
            output = Path(data["target_directory"])
            if target:
                output /= target
            output /= "release" if args.release else "debug"
            run([sys.executable, "scripts/joydeck/build-macos-helpers.py", "--output", output,
                 *(["--target", target] if target else [])])
    if args.command in ("check", "test"):
        if extra:
            parser.error("unrecognized arguments: " + " ".join(extra))
        if args.command == "check":
            if args.product == "joydeck":
                for gate in ("check_sources.py", "check_dependencies.py", "check_refactor_docs.py"):
                    run([sys.executable, "scripts/joydeck/" + gate])
            run(["cargo", "fmt", *selected, "--", "--check"])
            # Word's imported test fixtures use assertions and panic for setup
            # failures. The production lint policy still applies to every library and binary.
            lint_targets = ["--lib", "--bins"] if args.product == "joyword" else ["--all-targets"]
            run(["cargo", "clippy", *selected, *lint_targets, "--locked", *options, "--", "-D", "warnings"])
        run(["cargo", "test", *selected, "--locked", *options])
    elif args.command == "run":
        if args.product == "joydeck" and sys.platform == "win32" and not args.headless:
            run([sys.executable, "scripts/joydeck/build-windows-helpers.py", "--output", Path(data["target_directory"]) / ("release" if args.release else "debug")])
        if extra[:1] == ["--"]:
            extra = extra[1:]
        if sys.platform == "darwin" and not args.headless:
            output = subprocess.check_output(
                ["cargo", "build", "--locked", "-p", args.product, *options,
                 "--message-format=json-render-diagnostics"], cwd=ROOT, text=True, encoding='utf-8')
            artifacts = [json.loads(line) for line in output.splitlines() if line.strip()]
            binaries = [Path(item['executable']) for item in artifacts
                        if item.get('reason') == 'compiler-artifact' and item.get('executable')
                        and item.get('target', {}).get('name') == args.product]
            if len(binaries) != 1:
                raise ValueError("Cargo did not report one desktop executable for " + args.product)
            sys.path.insert(0, str(ROOT / "scripts"))
            from product_icons import development_bundle
            executable = development_bundle(binaries[0], args.product, manifest_version(args.product),
                                             Path(data["target_directory"]) / "dev" / args.product)
            run([str(executable), *extra])
        else:
            run(["cargo", "run", "--locked", "-p", PRODUCTS[args.product][1] if args.headless else PRODUCTS[args.product][0], *options, "--", *extra])
    elif args.command in ("build", "stage"):
        applications = [PRODUCTS[args.product][1]] if args.headless else list(PRODUCTS[args.product])
        run(["cargo", "build", *[v for name in applications for v in ("-p", name)], "--locked", *options, *extra])
        if args.command == "stage":
            run(["cargo", "test", *selected, "--locked", *options])
            if args.product == "joysheet":
                run([sys.executable, "scripts/joysheet/project.py", "smoke", "--stage", args.stage,
                     *(["--engine-only"] if args.headless else [])])
    elif args.command == "package":
        if manifest_version(PRODUCTS[args.product][1]) != manifest_version(args.product):
            raise ValueError("CLI version does not match its product application")
        if args.target:
            parser.error("package currently runs natively; build --target is available separately")
        if args.product == "joydeck":
            run([sys.executable, "scripts/joydeck/package-native.py", "--profile", "release" if args.release else "debug", *(["--validation"] if args.validation else []), *extra])
        elif args.product == "joysheet":
            run([sys.executable, "scripts/joysheet/package.py", "--profile", "release" if args.release else "debug", *(["--validation"] if args.validation else []), *extra])
        else:
            rustc = subprocess.check_output(["rustc", "-vV"], cwd=ROOT, text=True, encoding='utf-8')
            host = next(line.split(": ", 1)[1] for line in rustc.splitlines() if line.startswith("host:"))
            sys.path.insert(0, str(ROOT / "scripts/joydeck"))
            try:
                import sbom
            finally:
                sys.path.pop(0)
            baseline = sbom.snapshot(host, roots=PRODUCTS[args.product])
            # Explicit host target prevents CARGO_BUILD_TARGET or a Cargo config
            # from producing a cross binary labeled as a native package.
            output = subprocess.check_output(["cargo", "build", "-p", "joyword", "-p", "joyword-cli", "--locked",
                                              "--target", host, "--message-format=json-render-diagnostics", *options],
                                             cwd=ROOT, env=native_environment(), text=True, encoding='utf-8')
            artifacts = {}
            for line in output.splitlines():
                try:
                    value = json.loads(line)
                except ValueError:
                    print(line)
                    continue
                if value.get("reason") == "compiler-artifact" and value.get("executable"):
                    artifacts[value["target"]["name"]] = value["executable"]
            if not all(name in artifacts for name in PRODUCTS[args.product]):
                raise ValueError("Cargo did not report both product executable artifacts")
            system = {"Darwin": "macos", "Windows": "windows", "Linux": "linux"}[platform.system()]
            architecture = host.split("-", 1)[0]
            binary = Path(artifacts["joyword"])
            sbom.require_unchanged_sources(baseline, sbom.snapshot(host, roots=PRODUCTS[args.product]))
            with tempfile.TemporaryDirectory(prefix="word-source-snapshot-", dir=data["target_directory"]) as temporary:
                snapshot_file = Path(temporary) / "sources.json"
                snapshot_file.write_text(json.dumps(baseline), encoding='utf-8')
                run([sys.executable, "scripts/package_release.py", "--binary", str(binary), "--cli", artifacts["joyword-cli"], "--version", manifest_version("joyword"), "--profile", "release" if args.release else "debug", "--source-snapshot", str(snapshot_file), "--platform", system, "--arch", architecture, "--out", "dist/joyword", *extra])

if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        print("error: " + str(error), file=sys.stderr)
        sys.exit(1)
