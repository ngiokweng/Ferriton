"""Preflight and repeat native form cases in isolated processes before Rust implementation."""

from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
AUDIT = ROOT / "rust/arm-instruction-forms-integration"
PYTHON = ROOT / "rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"


def worker(source, target):
    """Execute native requests in order, flushing each result so a native crash is localized."""
    sys.path.insert(0, str(ROOT / "rust/reference"))
    from arm_instruction_forms import scenario
    with Path(target).open("w", encoding="utf-8", buffering=1) as output:
        for line in Path(source).read_text(encoding="utf-8").splitlines():
            case = json.loads(line)
            output.write(json.dumps(case | {"ok": scenario(*case["args"])}, ensure_ascii=False) + "\n")


def preflight(index, cases):
    """Return native outputs and isolated crash inputs for one shard without hiding errors."""
    folder = AUDIT / "native-preflight"
    folder.mkdir(parents=True, exist_ok=True)
    source, target = folder / f"{index}-inputs.jsonl", folder / f"{index}-outputs.jsonl"
    remaining, passed, crashed = cases, [], []
    while remaining:
        source.write_text("".join(json.dumps(case) + "\n" for case in remaining), encoding="utf-8")
        result = subprocess.run([str(PYTHON), __file__, "--worker", str(source), str(target)], cwd=ROOT, capture_output=True)
        rows = [json.loads(line) for line in target.read_text(encoding="utf-8").split("\n") if line]
        passed.extend(rows)
        if result.returncode == 0:
            assert len(rows) == len(remaining)
            break
        if result.returncode & 0xffffffff not in (0xc0000005, 0xc00000fd, 0xc0000374):
            raise RuntimeError(result.stderr.decode(errors="replace"))
        crashed.append(remaining[len(rows)] | {"exit_code": hex(result.returncode & 0xffffffff)})
        remaining = remaining[len(rows) + 1:]
    return passed, crashed


def main():
    """Generate all baseline form cases, isolate native undefined states and repeat exact results."""
    programs = json.loads((HERE / "programs.json").read_text(encoding="utf-8"))
    requests = [dict(program=index, seed=seed, mode=mode, entry=2 if "prepared" in program else 0, hook=0)
                for index, program in enumerate(programs) for seed, mode in ((0, 0), (7, 2))]
    source = json.loads((ROOT / "rust/arm-instruction-forms-planning/source-inventory.json").read_text(encoding="utf-8"))
    ids = {arch: {row["id"] for row in source["sources"][arch]["routes"]} for arch in ("aarch64", "arm32")}
    selected = set()
    for index, program in enumerate(programs):
        arch = "aarch64" if program["arch"] == "aarch64" else "arm32"
        kind = program.get("prepared", {}).get("type", program["native_id"])
        key = (program["arch"], kind)
        if kind not in ids[arch] or key in selected:
            continue
        selected.add(key)
        entries = (2, 3, 5) if "prepared" in program else range(6)
        requests.extend(dict(program=index, seed=7, mode=mode, entry=entry, hook=0)
                        for mode in (0, 2) for entry in entries)
        requests.extend(dict(program=index, seed=1, mode=mode, entry=2, hook=0) for mode in range(8))
        requests.extend(dict(program=index, seed=7, mode=2, entry=entry, hook=hook)
                        for entry in (2, 5) for hook in range(1, 8))
    unique = {json.dumps(request, separators=(",", ":")): request for request in requests}
    for index, program in enumerate(programs):
        if len(program["code"]) > 1:
            for entry in range(6):
                for mode in (0, 2):
                    request = dict(program=index, seed=7, mode=mode, entry=entry, hook=0)
                    unique[json.dumps(request, separators=(",", ":"))] = request
    cases = [{"fn": "scenario", "args": [request]} for request in unique]
    original = HERE / "original-calls.json"
    if original.exists():
        cases.extend({"fn": "scenario", "args": [json.dumps(dict(program=row["program"], seed=0, mode=0, entry=entry, hook=0), separators=(",", ":"))]}
                     for row in json.loads(original.read_text(encoding="utf-8")) for entry in range(6))
        cases = list({row["args"][0]: row for row in cases}.values())
    prior = AUDIT / "before-program-routes/rust/arm-instruction-forms-fixtures/inputs.jsonl"
    if not prior.exists():
        prior = AUDIT / "before-native-boundaries/rust/arm-instruction-forms-fixtures/inputs.jsonl"
    if not prior.exists():
        prior = AUDIT / "before-original-tests/rust/arm-instruction-forms-fixtures/inputs.jsonl"
    if not prior.exists():
        prior = AUDIT / "before-final-conditions/rust/arm-instruction-forms-fixtures/inputs.jsonl"
    if not prior.exists():
        prior = AUDIT / "before-helper-extension/rust/arm-instruction-forms-fixtures/inputs.jsonl"
    if not prior.exists():
        prior = AUDIT / "before-branch-extension/rust/arm-instruction-forms-fixtures/inputs.jsonl"
    if prior.exists():
        prefix = [{"fn": row["fn"], "args": row["args"]} for row in
                  (json.loads(line) for line in prior.read_text(encoding="utf-8").split("\n") if line)]
        seen = {row["args"][0] for row in prefix}
        cases = prefix + [row for row in cases if row["args"][0] not in seen]
    shards = [cases[index:index + 300] for index in range(0, len(cases), 300)]
    with ThreadPoolExecutor(max_workers=4) as pool:
        result = list(pool.map(lambda item: preflight(*item), enumerate(shards)))
    passed = [row for rows, _ in result for row in rows]
    crashed = [row for _, rows in result for row in rows]
    for name, rows in (("inputs", [{"fn": row["fn"], "args": row["args"]} for row in passed]), ("native-outputs", passed), ("native-crashes", crashed)):
        (HERE / (name + ".jsonl")).write_text("".join(json.dumps(row, ensure_ascii=False) + "\n" for row in rows), encoding="utf-8")
    receipt = {"native_cases": len(passed), "isolated_native_crashes": len(crashed),
               "sha256": {path.relative_to(ROOT).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest()
                          for path in (HERE / "programs.json", ROOT / "rust/reference/arm_instruction_forms.py", HERE / "native-outputs.jsonl")}}
    (HERE / "preflight.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({key: value for key, value in receipt.items() if key != "sha256"}), flush=True)


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "--worker":
        worker(sys.argv[2], sys.argv[3])
    else:
        main()
