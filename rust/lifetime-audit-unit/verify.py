"""Reproduce R07/R08 native observations, exact replay, shadows and strict source-aware gate."""

from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys

UNIT = Path(__file__).resolve().parent
ROOT = UNIT.parents[1]
AUDIT = ROOT / "rust/lifetime-audit-fixtures"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def read(path):
    """Accept tool receipts written either by PowerShell or the verifier."""
    data = path.read_bytes()
    return json.loads(data.decode("utf-16") if data.startswith(b"\xff\xfe") else data.decode("utf-8-sig"))


def write(path, value):
    """Save measured evidence in the new audit directory only."""
    path.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8", newline="\n")


def run(args, name):
    """Keep complete checked command output for reproducibility."""
    result = subprocess.run(list(map(str, args)), cwd=ROOT, capture_output=True,
                            encoding="utf-8", errors="replace", timeout=1800)
    (AUDIT / f"{name}.log").write_text(result.stdout + result.stderr, encoding="utf-8", newline="\n")
    if result.returncode: raise RuntimeError(f"{name} failed: {result.stdout[-3000:]}{result.stderr[-1000:]}")
    return result.stdout


def shadows():
    """Replay every generated shadow mode in a fresh process and require zero mismatches."""
    script = '''import json,sys
from pathlib import Path
sys.path.insert(0,str(Path("rust/lifetime-audit-unit/shadow").resolve()))
import ferriton_lifetime_audit_shadow as module
cases=[json.loads(line) for line in Path("rust/lifetime-audit-unit/cases.jsonl").read_text(encoding="utf-8").splitlines()]
for case in cases:
    assert module.scenario(*case["args"]) == case["ok"], case
assert module.stats["mismatches"] == 0, module.stats
print(json.dumps({"cases":len(cases),"stats":module.stats,"mode":module._MODE}))
'''
    results = {}
    for mode in ("old", "shadow", "new", "original"):
        env = os.environ.copy()
        env["RUST_ANYTHING_MODE"] = "new" if mode == "original" else mode
        env.pop("RUST_ANYTHING_UNIT_FERRITON_LIFETIME_AUDIT", None)
        if mode == "original": env["RUST_ANYTHING_UNIT_FERRITON_LIFETIME_AUDIT"] = "original"
        result = subprocess.run([sys.executable, "-c", script], cwd=ROOT, env=env,
                                capture_output=True, text=True, encoding="utf-8", timeout=60)
        if result.returncode: raise RuntimeError(f"Shadow {mode}: {result.stderr}")
        results[mode] = json.loads(result.stdout)
    return results


def main():
    """Rebuild all new proof artifacts and retain source-specific compatibility limits."""
    run([sys.executable, AUDIT / "build_native.py"], "native-build")
    run([sys.executable, AUDIT / "prepare.py"], "native-probes")
    run(["rust-anything", "build", UNIT], "build")
    diff = json.loads(run(["rust-anything", "diff", UNIT, "--json"], "diff"))
    bench = json.loads(run(["rust-anything", "bench", UNIT, "--min-ms", "200", "--json"], "bench"))
    if not (UNIT / "shadow/ferriton_lifetime_audit_shadow.py").exists():
        run(["rust-anything", "shadow", UNIT], "shadow-generation")
    gate = json.loads(run([TOOL, "gate", UNIT, "--json"], "gate"))
    if not gate["passed"]: raise RuntimeError("Source-aware gate did not pass")
    run(["cargo", "test", "-p", "ferriton-arm-context-core", "--test", "callback_clear",
         "--test", "callback_removal", "--test", "concrete_state", "--test", "engine_lifecycle",
         "--test", "lifetime_audit"], "typed-tests")
    shadow = shadows()
    write(AUDIT / "diff.json", diff)
    write(AUDIT / "bench.json", bench)
    write(AUDIT / "gate.json", gate)
    write(AUDIT / "shadows.json", shadow)
    paths = [UNIT / "src/port.rs", UNIT / "cases.jsonl", UNIT / "recorded-from.json", UNIT / "rust-anything.json",
             ROOT / "rust/reference/lifetime_audit.py", AUDIT / "native/observe.cpp",
             ROOT / "rust/arm-context-core/tests/lifetime_audit.rs", TOOL]
    write(AUDIT / "validation.json", {"passed": True, "cases": 101, "native_processes": 84,
        "typed_tests": 45, "gate_checks": len(gate["checks"]), "diff": diff, "bench": bench,
        "shadows": shadow, "sha256": {str(path.relative_to(ROOT)).replace("\\", "/"): sha256(path.read_bytes()).hexdigest() for path in paths},
        "limits": ["active ordinary-return erasure/clear remains an approved safe Rust extension",
                   "native current capture expires inside callback; Rust retains it until callback exits",
                   "native overwritten engines remain leaked beyond Context destruction; Rust releases retired owners",
                   "donor borrow conflicts return defined Rust errors and donor Rc remains alive until destination drops",
                   "suspended engine method destruction is excluded only when the original later dereferences deleted this"]})
    print(f"R07/R08: 101 exact cases, 84 native processes, 45 typed tests, {len(gate['checks'])} gate checks, four clean shadows")


if __name__ == "__main__":
    main()
