"""Append native transport traps while preserving the initial corpus as an exact prefix."""

import hashlib
import json
from pathlib import Path
import shutil
import sys
import importlib.util

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/block-simplification-unit"
AUDIT = ROOT / "rust/block-simplification-integration"


def main():
    """Record only new native requests; require the entire earlier expected byte prefix."""
    assert not (HERE / "transport-seal.json").exists()
    prefix = (UNIT / "cases.jsonl").read_bytes()
    initial = json.loads((HERE / "observer-seal.json").read_text())
    assert hashlib.sha256(prefix).hexdigest() == initial["sha256"]["rust/block-simplification-unit/cases.jsonl"]
    shutil.copyfile(UNIT / "recorded-from.json", HERE / "pre-transport-recorded-from.json")
    base = '{"program":0,"padding":false,"seed":0,"hook":0}'
    requests = [base.replace('"program":0', '"program":-0'), base.replace('"seed":0','"seed":-0'), base.replace('"hook":0','"hook":-0'), base.replace('"program"','"pr\\u006fgram"'), base.replace('"program":0','"program":99,"program":0'), base.replace('"seed":0','"seed":99,"seed":0'), base.replace('"padding":false','"padding":true,"padding":false'), '{"hook":0,"seed":0,"padding":false,"program":0}']
    for field in ("program", "seed", "hook"):
        requests += [base.replace('"' + field + '":0', '"' + field + '":' + token) for token in ("0.0", "0e0", "false", "1e9999", "NaN")]
    requests += [base.replace('"padding":false','"padding":0'), base.replace('"padding":false','"padding":null')]
    added = [dict(fn="scenario", args=[request]) for request in requests]
    (HERE / "transport-inputs.jsonl").write_text("".join(json.dumps(row)+"\n" for row in added),encoding="utf-8")
    (HERE / "all-inputs.jsonl").write_bytes((HERE / "inputs.jsonl").read_bytes() + (HERE / "transport-inputs.jsonl").read_bytes())
    spec = importlib.util.spec_from_file_location("block_verifier", UNIT / "verify.py")
    verifier = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(verifier)
    m = verifier.load()
    m.run("rust-anything", "record", UNIT, "--inputs", HERE / "all-inputs.jsonl", log="record-transport")
    assert (UNIT / "cases.jsonl").read_bytes().startswith(prefix)
    sys.path.insert(0,str(ROOT / "rust/reference"))
    import block_simplification as native
    cases = m.rows(UNIT / "cases.jsonl")[initial["cases"]:]
    assert len(cases) == len(added)
    for repeat in range(2):
        for case in cases: assert native.scenario(*case["args"]) == case["ok"]
    paths = [UNIT / "cases.jsonl",UNIT / "recorded-from.json", HERE / "pre-transport-recorded-from.json",HERE / "all-inputs.jsonl", HERE / "transport-inputs.jsonl"]
    receipt = dict(cases=initial["cases"]+len(cases), additional_cases=len(cases), original_prefix_bytes=len(prefix), original_prefix_sha256=hashlib.sha256(prefix).hexdigest(), native_repeats=2, sha256={p.relative_to(ROOT).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in paths})
    (HERE / "transport-seal.json").write_text(json.dumps(receipt,indent=2)+"\n",encoding="utf-8")
    print(f"Appended {len(cases)} native transport cases; original {initial['cases']} remain byte-for-byte")


if __name__ == "__main__":
    main()
