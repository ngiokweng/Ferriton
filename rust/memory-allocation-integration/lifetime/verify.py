"""Freeze finite native lifetime witnesses with independently derived complete row expectations."""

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


def freeze(name, value):
    """Write new evidence once and reject a changed value on subsequent runs."""
    data = (json.dumps(value, indent=2) + "\n").encode("utf-8")
    path = HERE / name
    if path.exists():
        assert path.read_bytes() == data, f"Frozen lifetime evidence changed: {name}"
    else:
        path.write_bytes(data)


def expected(arch, mode, optimized):
    """Derive all finite rows from the chosen graph, native local scopes and callback stages."""
    bv, extract, concat, variable, store = 139, 173, 151, 241, 269
    if mode == 0:
        rows = [["start", True, False, 0x702]]
        if optimized:
            rows += [["root", 1, bv, 8, 7, True, False],
                     ["root", 2, variable, 8, 2, True, False]]
        else:
            rows += [["root", 1, extract, 8, 7, True, False],
                     ["child", 1, concat, 16, 0x702, True, False],
                     ["child", 1, bv, 8, 7, True, False],
                     ["child", 1, variable, 8, 2, True, False],
                     ["root", 2, extract, 8, 2, True, False]]
        alive = bool(optimized)
        rows += [["mutated", alive, False, 0x705],
                 ["read", alive, False, 0x705],
                 ["write", alive, False, 0x705, 0x705],
                 ["root", 3, concat, 16, 0x705, alive, False],
                 ["child", 3, bv, 8, 7, alive, False],
                 ["child", 3, bv, 8, 5, alive, False],
                 ["done", 2, False, False, 0x705, 0x705, 3],
                 ["attached", 0, 0, 0x1001, 1, bv if optimized else extract, 8, 7],
                 ["attached", 1, 0, 0x1000, 1, bv, 8, 2],
                 ["attached", 2, 0, 0x1000, 2, concat, 16, 0x705]]
        return rows
    width = 64 if arch else 32
    return [["start", True, True, 0x702],
            ["root", 1, store, 0, 7, True, True],
            ["cleared", True, True, 0x702],
            ["child", 1, bv, width, 9, True, True],
            ["child", 1, bv, 8, 3, True, True],
            ["root", 2, store, 0, 2, False, False],
            ["child", 2, bv, width, 0x1000, False, False],
            ["child", 2, extract, 8, 2, False, False],
            ["child", 2, bv, 16, 0x702, False, False],
            ["read", False, False, 0x702],
            ["write", False, False, 0x702, 0x702],
            ["root", 3, bv, 16, 0x702, False, False],
            ["done", 5, False, False, 0x702, 0x702, 3],
            ["attached", 3, 0, 0x1001, 1, store, 0, 3],
            ["attached", 4, 0, 0x1000, 1, store, 0, 2],
            ["attached", 5, 0, 0x1000, 2, bv, 16, 0x702]]


def preserve():
    """Check the pinned checkout, researched source fingerprints and retained DLL identities."""
    assert sys.version.split()[0] == "3.14.6", "Use the retained isolated Python 3.14.6 runtime."
    commit = subprocess.check_output(["git", "-C", str(SOURCE), "rev-parse", "HEAD"], text=True).strip()
    assert commit == PIN
    assert not subprocess.check_output(["git", "-C", str(SOURCE), "status", "--porcelain=v1", "-uno"], text=True)
    inventory = json.loads((ROOT / "rust/memory-allocation-planning/source-inventory.json").read_text(encoding="utf-8"))
    lock = json.loads((ROOT / "rust/source-lock.json").read_text(encoding="utf-8-sig"))
    sources = lock | inventory["sources"]
    for name, wanted in sources.items():
        assert digest(SOURCE / name) == wanted, f"Pinned source changed: {name}"
    release = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release"
    for name, key in (("triton.dll", "native_dll_sha256"), ("capstone.dll", "capstone_dll_sha256")):
        assert digest(release / name) == inventory[key]
        assert digest(HERE / "native-build/Release" / name) == inventory[key]
    return {"commit": commit, "source_lock_entries": len(lock), "researched_sources": len(inventory["sources"]),
            "sources": sources, "native_dll_sha256": inventory["native_dll_sha256"],
            "capstone_dll_sha256": inventory["capstone_dll_sha256"]}


def main():
    """Run all 16 scenarios eleven times, asserting every row and freezing exact evidence."""
    provenance = preserve()
    release = HERE / "native-build/Release"
    with os.add_dll_directory(str(release)):
        observe = ctypes.CDLL(str(release / "memory_allocation_lifetime.dll")).observe_memory_lifetime
    observe.argtypes = (ctypes.c_uint,) * 4
    observe.restype = ctypes.c_char_p
    observations = []
    assertions = scalars = 0
    for arch, mode, optimized, wrapper in itertools.product(range(2), repeat=4):
        wanted = expected(arch, mode, optimized)
        request = {"arch": "aarch64" if arch else "arm32", "mode": "array_cell" if mode else "extracted_tmp",
                   "optimized": optimized, "operation": "wrapper" if wrapper else "direct"}
        baseline = None
        for attempt in range(RUNS + 1):
            actual = json.loads(observe(arch, mode, optimized, wrapper).decode("utf-8"))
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
    freeze("observations.json", observations)
    provenance.update({"observer_sha256": digest(release / "memory_allocation_lifetime.dll"),
                       "verification_sources": {name: digest(HERE / name) for name in
                                                ("native/observe.cpp", "native/CMakeLists.txt", "build.py", "verify.py", "CONTRACT.md")}})
    freeze("provenance.json", provenance)
    result = {"passed": True, "scenarios": len(observations), "baseline_native_calls": len(observations),
              "deterministic_comparisons": len(observations) * RUNS,
              "runs_per_scenario": RUNS, "independently_derived_complete_row_assertions_per_pass": assertions,
              "independently_derived_scalar_fields_per_pass": scalars,
              "observations_sha256": digest(HERE / "observations.json"),
              "provenance_sha256": digest(HERE / "provenance.json"),
              "boundary": "Finite exact-row native witnesses; no new bridge cases or application-equivalence claim. The array-cell test bounds lifetime during replacement-child callbacks and before the next allocation, without observing the callback-free gap between allocator return and block exit."}
    freeze("results.json", result)
    print(json.dumps(result, indent=2), flush=True)


if __name__ == "__main__":
    main()
