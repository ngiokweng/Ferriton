"""Diagnose residual caller costs without changing sources, recordings or final timings."""

from collections import defaultdict
import importlib
import importlib.machinery
import importlib.util
import json
import os
from pathlib import Path
import statistics
import sys
import time

from performance import ROOT, AUDIT, digest, llvm_runtime


def extension(name):
    path = ROOT / "target/release" / ("ferriton_" + name + ".dll")
    loader = importlib.machinery.ExtensionFileLoader("_native", str(path))
    specification = importlib.util.spec_from_loader("_native", loader)
    module = importlib.util.module_from_spec(specification)
    loader.exec_module(module)
    return module.scenario, path


def main():
    output = AUDIT / "performance-diagnostics.json"
    if output.exists():
        raise RuntimeError("Diagnostic evidence already exists")
    folders = [ROOT / "target/solver-native/z3-4.13.3-x64-win/bin",
               ROOT / "target/solver-native/bitwuzla-shared",
               ROOT / "target/migration-audit-r11-r13/native/triton-baseline/src/libtriton/Release"]
    if llvm_runtime():
        folders.append(llvm_runtime())
    handles = [os.add_dll_directory(str(folder)) for folder in folders]
    sys.path[:0] = [str(folders[2]), str(ROOT / "rust/reference"), str(AUDIT / "environment")]
    from ast_runtime import load
    receipt = {"passed": True, "scope": "supplemental-per-input-diagnostics",
               "repeats": 3, "bridge_included": True,
               "final_validation_sha256": digest(AUDIT / "performance-validation.json"),
               "modules": {}}
    for name in ("libc_stubs_execution", "ast_lowlevel"):
        functions = {"native": importlib.import_module(name).scenario if name.startswith("libc") else load("lowlevel")}
        functions["rust"], artifact = extension(name)
        corpus = ROOT / "rust" / (name.replace("_", "-") + "-unit/cases.jsonl")
        rows = []
        for index, line in enumerate(corpus.read_text(encoding="utf-8").splitlines()):
            case = json.loads(line)
            try:
                request = json.loads(case["args"][0])
                expected = json.loads(case["ok"])
            except (ValueError, TypeError, KeyError):
                continue
            if not isinstance(request, dict):
                continue
            if name.startswith("libc") and ("calls" not in request or not isinstance(expected, dict)):
                continue
            if name == "ast_lowlevel" and set(request) != {"case", "value", "width", "other"}:
                continue
            rows.append((index, case, request, expected))
        # Exact observations remain mandatory in this supplementary subset.
        for side, function in functions.items():
            for index, case, _, _ in rows:
                if function(*case["args"]) != case["ok"]:
                    raise RuntimeError(f"{name}/{side} differs at case {index}")
        samples = {index: {side: [] for side in functions} for index, *_ in rows}
        for repeat in range(3):
            for index, case, _, _ in rows:
                for side in (("native", "rust") if repeat % 2 == 0 else ("rust", "native")):
                    begin = time.perf_counter_ns()
                    functions[side](*case["args"])
                    samples[index][side].append(time.perf_counter_ns() - begin)
        by_group = defaultdict(list)
        inputs = []
        for index, case, request, expected in rows:
            if name.startswith("libc"):
                group = "+".join(call["name"] for call in request["calls"])
                steps = sum(call["steps"] for call in expected["calls"])
                detail = {"guest_steps": steps, "reasons": [call["reason"] for call in expected["calls"]],
                          "symbolic": any(call["symbolic"] for call in request["calls"])}
            else:
                group = "case-" + str(request["case"])
                detail = {"request": request}
            medians = {side: statistics.median(values) for side, values in samples[index].items()}
            item = {"case_index": index, "group": group, "samples_ns": samples[index],
                    "median_ns": medians, "native_over_rust": medians["native"] / medians["rust"], **detail}
            inputs.append(item)
            by_group[group].append(item)
        total_rust = sum(item["median_ns"]["rust"] for item in inputs)
        groups = []
        for group, items in by_group.items():
            totals = {side: sum(item["median_ns"][side] for item in items) for side in functions}
            groups.append({"group": group, "cases": len(items),
                           "case_indices": [item["case_index"] for item in items],
                           "total_median_ns": totals, "native_over_rust": totals["native"] / totals["rust"],
                           "share_of_rust_time": totals["rust"] / total_rust,
                           "guest_steps": sum(item.get("guest_steps", 0) for item in items),
                           "symbolic_cases": sum(item.get("symbolic", False) for item in items)})
        groups.sort(key=lambda item: item["total_median_ns"]["rust"], reverse=True)
        receipt["modules"][name] = {"cases": len(inputs), "groups": groups, "inputs": inputs,
                                    "recording_sha256": digest(corpus), "artifact_sha256": digest(artifact)}
        print(name, [(item["group"], round(item["share_of_rust_time"] * 100, 2)) for item in groups[:8]], flush=True)
    output.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    del handles


if __name__ == "__main__":
    main()
