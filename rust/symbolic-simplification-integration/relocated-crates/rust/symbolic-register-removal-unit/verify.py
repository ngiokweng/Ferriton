"""Replay native fixtures, the bridge corpus, affected adapters and workspace gates."""

from hashlib import sha256
import importlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

UNIT = Path(__file__).resolve().parent
ROOT = UNIT.parents[1]
PLANNING = ROOT / "rust/symbolic-register-removal-planning"
REFERENCE = ROOT / "rust/reference"
TOOL = ROOT.parent / "rust-anything/target/debug/rust-anything.exe"
SHADOW_DIR = UNIT / "shadow"
SHADOW_NAME = "ferriton_symbolic_register_removal_shadow"
SHADOW_SWITCH = "RUST_ANYTHING_UNIT_FERRITON_SYMBOLIC_REGISTER_REMOVAL"


def run(*args):
    result = subprocess.run(args, cwd=ROOT, capture_output=True, encoding="utf-8", timeout=900)
    if result.returncode:
        raise RuntimeError(f"{args!r}: {result.returncode}\n{(result.stdout + result.stderr)[-6000:]}")
    return result.stdout


def rows(path):
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line]


def outcome(*args):
    return json.loads(run(TOOL, *args, "--json"))


def gate(crate):
    result = outcome("gate", crate)
    assert result["passed"] and all(check["passed"] for check in result["checks"]), result
    return {check["name"]: check["detail"] for check in result["checks"]}


def shadows(cases):
    sys.path.insert(0, str(SHADOW_DIR))
    result = {}
    for mode in ("old", "shadow", "new", "original-override"):
        os.environ["RUST_ANYTHING_MODE"] = "shadow" if mode == "original-override" else mode
        if mode == "original-override":
            os.environ[SHADOW_SWITCH] = "original"
        else:
            os.environ.pop(SHADOW_SWITCH, None)
        module = importlib.import_module(SHADOW_NAME)
        assert all(module.scenario(*case["args"]) == case["ok"] for case in cases)
        expected = {"calls": len(cases) if mode == "shadow" else 0, "mismatches": 0}
        assert module.stats == expected, (mode, module.stats, expected)
        result[mode] = {"passed": len(cases), **module.stats}
        del sys.modules[SHADOW_NAME]
    return result


def main():
    recorded = json.loads((ROOT / "rust/path-constraint-integration/tool.json").read_text())
    assert sha256(TOOL.read_bytes()).hexdigest() == recorded["sha256"], "Unexpected rust-anything build"
    native = rows(PLANNING / "observations.jsonl")
    sys.path.insert(0, str(REFERENCE))
    from symbolic_register_removal import scenario as original

    for case in native:
        assert original(*case["args"]) == case["ok"]
        for _ in range(9):
            assert original(*case["args"]) == case["ok"]
    invalid = ("", "null", "[]", "{}", '{"arch":"x86","fixture":"single-register"}',
               '{"arch":"arm32","fixture":"unknown"}',
               '{"arch":"arm32","fixture":"single-register","extra":0}',
               '{"arch":"arm32","fixture":"single-register"')
    assert all(original(request) == '"invalid request"' for request in invalid)
    print(f"Native observer: {len(native)} frozen scenarios x 10, {len(invalid)} invalid requests", flush=True)

    run(TOOL, "build", UNIT)
    diff = outcome("diff", UNIT)
    cases = rows(UNIT / "cases.jsonl")
    assert diff["passed"] == diff["total"] == len(cases)
    assert all(any(row["args"] == case["args"] and row["ok"] == case["ok"] for row in cases)
               for case in native)
    print(f"New adapter: {diff['passed']}/{diff['total']}", flush=True)

    mapped = outcome("map", REFERENCE, "--crates", ROOT / "rust", "--check")
    assert len(mapped["ports"]) == 24 and not mapped["not_ported"]
    assert all(row["last_diff"][0] == row["last_diff"][1] for row in mapped["ports"])
    retained, gates = {}, {}
    for entry in mapped["ports"]:
        name, crate = entry["unit"], Path(entry["crate"])
        if name != "symbolic_register_removal.py":
            run(TOOL, "build", crate)
            replay = outcome("diff", crate)
            assert replay["passed"] == replay["total"] == entry["cases"], name
            retained[name] = replay["passed"]
        manifest = (crate / "Cargo.toml").read_text(encoding="utf-8")
        port = (crate / "src/port.rs").read_text(encoding="utf-8")
        if (name == "ast_foundation.py" or "ferriton-ast-foundation-" in manifest
                or "ast-foundation-unit/src/port.rs" in port):
            gates[name] = gate(crate)
    assert len(gates) >= 6, gates
    print(f"Retained adapters: {sum(retained.values())}/{sum(retained.values())}; {len(gates)} affected gates", flush=True)

    if not (SHADOW_DIR / f"{SHADOW_NAME}.py").is_file():
        run(TOOL, "shadow", UNIT)
    shadow = shadows(cases)
    print("Shadow modes: old, shadow, new, and original override all pass", flush=True)

    commands = {
        "fmt": ["fmt", "--all", "--", "--check"],
        "check": ["check", "--workspace", "--all-targets", "--locked", "--offline"],
        "clippy": ["clippy", "--workspace", "--all-targets", "--locked", "--offline", "--", "-D", "warnings"],
        "tests": ["test", "--workspace", "--locked", "--offline"],
        "release": ["build", "--workspace", "--release", "--locked", "--offline"],
        "typed_core": ["test", "-p", "ferriton-ast-foundation-core", "--test", "symbolic_register_removal", "--locked", "--offline"],
    }
    workspace = {}
    for name, args in commands.items():
        output = run("cargo", *args)
        workspace[name] = {"passed": True}
        if name in ("tests", "typed_core"):
            workspace[name]["tests_passed"] = sum(map(int, re.findall(r"test result: ok\. (\d+) passed", output)))
        print(f"Workspace {name}: passed", flush=True)

    report = {
        "checkpoint": "ARM symbolic register expression removal",
        "native": {"scenarios": len(native), "runs_each": 10, "invalid_requests": len(invalid)},
        "diff": {"passed": diff["passed"], "total": diff["total"]},
        "retained": {"units": len(retained), "cases": sum(retained.values()), "units_detail": retained},
        "affected_gates": gates,
        "shadow": shadow,
        "workspace": workspace,
        "bench": outcome("bench", UNIT, "--min-ms", "1000"),
    }
    (UNIT / "validation.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"diff": report["diff"], "retained_cases": report["retained"]["cases"],
                      "bench": report["bench"]}, indent=2))


if __name__ == "__main__":
    main()
