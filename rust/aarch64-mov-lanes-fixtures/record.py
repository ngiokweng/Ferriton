"""Record immutable current-native MOV/ADD observations before Rust implementation."""

import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
REFERENCE = ROOT / "rust/reference/aarch64_mov_lanes.py"
SIBLING = ROOT.parent / "Triton"
SEAL = HERE / "native-recording-seal.json"


def digest(path):
    """Fingerprint original source, executable or recording bytes."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write(path, value):
    """Write a new UTF-8 JSON artifact without overwriting prior native evidence."""
    if path.exists():
        raise RuntimeError(f"Refusing to overwrite native evidence: {path}")
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def programs():
    """Derive MOV opcodes and ADD operand boundaries from the original regression."""
    moves = [
        ("MOV byte low", "017c016e", "q0", "q1"),
        ("MOV byte high", "01041f6e", "q0", "q1"),
        ("MOV half low", "0174026e", "q0", "q1"),
        ("MOV half high", "01141e6e", "q0", "q1"),
        ("MOV word lane 0", "0124046e", "q0", "q1"),
        ("MOV word lane 1", "01240c6e", "q0", "q1"),
        ("MOV word lane 2", "0124146e", "q0", "q1"),
        ("MOV word lane 3 reported", "01641c6e", "q0", "q1"),
        ("MOV double low", "0144086e", "q0", "q1"),
        ("MOV double high", "0124186e", "q0", "q1"),
        ("MOV overlapping vector", "0024146e", "q0", "q0"),
        ("MOV GPR lane insert", "011c0c4e", "x0", "q1"),
        ("MOV vector lane extract", "013c1c0e", "q0", "x1"),
        ("MOV whole vector", "011ca04e", "q0", "q1"),
    ]
    source = 0x112233445566778899aabbccddeeff00
    destination = 0xfedcba98765432100123456789abcdef
    maximum = (1 << 128) - 1
    pairs = [(source, destination), (destination, source), (0, maximum),
             (maximum, 0), (source, maximum)]
    gprs = [0xfedcba9876543210, 0x1122334400000025, 0, (1 << 64) - 1, 0x25]

    def samples(values):
        return [{"q0": str(left), "q1": str(right), "x0": str(value),
                 "x1": str((1 << 64) - 1), "x8": "85",
                 "x22": str(0x71210cd220), "pc": "4096"}
                for (left, right), value in zip(pairs, values)]

    result = [{"name": name, "code": code, "source": src, "destination": dst,
               "samples": samples(gprs)} for name, code, src, dst in moves]
    for width, suffix in ((32, "0b"), (64, "8b")):
        for option, bits, signed in (("0e", 8, False), ("2e", 16, False),
                                     ("4e", 32, False), ("8e", 8, True),
                                     ("ae", 16, True), ("ce", 32, True)):
            values = [0, 0x25, 1 << (bits - 1), (1 << bits) - 1, 0x1122334400000025]
            result.append({"name": f"ADD {width} {'signed' if signed else 'unsigned'} {bits} shift 3",
                           "code": "c8" + option + "20" + suffix,
                           "source": "x0", "destination": "x8", "samples": samples(values)})
    return result


def requests(count):
    """Cover every caller/symbol/taint combination and all source-derived value boundaries."""
    result = {}

    def add(arg):
        raw = json.dumps(arg, sort_keys=True, separators=(",", ":"))
        result[raw] = {"fn": "scenario", "args": [raw]}

    for program in range(count):
        for entry in range(6):
            for symbolic in range(4):
                for taint in range(4):
                    add(dict(program=program, entry=entry, symbolic=symbolic, taint=taint,
                             sample=(program + symbolic + taint) % 5))
            for sample in range(5):
                add(dict(program=program, entry=entry, symbolic=3, taint=0, sample=sample))
    valid = dict(program=0, entry=0, symbolic=0, taint=0, sample=0)
    for raw in ("", "null", "[]", '"text"', "true", "{}", "{", "0"):
        result[raw] = {"fn": "scenario", "args": [raw]}
    for name, limit in (("program", count), ("entry", 6), ("symbolic", 4), ("taint", 4), ("sample", 5)):
        for value in (-1, limit, True, None, 0.5, "0"):
            add(dict(valid, **{name: value}))
        add({key: value for key, value in valid.items() if key != name})
    add(dict(valid, extra=0))
    return list(result.values())


def original_tests():
    """Run all unchanged sibling regression tests under their matching original runtime."""
    test = SIBLING / "src/testers/unittests/test_aarch64_operands.py"
    run = subprocess.run([sys.executable, str(test)], capture_output=True, text=True,
                         encoding="utf-8", errors="replace", cwd=SIBLING)
    if run.returncode or "Ran 8 tests" not in run.stderr or "OK" not in run.stderr:
        raise RuntimeError(run.stdout + run.stderr)
    return {"passed": True, "tests": 8, "skipped": 0,
            "test_sha256": digest(test), "stdout": run.stdout, "stderr": run.stderr}


def main():
    """Record twice from native, or verify the existing immutable native seal."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verify", action="store_true", help="Re-run and verify existing evidence only")
    arg = parser.parse_args()
    if not Path(sys.executable).resolve().is_relative_to((SIBLING / ".venv").resolve()):
        raise RuntimeError("Use ../Triton/.venv/Scripts/python.exe for the current source oracle.")
    if arg.verify and not SEAL.exists():
        raise RuntimeError("Native recording must exist before verification.")
    if SEAL.exists():
        seal = json.loads(SEAL.read_text(encoding="utf-8"))
        for name, wanted in seal["sha256"].items():
            if digest(Path(name)) != wanted:
                raise RuntimeError(f"Native recording/source fingerprint changed: {name}")
        corpus = [json.loads(line) for line in (HERE / "native-outputs.jsonl").read_text(encoding="utf-8").split("\n") if line]
    else:
        data = programs()
        write(HERE / "programs.json", data)
        inputs = requests(len(data))
        (HERE / "inputs.jsonl").write_text("".join(json.dumps(row, separators=(",", ":")) + "\n" for row in inputs), encoding="utf-8")
        corpus = []
    spec = importlib.util.spec_from_file_location("aarch64_mov_lanes", REFERENCE)
    reference = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(reference)
    inputs = [json.loads(line) for line in (HERE / "inputs.jsonl").read_text(encoding="utf-8").split("\n") if line]
    first = [{**row, "ok": reference.scenario(*row["args"])} for row in inputs]
    repeated = [{**row, "ok": reference.scenario(*row["args"])} for row in inputs]
    if first != repeated or (corpus and corpus != first):
        raise RuntimeError("Native replay changed or was nondeterministic.")
    tests = original_tests()
    if not SEAL.exists():
        native = HERE / "native-outputs.jsonl"
        native.write_text("".join(json.dumps(row, separators=(",", ":")) + "\n" for row in first), encoding="utf-8")
        write(HERE / "original-tests.json", tests)
        import triton
        paths = [Path(__file__), REFERENCE, HERE / "programs.json", HERE / "inputs.jsonl", native,
                 HERE / "original-tests.json", Path(sys.executable), Path(triton.__file__),
                 SIBLING / "src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp",
                 SIBLING / "src/testers/unittests/test_aarch64_operands.py"]
        write(SEAL, {"cases": len(first), "repeated_exact": len(first), "original_tests": 8,
                     "oracle_module": str(Path(triton.__file__).resolve()),
                     "python": str(Path(sys.executable).resolve()),
                     "sha256": {str(path.resolve()): digest(path) for path in paths}})
    print(json.dumps({"passed": True, "cases": len(first), "repeated_exact": len(repeated),
                      "original_tests": tests["tests"], "seal": str(SEAL)}), flush=True)


if __name__ == "__main__":
    main()
