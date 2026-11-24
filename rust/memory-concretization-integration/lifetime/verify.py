"""Freeze finite concretization lifetime witnesses against independently derived complete rows."""

import ctypes
from hashlib import sha256
import itertools
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
SOURCE = ROOT / "rust/oracle-native/triton-pinned"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
RUNS = 10


def digest(path):
    """Return the exact byte SHA-256 for path."""
    return sha256(path.read_bytes()).hexdigest()


def freeze_bytes(name, value):
    """Write new bytes once and reject changed frozen evidence on subsequent runs."""
    path = HERE / name
    if path.exists():
        assert path.read_bytes() == value, f"Frozen lifetime evidence changed: {name}"
    else:
        path.write_bytes(value)


def freeze(name, value):
    """Freeze a JSON value using stable human-readable output."""
    freeze_bytes(name, (json.dumps(value, indent=2) + "\n").encode("utf-8"))


def expected(arch, mode, optimized, count, operation):
    """Derive all rows from native local scopes, disjoint replacement and retained chain control."""
    del optimized
    width = 64 if arch else 32
    size = count + 1
    before = [True, True, True, mode != 0]
    after = [mode == 2, mode == 2, False, False]
    physical = [5, 9] if operation else [2, 7]
    rows = [["start", *before], ["read", 0x1000, *before],
            ["root", 1, 269, 0, physical[0], *before]]
    if mode == 0:
        rows.append(["cleared", True, True, False, False])
    child_state = [True, True, mode != 0, mode != 0]
    rows += [["child", 1, 139, width, 0x1000 if mode == 2 else 9, *child_state],
             ["child", 1, 139, 8, physical[0] if mode == 2 else 3, *child_state]]
    if size == 2:
        rows += [["read", 0x1001, *after],
                 ["root", 2, 269, 0, physical[1], *after],
                 ["child", 2, 139, width, 0x1001, *after],
                 ["child", 2, 139, 8, physical[1], *after]]
    rows += [["returned", *after], ["array", 2 + size, 3 + size, 269, 0x1000 + size - 1, 1]]
    for i in range(size):
        selected = physical[i] if mode == 2 or i > 0 else 0
        rows.append(["byte", i, physical[i], selected, False])
    return rows


def preserve():
    """Check pinned sources, the retained isolated runtime and dependency DLL identities."""
    assert sys.version.split()[0] == "3.14.6", "Use retained isolated Python 3.14.6."
    commit = subprocess.check_output(["git", "-C", str(SOURCE), "rev-parse", "HEAD"], text=True).strip()
    assert commit == PIN
    assert not subprocess.check_output(["git", "-C", str(SOURCE), "status", "--porcelain=v1", "-uno"], text=True)
    inventory = json.loads((ROOT / "rust/memory-concretization-planning/source-inventory.json").read_text(encoding="utf-8"))
    lock = json.loads((ROOT / "rust/source-lock.json").read_text(encoding="utf-8-sig"))
    sources = lock | inventory["sources"]
    for name, wanted in sources.items():
        assert digest(SOURCE / name) == wanted, name
    release = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release"
    for name, key in (("triton.dll", "native_dll_sha256"), ("capstone.dll", "capstone_dll_sha256")):
        assert digest(release / name) == inventory[key]
        assert digest(HERE / "native-build/Release" / name) == inventory[key]
    return {"commit": commit, "source_lock_entries": len(lock), "researched_sources": len(inventory["sources"]),
            "sources": sources, "native_dll_sha256": inventory["native_dll_sha256"],
            "capstone_dll_sha256": inventory["capstone_dll_sha256"]}


def main():
    """Check every native row, repeat 48 scenarios ten times and freeze reusable observations."""
    provenance = preserve()
    release = HERE / "native-build/Release"
    with os.add_dll_directory(str(release)):
        observe = ctypes.CDLL(str(release / "memory_concretization_lifetime.dll")).observe_concretization_lifetime
    observe.argtypes = (ctypes.c_uint,) * 5
    observe.restype = ctypes.c_char_p
    observations, rust = [], []
    assertions = scalars = 0
    for arch, mode, optimized, count, operation in itertools.product(range(2), range(3), range(2), range(2), range(2)):
        wanted = expected(arch, mode, optimized, count, operation)
        request = {"arch": "aarch64" if arch else "arm32", "mode": ("captured_cell", "byte_owner", "reachable_chain")[mode],
                   "optimized": optimized, "size": count + 1, "operation": "write_area" if operation else "direct"}
        baseline = None
        for attempt in range(RUNS + 1):
            actual = json.loads(observe(arch, mode, optimized, count, operation).decode("utf-8"))
            assert len(actual) == len(wanted), (request, attempt, actual, wanted)
            for index, (row, expected_row) in enumerate(zip(actual, wanted)):
                assert row == expected_row, (request, attempt, index, row, expected_row)
            if baseline is None:
                baseline = actual
                assertions += len(wanted)
                scalars += sum(len(row) for row in wanted)
            else:
                assert actual == baseline, (request, attempt)
        observations.append({"request": request, "rows": baseline})
        compact = json.dumps(baseline, separators=(",", ":"))
        rust.append(f'    (({arch}, {mode}, {optimized}, {count}, {operation}), r#"{compact}"#),\n')
    freeze("observations.json", observations)
    freeze_bytes("observations.inc", ("&[\n" + "".join(rust) + "]\n").encode("utf-8"))
    provenance.update({"observer_sha256": digest(release / "memory_concretization_lifetime.dll"),
                       "verification_sources": {name: digest(HERE / name) for name in
                                                ("native/observe.cpp", "native/CMakeLists.txt", "build.py", "verify.py", "CONTRACT.md")}})
    freeze("provenance.json", provenance)
    result = {"passed": True, "scenarios": len(observations), "baseline_native_calls": len(observations),
              "deterministic_comparisons": len(observations) * RUNS, "runs_per_scenario": RUNS,
              "independently_derived_complete_row_assertions_per_pass": assertions,
              "independently_derived_scalar_fields_per_pass": scalars,
              "observations_sha256": digest(HERE / "observations.json"),
              "rust_observations_sha256": digest(HERE / "observations.inc"),
              "provenance_sha256": digest(HERE / "provenance.json"),
              "boundary": "Finite callback, next-byte and return lifetime witnesses; no distinction between equivalent owners in callback-free gaps or complete API/application equivalence."}
    freeze("results.json", result)
    print(json.dumps(result, indent=2), flush=True)


if __name__ == "__main__":
    main()
