"""Freeze additional aligned-filtering and actual LEA-refresh evidence."""

import ctypes
import importlib.util
from itertools import product
import json
import os
from pathlib import Path

HERE = Path(__file__).resolve().parent
PLAN = HERE.parent


def load(name, path):
    """Load a planning helper without modifying frozen files."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def main():
    """Repeat supplemental native rows and seal their independently checked fields."""
    helper = load("memory_planning_extras", PLAN / "verify.py")
    helper.preserve()
    corpus = load("memory_corpus_extras", PLAN / "corpus.py")
    library = PLAN / "native-build/extras/Release/memory_supplement_oracle.dll"
    with os.add_dll_directory(str(library.parent)):
        observe = ctypes.CDLL(str(library)).observe_memory_supplement
    observe.argtypes = (ctypes.c_uint,) * 7
    observe.restype = ctypes.c_char_p
    observations, assertions = [], 0

    def check(value, request, rows):
        nonlocal assertions
        assertions += 1
        assert value, (request, rows)

    for arch, target, family, storage, optimized, pre, address in product(
        range(2), range(2), range(2), range(4), range(2), range(2), range(2)
    ):
        args = (arch, target, family, storage, optimized, pre, address)
        actual = observe(*args).decode("utf-8")
        rows = json.loads(actual)
        request = dict(zip(("arch", "target", "family", "storage", "optimized", "prepopulate", "address"), args))

        def one(label):
            values = [row for row in rows if row[0] == label]
            check(len(values) == 1, request, rows)
            return values[0]

        check(not any(row[0] == "fixture-error" for row in rows), request, rows)
        size, origin = (1, 2)[target], ((1 << 64) - 2 if address else 0x1000)
        if family == 0:
            domain = dict(arch=corpus.ARCHES[arch], target=corpus.TARGETS[target], mode="replace",
                          storage=corpus.STORAGE[storage], optimized=optimized, prepopulate=pre, address=address)
            assertions += corpus.validate(domain, rows)
            if storage == 1:
                initial = 0x30 if target == 0 else 0x3130
                check(one("project-old")[1:4] == [size * 8, initial, True], request, rows)
                check(one("result")[6] == initial, request, rows)
        else:
            captured = 0x70 if target == 0 else 0x7170
            check(one("live-memory") == ["live-memory", 0x4000, size], request, rows)
            check(one("result")[1:] == [pre, 0, origin, size * 8, "outer 雪", captured], request, rows)
            check(one("write")[3:] == [origin, size, captured], request, rows)
            check(one("after")[1] == captured, request, rows)
            check(one("after")[4] == sorted((origin + i) % (1 << 64) for i in range(size)), request, rows)
            # A live operand origin differs from the old-address cache key in aligned mode.
            check(one("project-old")[1:4] == [size * 8, captured, True], request, rows)
            check(one("project-live")[1] == size * 8, request, rows)
        check(one("supplement") == ["supplement", family, 0x4000 if family else origin,
                                      0x4000 if family else 0, (64 if arch else 32) if family else 0], request, rows)
        for _ in range(10):
            check(observe(*args).decode("utf-8") == actual, request, rows)
        observations.append({"request": request, "ok": actual})
    helper.freeze("extras/observations.jsonl", observations, lines=True)
    result = {"scenarios": len(observations), "runs_per_scenario": 10,
              "determinism_comparisons": len(observations) * 10,
              "explicit_assertions_including_determinism": assertions,
              "observer_dll_sha256": helper.digest(library),
              "sources_sha256": {name: helper.digest(HERE / name) for name in
                                  ("build.py", "verify.py", "native/observe.cpp", "native/CMakeLists.txt")},
              "frozen_fixture_sha256": helper.digest(PLAN / "native/observe.cpp"),
              "boundary": "Only explicit checks are independently derived; other rows remain native regression evidence. This is supplemental native evidence, not an additional Rust unit or a Rust gate."}
    helper.freeze("extras/results.json", result)
    print(json.dumps(result, indent=2), flush=True)


if __name__ == "__main__":
    main()
