"""Verify and freeze the Context LEA native planning checkpoint and retained behavior."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import importlib.machinery
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tomllib
import types

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SOURCE = ROOT / "rust/oracle-native/triton-pinned"
RELEASE = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
LEGACY_DLL = "1be976a3ebda552e0afdf56a2e632f75303bc0ca430ba0dd1cf1e49f062a2044"
RUNS = 10

sys.path[:0] = [str(HERE / "adapter"), str(HERE)]
from context_lea import INVALID, scenario
from corpus import expected, invalid_requests, workloads


def digest(path):
    """Return the SHA-256 of the file's actual bytes."""
    return sha256(path.read_bytes()).hexdigest()


def compact(value):
    """Return canonical JSON for freezing requests and comparing ordered observations."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def run(*args):
    """Run a checked command from the workspace and return UTF-8 stdout."""
    result = subprocess.run([str(arg) for arg in args], cwd=ROOT, capture_output=True,
                            encoding="utf-8", errors="replace", timeout=900)
    if result.returncode:
        raise RuntimeError(f"{args!r}\n{(result.stdout + result.stderr)[-5000:]}")
    return result.stdout


def freeze(name, data, lines=False):
    """Write new evidence once, rejecting any subsequent difference."""
    text = "".join(compact(row) + "\n" for row in data) if lines else json.dumps(data, indent=2) + "\n"
    path = HERE / name
    if path.exists():
        assert path.read_text(encoding="utf-8") == text, f"Frozen evidence changed: {name}"
    else:
        path.write_text(text, encoding="utf-8", newline="\n")


def preserve():
    """Check prior artifacts, documentation before-images and the pinned native source."""
    assert sys.version_info[:2] == (3, 14), "Use Python 3.14 for the frozen native error messages."
    baseline = json.loads((HERE / "baseline.json").read_text(encoding="utf-8"))
    for name, wanted in baseline["files"].items():
        path = HERE / "before" / name if name in baseline["docs"] else ROOT / name
        assert digest(path) == wanted, f"Prior artifact changed: {name}"
    assert run("git", "-C", SOURCE, "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", SOURCE, "status", "--porcelain=v1", "-uno")
    lock = json.loads((ROOT / "rust/source-lock.json").read_text(encoding="utf-8"))
    assert all(digest(SOURCE / name) == wanted for name, wanted in lock.items())
    dll = digest(RELEASE / "triton.dll")
    assert dll == digest(RELEASE / "triton.pyd") == digest(ROOT / "rust/oracle-native/triton.pyd")
    assert dll == digest(HERE / "native-build/Release/triton.dll")
    return {"prior_files_preserved": len(baseline["files"]) - len(baseline["docs"]),
            "prior_docs_archived": len(baseline["docs"]), "source_lock_entries": len(lock)}


def native_replay(unit):
    """Replay a frozen adapter with its binary pin rebound to this verified source rebuild."""
    preserve()
    path = ROOT / "rust/reference" / f"{unit}.py"
    source = path.read_text(encoding="utf-8")
    dll = digest(RELEASE / "triton.dll")
    replacements = source.count(LEGACY_DLL)
    rebound = source.replace(LEGACY_DLL, dll)
    numeric_pin = '_lock["module_sha256"]'
    if unit == "numeric":
        assert rebound.count(numeric_pin) == 1
        rebound = rebound.replace(numeric_pin, repr(dll))
        replacements += 1
    # Rebuilt binaries have different bytes. Keep every source fingerprint assertion
    # and behavior expectation; only rebind the binary assertion in this process.
    module = types.ModuleType(unit)
    module.__file__ = str(path)
    sys.modules[unit] = module
    sys.path.insert(0, str(path.parent))
    exec(compile(rebound, str(path), "exec"), module.__dict__)
    cases = [json.loads(line) for line in (ROOT / "rust" / f"{unit.replace('_', '-')}-unit/cases.jsonl").read_text(encoding="utf-8").split("\n") if line]
    for index, case in enumerate(cases, 1):
        assert case["fn"] == "scenario"
        assert module.scenario(*case["args"]) == case["ok"], (unit, index)
    return {"native": len(cases), "binary_pin_rebindings": replacements}


def rust_replay(unit):
    """Load the unchanged Rust bridge built by Cargo and replay its frozen string cases."""
    manifest = tomllib.loads((unit / "Cargo.toml").read_text(encoding="utf-8-sig"))
    library = manifest["package"]["name"].replace("-", "_")
    path = ROOT / "target/debug" / f"{library}.dll"
    name = f"{library}._native"
    loader = importlib.machinery.ExtensionFileLoader(name, str(path))
    spec = importlib.util.spec_from_file_location(name, path, loader=loader)
    module = importlib.util.module_from_spec(spec)
    loader.exec_module(module)
    # JSONL can contain literal U+2028 and U+0085 inside strings. Only LF
    # separates records; str.splitlines() would split those recorded values.
    cases = [json.loads(line) for line in (unit / "cases.jsonl").read_text(encoding="utf-8").split("\n") if line]
    for index, case in enumerate(cases, 1):
        assert module.scenario(*case["args"]) == case["ok"], (unit.name, index)
    return len(cases)


def port_map(units):
    """Run rust-anything map on isolated LF references and relocated manifest copies."""
    mirror = HERE / "native-build/relocated-reference"
    crates = HERE / "native-build/relocated-crates"
    mirror.mkdir(parents=True, exist_ok=True)
    relocations = []
    for unit in units:
        target = crates / unit.name
        target.mkdir(parents=True, exist_ok=True)
        manifest = json.loads((unit / "rust-anything.json").read_text(encoding="utf-8-sig"))
        old_root = manifest["root"]
        manifest["root"] = str(mirror)
        (target / "rust-anything.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
        path = ROOT / "rust/reference" / manifest["unit"]
        (mirror / path.name).write_bytes(path.read_bytes().replace(b"\r\n", b"\n"))
        for name in ("cases.jsonl", "recorded-from.json", "last-diff.json"):
            if (unit / name).exists() and not (target / name).exists():
                os.link(unit / name, target / name)
        relocations.append({"unit": manifest["unit"], "original_manifest_root": old_root,
                            "source_manifest_sha256": digest(unit / "rust-anything.json"),
                            "reference_line_endings": "LF"})
    initial = json.loads(run("rust-anything", "map", mirror, "--crates", crates, "--json"))
    # Three historical units were recorded with CRLF, the others with LF. Recover
    # that distinction in copies; never rewrite their source or recording pins.
    changed = {port["unit"] for port in initial["ports"] if port.get("changed_upstream")}
    for row in relocations:
        if row["unit"] in changed:
            path = mirror / row["unit"]
            path.write_bytes(path.read_bytes().replace(b"\n", b"\r\n"))
            row["reference_line_endings"] = "CRLF"
    mapped = json.loads(run("rust-anything", "map", mirror, "--crates", crates, "--check", "--json"))
    assert len(mapped["ports"]) == len(units) and not mapped["not_ported"]
    freeze("port-map.json", mapped)
    freeze("manifest-relocations.json", relocations)
    return len(mapped["ports"])


def transport_cases():
    """Return extra native requests that distinguish JSON tokens and exact decoded keys."""
    base = compact(dict(arch="arm32", family="init", a=0, b=0, c=0))
    valid = [base.replace('"a":0', '"a":-0'),
             base.replace('"arch"', '"\\u0061rch"'),
             '{"c":0,"b":0,"a":0,"family":"init","arch":"arm32"}',
             base.replace('"a":0', '"a":999,"a":0')]
    invalid = [base.replace('"a":0', f'"a":{token}') for token in ("-0.0", "0e0", "false", "1e9999")]
    invalid += [base.replace("arm32", "arm\uff13\uff12"), base.replace("init", "\u521d\u59cb\u5316")]
    invalid += ['{"arch":"arm32","family":"boundary","a":0,"b":0,"c":1}']
    return valid, invalid


def native_cases():
    """Check each native request ten times against independently computed ordered rows."""
    inputs, observations = [], []
    families = Counter()
    row_count = 0
    requests = list(workloads())
    valid, invalid = transport_cases()
    all_valid = [(compact(req), req) for req in requests] + [(text, json.loads(text)) for text in valid]
    for request, req in all_valid:
        wanted = expected(req)
        output = scenario(request)
        assert json.loads(output) == wanted, req
        assert all(scenario(request) == output for _ in range(RUNS - 1)), req
        families[req["family"]] += 1
        row_count += len(wanted)
        case = {"fn": "scenario", "args": [request]}
        inputs.append(case)
        observations.append(case | {"ok": output})
    invalid += list(invalid_requests())
    for request in invalid:
        assert all(scenario(request) == INVALID for _ in range(RUNS)), request
        case = {"fn": "scenario", "args": [request]}
        inputs.append(case)
        observations.append(case | {"ok": INVALID})
    assert len(inputs) == len({row["args"][0] for row in inputs})
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    return {"native_scenarios": len(requests), "valid_transport_cases": len(valid),
            "invalid_requests": len(invalid), "recordable_cases": len(inputs),
            "identical_native_runs_per_request": RUNS,
            "independent_observation_rows_per_pass": row_count, "families": dict(families)}


def main():
    """Freeze current evidence after native checks, retained replay and source preservation."""
    preservation = preserve()
    result = native_cases()
    analysis = json.loads(run("rust-anything", "analyze", HERE / "adapter", "--lang", "python", "--json"))
    assert analysis["start_here"] == ["context_lea.py"] and not analysis["dependencies"]
    assert analysis["summary"]["ready"] == 1 and not analysis["summary"]["blocked"] and not analysis["summary"]["keep"]
    freeze("analysis.json", analysis)
    run("cargo", "build", "--workspace", "--locked", "--offline")
    units = sorted(path.parent for path in (ROOT / "rust").glob("*-unit/rust-anything.json"))
    assert len(units) == 29
    mapped = port_map(units)

    def replay(unit):
        name = unit.name.removesuffix("-unit").replace("-", "_")
        native = json.loads(run(sys.executable, __file__, "--replay", name))
        rust = rust_replay(unit)
        assert native["native"] == rust
        print(f"{name}: native and Rust {rust}/{rust}", flush=True)
        return name, native | {"rust": rust}

    with ThreadPoolExecutor(max_workers=3) as pool:
        retained = dict(pool.map(replay, units))
    assert sum(row["native"] for row in retained.values()) == 33577
    sources = ("src/libtriton/callbacks/callbacks.cpp", "src/libtriton/context/context.cpp",
               "src/libtriton/engines/symbolic/symbolicEngine.cpp",
               "src/libtriton/includes/triton/symbolicEngine.hpp",
               "src/libtriton/includes/triton/context.hpp", "src/libtriton/arch/memoryAccess.cpp")
    inventory = {"commit": PIN, "tree": run("git", "-C", SOURCE, "rev-parse", "HEAD^{tree}").strip(),
                 "source_checkout": "rust/oracle-native/triton-pinned", "capstone_version": "5.0.7",
                 "python_version": sys.version.split()[0],
                 "native_dll_sha256": digest(RELEASE / "triton.dll"),
                 "capstone_dll_sha256": digest(RELEASE / "capstone.dll"),
                 "sources": {name: digest(SOURCE / name) for name in sources}}
    freeze("source-inventory.json", inventory)
    preserve()
    workspace = json.loads((HERE / "workspace-checks.json").read_text(encoding="utf-8"))
    assert workspace["passed"] and workspace["cargo_test"]["passed"] == 600
    assert workspace["cargo_test"]["failed"] == 0
    summary = {"passed": True, "checkpoint": "ADR-054 Context LEA native planning",
               **result, **preservation, "retained_adapters": len(retained), "mapped_ports": mapped,
               "retained_native_cases": 33577, "retained_rust_cases": 33577,
               "workspace_tests": workspace["cargo_test"]["passed"],
               "production_rust_changed": False, "bridge_generated": False,
               "retained_replays": dict(sorted(retained.items()))}
    artifacts = [path for path in HERE.rglob("*") if path.is_file()
                 and "native-build" not in path.parts and "__pycache__" not in path.parts
                 and "before" not in path.parts and path.name != "validation.json"]
    summary["artifacts_sha256"] = {path.relative_to(HERE).as_posix(): digest(path) for path in sorted(artifacts)}
    freeze("validation.json", summary)
    print(json.dumps({key: value for key, value in summary.items()
                      if key not in ("artifacts_sha256", "retained_replays")}, indent=2))


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--replay":
        print(json.dumps(native_replay(sys.argv[2])))
    else:
        main()
