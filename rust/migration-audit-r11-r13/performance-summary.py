"""Aggregate final release caller evidence, preserving any remaining slower rows."""

import argparse
import hashlib
import json
from pathlib import Path

from performance import MODULES


HERE = Path(__file__).resolve().parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--label", default="final")
    args = parser.parse_args()
    if not args.label or any(c not in "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_" for c in args.label):
        parser.error("Use a label containing only letters, numbers, underscores or hyphens")
    suffix = "" if args.label == "final" else "-" + args.label
    acceptance_path = HERE / ("performance-validation" + suffix + ".json")
    report_path = HERE / ("PERFORMANCE" + suffix + ".md")
    if acceptance_path.exists() or report_path.exists():
        parser.error("Existing aggregate evidence is retained; choose a new --label")
    rows = []
    sources = {}
    source_pins = {}
    artifact_pins = {}
    corpus_counts = {}
    comparisons = 0
    for module in MODULES:
        path = HERE / ("performance-" + args.label + "-" + module + "-release.json")
        result = json.loads(path.read_text(encoding="utf-8"))
        if not result["passed"] or result["profile"] != "release" or result["label"] != args.label:
            raise RuntimeError("The final release measurement did not pass: " + str(path))
        if any(item["mismatches"] for item in result["comparison"].values()):
            raise RuntimeError("Exact corpus replay failed: " + module)
        comparisons += result["recorded_cases"]
        corpus_counts[module] = {"cases": result["recorded_cases"],
                                 "native_matches": result["comparison"]["native"]["matches"],
                                 "rust_matches": result["comparison"]["rust"]["matches"]}
        sources[path.name] = hashlib.sha256(path.read_bytes()).hexdigest()
        for pins, key in ((source_pins, "sources_sha256"), (artifact_pins, "binaries_sha256")):
            for filename, expected in result[key].items():
                if filename in pins and pins[filename] != expected:
                    raise RuntimeError("Final measurements used different versions: " + filename)
                pins[filename] = expected
        for group in result["groups"]:
            rows.append({"module": module, "group": group["name"],
                         "cases": len(group["case_indices"]),
                         "native_ms": group["median_ns_per_case"]["native"] / 1e6,
                         "rust_ms": group["median_ns_per_case"]["rust"] / 1e6,
                         "speedup": group["native_over_rust"], "verdict": group["verdict"]})
    slower = [row for row in rows if row["speedup"] < 1]
    receipt = {"passed": True, "label": args.label, "scope": "exact-corpus-replay-and-release-measurement",
               "all_workloads_at_least_native_speed": not slower,
               "recorded_adapter_cases": comparisons, "native_and_rust_exact_replays": comparisons * 2,
               "bridge_included": True, "rows": rows, "remaining_slower_workloads": slower,
               "residual_slowdowns": slower, "corpora": corpus_counts,
               "source_sha256": source_pins, "artifact_sha256": artifact_pins,
               "evidence_sha256": sources,
               "acceptance": "measured-faster" if not slower else "slower-workloads-require-optimization-or-user-acceptance"}
    acceptance_path.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    lines = ["# R12 release caller measurements", "",
             "The original JSON/Python bridges are included. Every complete corpus is replayed "
             "against its retained expected results on both sides before timing. The separate "
             "direct Rust SDK measurement excludes this bridge and is not substituted for these rows.", "",
             "| Workload | Cases | Native ms/case | Rust ms/case | Native/Rust |",
             "| --- | ---: | ---: | ---: | ---: |"]
    for row in rows:
        lines.append(f"| {row['module']} / {row['group']} | {row['cases']} | "
                     f"{row['native_ms']:.6f} | {row['rust_ms']:.6f} | {row['speedup']:.3f}x |")
    lines += ["", f"Recorded adapter cases: {comparisons:,}; native/Rust exact replays: {comparisons * 2:,}.", "",
              "Verdict: " + ("all measured workloads are faster." if not slower else
                              "slower workloads remain; no user acceptance is assumed."), ""]
    report_path.write_text("\n".join(lines), encoding="utf-8")
    print(json.dumps({"cases": comparisons, "remaining_slower_workloads": len(slower)}))


if __name__ == "__main__":
    main()
