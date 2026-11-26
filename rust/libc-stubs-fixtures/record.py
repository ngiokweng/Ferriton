"""Record and seal the original libc-stubs module before Rust implementation."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/libc-stubs-unit"
AUDIT = ROOT / "rust/libc-stubs-integration"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def main():
    """Record every image byte, symbol, private patch and representative guest call."""
    assert not (HERE / "recording-seal.json").exists()
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    sys.path.insert(0, str(ROOT / "rust/reference"))
    from aarch64_dataflow import _native
    from libc_stubs import scenario
    t, _ = _native()
    code, symbols = t.STUBS.AARCH64.LIBC.code, t.STUBS.AARCH64.LIBC.symbols
    base = dict(op="catalog", index=0, size=0, name="strlen", base="16384", value=37, input="", symbolic=False)
    inputs = [base]
    inputs += [dict(base, op="slice", index=i, size=512) for i in range(0, len(code), 512)]
    inputs += [dict(base, op="slice", index=65536, size=65536)]
    inputs += [dict(base, op="slice", index=i, size=size) for i in (0, 1, len(code)-1, len(code), 65536) for size in (0, 1, 7, 65536)]
    inputs += [dict(base, op="lookup", name=name, base=str(address)) for name in [*symbols, "missing", "", "STRLEN", "字元", "strlen\0", "😀"] for address in (0, 0x4000, 2**64-1, 2**64-4096)]
    inputs += [dict(base, op="patch", name=name, index=index, size=65536, value=value) for name in ("strlen", "added", "字元", "\0") for index in (0, len(code)-1, len(code)) for value in (0, 255, 65536)]
    for name in ("strlen", "memcpy", "memset", "strcmp", "abs", "ffs", "atoi", "toupper"):
        for data in (b"", b"Ferriton", b"37", b"-42", bytes([1, 127, 128, 255]), b"a\0b"):
            for address in (0x4000, 0x8000):
                for symbolic in (False, True):
                    inputs.append(dict(base, op="run", name=name, input=data.hex(), base=str(address), symbolic=symbolic, value=97))
    path = HERE / "inputs.jsonl"
    path.write_text("".join(json.dumps(dict(fn="scenario", args=[json.dumps(row, separators=(",", ":"), ensure_ascii=False)]), ensure_ascii=False) + "\n" for row in inputs), encoding="utf-8")
    for command in (["analyze", ROOT / "rust/reference", "--json"], ["bridge", ROOT / "rust/reference", "libc_stubs.py", "--name", "ferriton-libc-stubs", "--out", UNIT], ["record", UNIT, "--inputs", path]):
        if command[0] == "bridge" and (UNIT / "rust-anything.json").exists(): continue
        result = subprocess.run([str(TOOL), *map(str, command)], cwd=ROOT, capture_output=True, text=True, encoding="utf-8")
        (AUDIT / (command[0] + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
        if result.returncode: raise RuntimeError(result.stdout + result.stderr)
        print(command[0] + " passed", flush=True)
    cases = [json.loads(line) for line in (UNIT / "cases.jsonl").read_text(encoding="utf-8").splitlines()]
    for repeat in range(2):
        for case in cases: assert scenario(*case["args"]) == case["ok"], case["args"]
        print(f"Native repeat {repeat + 1}: {len(cases)} exact", flush=True)
    files = [UNIT / "cases.jsonl", UNIT / "recorded-from.json", ROOT / "rust/reference/libc_stubs.py", path, ROOT / "rust/oracle-native/triton.pyd", ROOT / "rust/oracle-native/triton-pinned/src/libtriton/stubs/aarch64-libc.cpp", ROOT / "rust/oracle-native/triton-pinned/src/libtriton/includes/triton/stubs.hpp"]
    sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
    production = {p.relative_to(ROOT).as_posix():sha(p) for p in (ROOT / "rust/arm-context-core/src").rglob("*") if p.is_file()}
    seal = dict(cases=len(cases), inputs=len(inputs), native_repeats=2, code_bytes=len(code), symbols=len(symbols), code_sha256=hashlib.sha256(code).hexdigest(), production_before=production, sha256={p.relative_to(ROOT).as_posix():sha(p) for p in files})
    (HERE / "recording-seal.json").write_text(json.dumps(seal, indent=2) + "\n")
    print(json.dumps({k:v for k,v in seal.items() if k not in ("production_before", "sha256")}), flush=True)


if __name__ == "__main__":
    main()
