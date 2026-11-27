"""Verify R01–R03 with new receipts while preserving historical migration evidence."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import importlib
import importlib.machinery
import importlib.util
from itertools import combinations
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tomllib


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OLD_PYTHON = ROOT / "rust/context-lea-planning/native-build/venv/Scripts/python.exe"
SMT_PYTHON = ROOT / "target/solver-native/venv/Scripts/python.exe"
CURRENT_PYTHON = ROOT.parent / "Triton/.venv/Scripts/python.exe"
TOOL = ROOT / "target/solver-tool/debug/rust-anything.exe"
RETAINED_TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"
NEW_UNITS = {"aarch64-mov-lanes-unit", "dot-unit", "smt-converter-unit"}
BASELINE = HERE / "baseline.json"
AUDIT = HERE
APPROVED_EVIDENCE_SOURCE = {"rust/symbolic-export-unit/src/port.rs"}


def read(path):
    """Read JSON receipts in their actual UTF-8 or PowerShell UTF-16 encoding."""
    raw = Path(path).read_bytes()
    return json.loads(raw.decode("utf-16" if raw.startswith(b"\xff\xfe") else "utf-8-sig"))


def write(path, value):
    """Write evidence under this milestone, preserving replaced attempts by content hash."""
    path.parent.mkdir(parents=True, exist_ok=True)
    output = (json.dumps(value, indent=2, ensure_ascii=False) + "\n").encode("utf-8")
    if path.exists() and path.read_bytes() != output:
        history = path.parent / "history" / (path.stem + "-" + digest(path) + path.suffix)
        history.parent.mkdir(exist_ok=True)
        if not history.exists():
            shutil.copyfile(path, history)
    path.write_bytes(output)


def digest(path):
    """Return the SHA256 fingerprint of exact file bytes."""
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def rows(path):
    """Parse LF-delimited records without splitting embedded Unicode separators."""
    return [json.loads(line) for line in Path(path).read_text(encoding="utf-8-sig").split("\n") if line]


def module(name, path):
    """Load historical mechanics without invoking a historical milestone main."""
    spec = importlib.util.spec_from_file_location(name, path)
    result = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(result)
    return result


def units(retained=False):
    """Return live verification adapters, optionally restricted to the pre-task inventory."""
    live = sorted(path.parent for path in (ROOT / "rust").glob("*-unit/rust-anything.json"))
    return [path for path in live if path.name not in NEW_UNITS] if retained else live


def runtime(unit):
    """Select each adapter's matching native interpreter instead of rebinding its oracle."""
    name = Path(unit).name
    if name == "aarch64-mov-lanes-unit":
        return CURRENT_PYTHON
    return SMT_PYTHON if name in {"solver-unit", "synthesis-unit", "llvm-unit", "smt-converter-unit"} else OLD_PYTHON


def run(*args, log=None, env=None):
    """Execute a checked command and retain its complete output in this run only."""
    if str(args[0]) == "rust-anything":
        args = (TOOL, *args[1:])
    process_env = dict(os.environ)
    process_env.update(PYTHONIOENCODING="utf-8", CARGO_INCREMENTAL="0")
    if env:
        process_env.update({key: str(value) for key, value in env.items()})
    result = subprocess.run(list(map(str, args)), cwd=ROOT, env=process_env,
                            capture_output=True, encoding="utf-8", errors="replace")
    if log:
        folder = AUDIT / "logs"
        folder.mkdir(parents=True, exist_ok=True)
        path = folder / (log + ".log")
        if path.exists():
            previous = folder / "history" / (log + "-" + digest(path) + ".log")
            previous.parent.mkdir(exist_ok=True)
            if not previous.exists():
                shutil.copyfile(path, previous)
        path.write_text(result.stdout + result.stderr, encoding="utf-8")
    if result.returncode:
        raise RuntimeError(f"{log}: exit {result.returncode}\n{(result.stdout + result.stderr)[-7000:]}")
    return result.stdout


def initialize():
    """Snapshot unchanged tracked evidence and the original lockfile before integration runs."""
    if BASELINE.exists():
        return
    names = run("git", "ls-files", "-z").split("\0")
    protected = []
    for name in names:
        if not name:
            continue
        path = Path(name)
        # Production and its documentation are the authorized work. Original
        # recordings, generated transports, fixtures and receipts remain evidence.
        if name in {"Cargo.toml", "Cargo.lock"} or path.suffix == ".md":
            continue
        if re.match(r"rust/[^/]+-core/(?:src|tests|examples)/", name):
            continue
        if name == "rust/ast-foundation-unit/src/port.rs":
            continue
        if path.suffix == ".toml" and "-core/" in name:
            continue
        protected.append(name)
    modified = set(run("git", "diff", "HEAD", "--name-only").splitlines())
    if modified.intersection(protected):
        raise RuntimeError(f"Historical evidence already changed: {sorted(modified.intersection(protected))}")
    lock = run("git", "show", "HEAD:Cargo.lock")
    lock_path = HERE / "before-Cargo.lock"
    lock_path.write_text(lock, encoding="utf-8")
    write(BASELINE, {"head": run("git", "rev-parse", "HEAD").strip(),
                     "retained_adapters": [path.name for path in units(retained=True)],
                     "files": {name: digest(ROOT / name) for name in protected},
                     "lock_sha256": digest(lock_path)})


def preserve():
    """Check immutable prior evidence and every old dependency version/source/checksum."""
    baseline = read(BASELINE)
    for name, wanted in baseline["files"].items():
        path = HERE / "before" / name if name in APPROVED_EVIDENCE_SOURCE else ROOT / name
        if digest(path) != wanted:
            raise RuntimeError(f"Historical evidence changed: {name}")
    if digest(HERE / "before-Cargo.lock") != baseline["lock_sha256"]:
        raise RuntimeError("The original lockfile snapshot changed.")
    old = tomllib.loads((HERE / "before-Cargo.lock").read_text(encoding="utf-8-sig"))["package"]
    current = {(item["name"], item["version"]): item for item in tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))["package"]}
    for package in old:
        value = current[(package["name"], package["version"])]
        for field in ("source", "checksum"):
            if package.get(field) != value.get(field):
                raise RuntimeError(f"Dependency pin changed: {package['name']} {package['version']}")
    if [path.name for path in units(retained=True)] != baseline["retained_adapters"]:
        raise RuntimeError("The retained adapter inventory changed.")
    return {"passed": True, "historical_files": len(baseline["files"]),
            "retained_adapters": len(baseline["retained_adapters"]), "dependency_versions_preserved": True}


def source_pin():
    """Hash live production, adapters, references and newly sealed native fixtures."""
    paths = {ROOT / "Cargo.toml", ROOT / "Cargo.lock", Path(__file__)}
    for folder in [*units(), *(ROOT / "rust").glob("*-core")]:
        paths.update(path for path in folder.rglob("*.rs") if "shadow" not in path.parts)
        paths.add(folder / "Cargo.toml")
    for unit in units():
        paths.update(unit / name for name in ("cases.jsonl", "recorded-from.json", "rust-anything.json"))
    paths.update((ROOT / "rust/reference").glob("*.py"))
    for name in ("aarch64-mov-lanes-fixtures", "dot-fixtures", "smt-converter-fixtures"):
        folder = ROOT / "rust" / name
        # Receipts and archival supplements are outputs. Pin the actual transport
        # inputs separately so writing verification evidence cannot stale a phase.
        paths.update(path for path in (folder / "native/observe.cpp", folder / "native/probe.cpp",
                                        folder / "native/CMakeLists.txt") if path.exists())
        paths.update(path for path in (folder / "inputs.jsonl", folder / "programs.json") if path.exists())
    paths.update(path for path in (
        ROOT / "rust/dot-fixtures/native-build/Release/_dot_oracle.pyd",
        ROOT / "target/smt-converter-native/Release/smt_converter_probe.dll",
        ROOT / "rust/oracle-native/triton.pyd",
        ROOT / "rust/dot-fixtures/native-build/Release/triton.dll",
        ROOT / "target/solver-native/triton-z3/src/libtriton/Release/triton.dll",
        ROOT.parent / "Triton/.venv/Lib/site-packages/triton.cp312-win_amd64.pyd",
    ) if path.exists())
    return {os.path.relpath(path, ROOT).replace("\\", "/"): digest(path) for path in sorted(paths) if path.exists()}


def replay_pin():
    """Bind all independent replays to the final sources and rebuilt Rust artifacts."""
    artifacts = {}
    for unit in units():
        package = tomllib.loads((unit / "Cargo.toml").read_text(encoding="utf-8-sig"))["package"]["name"]
        path = ROOT / "target/debug" / (package.replace("-", "_") + ".dll")
        artifacts[path.relative_to(ROOT).as_posix()] = digest(path)
    value = {"source_sha256": source_pin(), "artifact_sha256": artifacts}
    value["run_id"] = hashlib.sha256(json.dumps(value, sort_keys=True).encode()).hexdigest()
    return value


def legacy():
    """Reuse the retained native dispatch chain under this milestone's preservation boundary."""
    previous = module("audit_forms_previous", ROOT / "rust/arm-instruction-forms-unit/verify.py")
    previous.preserve = preserve
    helper = previous.helpers()[0]
    helper.preserve = preserve
    return helper.legacy()


def rust_replay(unit):
    """Compare every historical expectation and retain complete conflicts without waivers."""
    package = tomllib.loads((unit / "Cargo.toml").read_text(encoding="utf-8-sig"))["package"]["name"]
    library = package.replace("-", "_")
    path = ROOT / "target/debug" / (library + ".dll")
    name = library + "._native"
    loader = importlib.machinery.ExtensionFileLoader(name, str(path))
    spec = importlib.util.spec_from_file_location(name, path, loader=loader)
    extension = importlib.util.module_from_spec(spec)
    loader.exec_module(extension)
    mismatches = []
    corpus = rows(unit / "cases.jsonl")
    for index, case in enumerate(corpus, 1):
        try:
            actual = {"ok": getattr(extension, case["fn"])(*case["args"])}
        except Exception as error:
            actual = {"error": type(error).__name__ + ": " + str(error)}
        wanted = {key: case[key] for key in ("ok", "error") if key in case}
        if actual != wanted:
            mismatches.append({"index": index, "fn": case["fn"], "args": case["args"],
                               "expected": wanted, "actual": actual})
    if mismatches:
        write(AUDIT / "conflicts" / (unit.name + ".json"),
              {"total": len(corpus), "matched": len(corpus) - len(mismatches),
               "failed": len(mismatches), "mismatches": mismatches})
    return {"rust": len(corpus) - len(mismatches), "rust_failed": len(mismatches), "total": len(corpus)}


def replay_unit(name):
    """Independently replay unchanged native and rebuilt Rust results for one adapter."""
    unit = ROOT / "rust" / name
    if unit not in units():
        raise RuntimeError(f"Unknown adapter: {name}")
    helper = legacy()
    if name in {"solver-unit", "synthesis-unit", "llvm-unit", "arm-instruction-forms-unit"} | NEW_UNITS:
        sys.path.insert(0, str(ROOT / "rust/reference"))
        manifest = read(unit / "rust-anything.json")
        functions = {export["name"]: getattr(importlib.import_module(Path(export["file"]).stem), export["name"])
                     for export in manifest["exports"]}
        corpus = rows(unit / "cases.jsonl")
        for index, case in enumerate(corpus, 1):
            actual = functions[case["fn"]](*case["args"])
            if actual != case["ok"]:
                raise RuntimeError(f"Native mismatch: {name}, case {index}")
        native = {"native": len(corpus), "binary_pin_rebindings": 0}
    else:
        native = helper.native_replay(name.removesuffix("-unit").replace("-", "_"))
    return {**native, **rust_replay(unit)}


def retained():
    """Rebuild and replay every retained corpus, resuming only matching source/artifact pins."""
    run("cargo", "build", "--workspace", "--locked", "--offline", log="retained-build")
    pin = replay_pin()
    write(AUDIT / "replays/source-pin.json", pin)

    def replay(unit):
        path = AUDIT / "replays" / (unit.name + ".json")
        if path.exists() and read(path).get("run_id") == pin["run_id"]:
            return unit.name, read(path)
        value = json.loads(run(runtime(unit), __file__, "--replay-unit", unit.name,
                               "--run-folder", AUDIT, log="replay-" + unit.name))
        count = len(rows(unit / "cases.jsonl"))
        if value["native"] != count or value["total"] != count:
            raise RuntimeError(f"Incomplete replay: {unit.name}")
        value["run_id"] = pin["run_id"]
        write(path, value)
        print(f"Native {unit.name}: {count}/{count}; Rust {value['rust']}/{count}", flush=True)
        return unit.name, value

    with ThreadPoolExecutor(max_workers=4) as pool:
        results = dict(pool.map(replay, units()))
    if replay_pin() != pin:
        raise RuntimeError("Sources or artifacts changed during replay.")
    previous = {name: value for name, value in results.items() if name not in NEW_UNITS}
    passed = all(value["rust_failed"] == 0 for value in results.values())
    write(AUDIT / "retained.json", {"passed": passed, "adapters": len(previous),
                                    "cases": sum(value["rust"] for value in previous.values()), "replays": previous})
    write(AUDIT / "final-rust-replay.json", {"passed": passed, "adapters": len(results),
                                             "cases": sum(value["rust"] for value in results.values()), **pin})
    if not passed:
        raise RuntimeError("Historical/native conflicts remain; see conflicts/ without changing any expectations.")


def workspace():
    """Run complete workspace formatting, all-target checks/tests/lints and both build profiles."""
    commands = {
        "fmt": ["fmt", "--all", "--", "--check"],
        "check": ["check", "--workspace", "--all-targets", "--locked", "--offline"],
        "clippy": ["clippy", "--workspace", "--all-targets", "--locked", "--offline", "--", "-D", "warnings"],
        "tests": ["test", "--workspace", "--locked", "--offline"],
        "debug": ["build", "--workspace", "--locked", "--offline"],
        "release": ["build", "--workspace", "--release", "--locked", "--offline"],
    }
    result = {}
    for name, arguments in commands.items():
        output = run("cargo", *arguments, log="workspace-" + name)
        result[name] = {"passed": True}
        if name == "tests":
            result[name]["passed_tests"] = sum(map(int, re.findall(r"test result: ok\. (\d+) passed", output)))
        write(AUDIT / "workspace.json", result)
        print("Workspace " + name + " passed", flush=True)


def workspace_delta(base_run):
    """Recheck a DOT-only final change against a complete source-bound workspace pass."""
    if base_run is None:
        raise RuntimeError("workspace-delta requires --base-run with the passing full workspace folder.")
    base = base_run.resolve()
    if not base.is_relative_to(HERE):
        raise RuntimeError("The base workspace receipt must belong to this milestone.")
    baseline = read(base / "source-pin.json")
    complete = read(base / "workspace.json")
    if set(complete) != {"fmt", "check", "clippy", "tests", "debug", "release"} or not all(value["passed"] for value in complete.values()):
        raise RuntimeError("The base workspace did not pass every complete check.")
    if read(base / "phase-pins/workspace.json") != baseline:
        raise RuntimeError("The base workspace lacks its exact successful source pin.")
    current = source_pin()
    changed = {name: {"before": baseline.get(name), "after": current.get(name)}
               for name in baseline.keys() | current.keys() if baseline.get(name) != current.get(name)}
    verifier = "rust/migration-audit-r1-r3/verify.py"
    old_verifier = baseline[verifier]
    if digest(HERE / "verifier-history" / (old_verifier + ".py")) != old_verifier:
        raise RuntimeError("The original successful verifier version was not archived.")
    allowed = {
        verifier, "rust/ast-foundation-unit/src/dot.rs", "rust/arm-context-core/tests/dot.rs",
        "rust/dot-unit/src/port.rs", "rust/dot-unit/cases.jsonl", "rust/dot-unit/recorded-from.json",
        "rust/dot-unit/rust-anything.json", "rust/reference/dot.py", "rust/dot-fixtures/inputs.jsonl",
        "rust/dot-fixtures/native/observe.cpp", "rust/dot-fixtures/native/CMakeLists.txt",
        "rust/dot-fixtures/native-build/Release/_dot_oracle.pyd",
    }
    if changed.keys() - allowed:
        raise RuntimeError(f"Changes beyond the reviewed DOT-only delta require a full workspace rerun: {sorted(changed.keys() - allowed)}")
    commands = {
        "fmt": ["fmt", "--all", "--", "--check"],
        "check": ["check", "--workspace", "--all-targets", "--locked", "--offline"],
        "clippy": ["clippy", "--workspace", "--all-targets", "--locked", "--offline", "--", "-D", "warnings"],
        "ast-tests": ["test", "-p", "ferriton-ast-foundation-core", "--locked", "--offline"],
        "context-dot-tests": ["test", "-p", "ferriton-arm-context-core", "--test", "dot", "--locked", "--offline"],
        "adapter-tests": ["test", "-p", "ferriton-dot", "--locked", "--offline"],
        "debug": ["build", "--workspace", "--locked", "--offline"],
        "release": ["build", "--workspace", "--release", "--locked", "--offline"],
    }
    result = {}
    for name, arguments in commands.items():
        output = run("cargo", *arguments, log="workspace-delta-" + name)
        result[name] = {"passed": True}
        if name.endswith("tests"):
            result[name]["passed_tests"] = sum(map(int, re.findall(r"test result: ok\. (\d+) passed", output)))
        write(AUDIT / "workspace-delta.json", {"passed": len(result) == len(commands),
                                               "base_run": base.relative_to(ROOT).as_posix(),
                                               "base_full_workspace_tests": complete["tests"]["passed_tests"],
                                               "changed_sources": changed, "final_checks": result,
                                               "note": "The full suite passed at the linked baseline; only the listed DOT changes occurred, followed by final focused tests and complete fmt/check/Clippy/Debug/Release."})
        print("Final DOT delta " + name + " passed", flush=True)


def features():
    """Test and lint all eight independent LLVM/Z3/Bitwuzla Context configurations once."""
    result = {}
    for count in range(4):
        for selected in combinations(("llvm", "z3", "bitwuzla"), count):
            name = "-".join(selected) or "disabled"
            flags = ["--features", ",".join(selected)] if selected else []
            args = ["-p", "ferriton-arm-context-core", "--no-default-features", *flags, "--locked", "--offline"]
            run("cargo", "clippy", *args, "--all-targets", "--", "-D", "warnings", log="feature-" + name + "-clippy")
            output = run("cargo", "test", *args, log="feature-" + name + "-tests")
            result[name] = {"passed": True, "passed_tests": sum(map(int, re.findall(r"test result: ok\. (\d+) passed", output)))}
            write(AUDIT / "features.json", result)
            print("Feature " + name + " passed", flush=True)
    # Public backend conversion tests are in solver-core and are not inherited by
    # the Context test harness; execute its both-enabled direct API consumers too.
    run("cargo", "test", "-p", "ferriton-solver-core", "--all-features", "--locked", "--offline", log="solver-public-converters")


def affected_gates():
    """Gate affected historical adapters in new isolated copies with their audited runners."""
    names = ("ast-foundation", "ast-array", "ast-transform", "symbolic-export", "solver", "synthesis",
             "llvm", "aarch64-dataflow", "arm-instruction-forms", "ir-builder", "concolic")
    result = {}
    for name in names:
        original = ROOT / "rust" / (name + "-unit")
        target = AUDIT / "gated" / original.name
        target.mkdir(parents=True, exist_ok=True)
        for filename in ("Cargo.toml", "build.rs", "rust-anything.json", "recorded-from.json", "cases.jsonl"):
            if (original / filename).exists():
                shutil.copyfile(original / filename, target / filename)
        for folder in ("src", "data", "python"):
            if (original / folder).exists():
                shutil.copytree(original / folder, target / folder, dirs_exist_ok=True)
        # Keep the prior passing gate's test/assertion floor in the isolated copy.
        floor = original / ".rust-anything/tests.json"
        if floor.exists():
            (target / ".rust-anything").mkdir(exist_ok=True)
            shutil.copyfile(floor, target / ".rust-anything/tests.json")
        for source in (original / "src").rglob("*.rs"):
            for relative in re.findall(r'include_(?:str|bytes)!\(\s*"([^"\n]+)"\s*\)', source.read_text(encoding="utf-8")):
                destination = (target / source.relative_to(original)).parent / relative
                destination = destination.resolve()
                if not destination.is_relative_to(AUDIT):
                    raise RuntimeError(f"Include escaped isolated gate folder: {destination}")
                destination.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile((source.parent / relative).resolve(), destination)
        cargo = (target / "Cargo.toml").read_text(encoding="utf-8-sig")
        cargo = re.sub(r'path = "([^"]+)"', lambda match: 'path = "' + (original / match[1]).resolve().as_posix() + '"', cargo)
        cargo += '\n[workspace]\n\n[patch.crates-io]\ncapstone = { path = "' + (ROOT / "rust/vendor/capstone").as_posix() + '" }\n'
        (target / "Cargo.toml").write_text(cargo, encoding="utf-8")
        shutil.copyfile(ROOT / "Cargo.lock", target / "Cargo.lock")
        manifest = read(target / "rust-anything.json")
        if "size_sources" in manifest:
            manifest["size_sources"] = [str((original / path).resolve()) for path in manifest["size_sources"]]
        write(target / "rust-anything.json", manifest)
        tool = TOOL if name in {"solver", "synthesis", "llvm", "arm-instruction-forms"} else RETAINED_TOOL
        python = runtime(original)
        value = json.loads(run(tool, "gate", target, "--json", log="gate-retained-" + name,
                               env={"PYO3_PYTHON": python, "PATH": str(python.parent) + os.pathsep + os.environ["PATH"],
                                    "CARGO_TARGET_DIR": ROOT / "target/solver-gates", "CARGO_NET_OFFLINE": "true",
                                    "RUST_ANYTHING_PYTHON_RAISE_PROBE": ROOT / "rust/solver-fixtures/trace_errors.py"}))
        if not value["passed"]:
            raise RuntimeError(f"Gate failed: {name}: {value}")
        result[name] = value
        write(AUDIT / "affected-gates.json", result)
        print("Affected gate " + name + " passed", flush=True)


def main():
    """Run one isolated phase, pinning every result to sources unchanged during that phase."""
    global AUDIT
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--phase", choices=("preserve", "workspace", "workspace-delta", "features", "retained", "affected-gates"))
    parser.add_argument("--replay-unit")
    parser.add_argument("--run-folder", type=Path)
    parser.add_argument("--base-run", type=Path)
    arguments = parser.parse_args()
    initialize()
    preserve()
    if arguments.replay_unit:
        if arguments.run_folder:
            AUDIT = arguments.run_folder.resolve()
            if not AUDIT.is_relative_to(HERE):
                raise RuntimeError("Replay output must stay within this milestone.")
        print(json.dumps(replay_unit(arguments.replay_unit)))
        return
    pin = source_pin()
    version = hashlib.sha256(json.dumps(pin, sort_keys=True).encode()).hexdigest()
    AUDIT = HERE / "runs" / version[:16]
    AUDIT.mkdir(parents=True, exist_ok=True)
    write(AUDIT / "source-pin.json", pin)
    archive = HERE / "verifier-history" / (digest(Path(__file__)) + ".py")
    archive.parent.mkdir(exist_ok=True)
    if not archive.exists():
        shutil.copyfile(__file__, archive)
    phase = arguments.phase or "preserve"
    if phase == "preserve":
        write(AUDIT / "preservation.json", preserve())
    elif phase == "workspace":
        workspace()
    elif phase == "workspace-delta":
        workspace_delta(arguments.base_run)
    elif phase == "features":
        features()
    elif phase == "retained":
        retained()
    elif phase == "affected-gates":
        affected_gates()
    if source_pin() != pin:
        raise RuntimeError(f"Sources changed during phase: {phase}")
    write(AUDIT / "phase-pins" / (phase + ".json"), pin)
    write(HERE / "latest-run.json", {"folder": AUDIT.relative_to(ROOT).as_posix(), "source_run_id": version})
    print(f"Verified {phase}; receipts: {AUDIT}", flush=True)


if __name__ == "__main__":
    main()
