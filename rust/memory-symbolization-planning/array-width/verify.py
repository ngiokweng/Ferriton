"""Freeze native acceptance of callback-supplied non-GPR array index widths."""

import ctypes
import importlib.util
from itertools import product
import json
import os
from pathlib import Path

HERE = Path(__file__).resolve().parent
PLAN = HERE.parent


def main():
    """Check publication/counters and returned array widths over 32 repeated scenarios."""
    spec = importlib.util.spec_from_file_location("memory_array_width_planning", PLAN / "verify.py")
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    helper.preserve()
    library = PLAN / "native-build/array-width/Release/memory_array_width_oracle.dll"
    with os.add_dll_directory(str(library.parent)):
        observe = ctypes.CDLL(str(library)).observe_array_width
    observe.argtypes = (ctypes.c_uint,) * 5
    observe.restype = ctypes.c_char_p
    observations, assertions = [], 0

    def check(value, request, rows):
        nonlocal assertions
        assertions += 1
        assert value, (request, rows)

    for args in product(range(2), repeat=5):
        arch, target, width, optimized, address = args
        actual = observe(*args).decode("utf-8")
        rows = json.loads(actual)
        request = dict(zip(("arch", "target", "width", "optimized", "address"), args))

        def one(label):
            values = [row for row in rows if row[0] == label]
            check(len(values) == 1, request, rows)
            return values[0]

        check(not any(row[0] in ("error", "fixture-error") for row in rows), request, rows)
        size, origin = (1, 2)[target], ((1 << 64) - 2 if address else 0x1000)
        value = 0x30 if target == 0 else 0x3130
        check(one("result")[1:] == [0, 0, origin, size * 8, "outer 雪", value], request, rows)
        check(one("next-ids") == ["next-ids", size + 1, 1], request, rows)
        check(one("after")[1:] == [value, list(range(size + 1)), [0],
                                    sorted((origin + i) % (1 << 64) for i in range(size))], request, rows)
        check(one("array-index-width") == ["array-index-width", 16 if width else 8], request, rows)
        # The direct operation succeeds; a later memory read constructs a GPR-width
        # select index and fails against the callback-supplied array sort.
        for label in ("project-old", "project-live"):
            check(one(label) == [label, "SelectNode::init(): Size of indexing must be equal."], request, rows)
        for _ in range(10):
            check(observe(*args).decode("utf-8") == actual, request, rows)
        observations.append({"request": request, "ok": actual})
    helper.freeze("array-width/observations.jsonl", observations, lines=True)
    result = {"scenarios": len(observations), "runs_per_scenario": 10,
              "determinism_comparisons": len(observations) * 10,
              "explicit_assertions_including_determinism": assertions,
              "observer_dll_sha256": helper.digest(library),
              "sources_sha256": {name: helper.digest(HERE / name) for name in
                                  ("build.py", "verify.py", "native/observe.cpp", "native/CMakeLists.txt")},
              "frozen_fixture_sha256": helper.digest(PLAN / "native/observe.cpp"),
              "boundary": "Only explicit checks are independently derived; other rows remain native regression evidence. No additional Rust unit or Rust gate is claimed."}
    helper.freeze("array-width/results.json", result)
    print(json.dumps(result, indent=2), flush=True)


if __name__ == "__main__":
    main()
