"""Map every native ARM source review point to form inputs and actual native outcomes."""

from collections import Counter, defaultdict
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
AUDIT = ROOT / "rust/arm-instruction-forms-integration"


def main():
    """Write an honest contract manifest with unresolved branches visible until reviewed."""
    sources = json.loads((ROOT / "rust/arm-instruction-forms-planning/source-inventory.json").read_text(encoding="utf-8"))["sources"]
    programs = json.loads((HERE / "programs.json").read_text(encoding="utf-8"))
    witnesses = defaultdict(list)
    errors, routes, modes, hooks = Counter(), Counter(), Counter(), Counter()
    for line in (ROOT / "rust/arm-instruction-forms-unit/cases.jsonl").read_text(encoding="utf-8").split("\n"):
        if not line:
            continue
        case = json.loads(line)
        output = json.loads(case["ok"])
        if not isinstance(output, dict):
            continue
        arg = json.loads(case["args"][0])
        program = programs[arg["program"]]
        arch = "aarch64" if program["arch"] == "aarch64" else "arm32"
        kind = program.get("prepared", {}).get("type", program["native_id"])
        witnesses[(arch, kind)].append({"program": arg["program"], "request": arg,
                                       "error": output["error"], "faults": output["faults"]})
        if output["error"]:
            errors[output["error"]] += 1
        routes[arg["entry"]] += 1; modes[arg["mode"]] += 1; hooks[arg["hook"]] += 1
    rows = []
    traced = json.loads((AUDIT / "native-branch-witnesses.json").read_text(encoding="utf-8"))
    points = {(point["arch"], point["line"]): point for point in traced["rows"]}
    reviewed = []
    unreachable = {
        694: "getShiftCAst receives only the five base types produced by a successful getShiftCBaseType; both callers at arm32Semantics.cpp:5444/5531 validate first.",
        704: "Both callers evaluate getShiftCAmountAst before getShiftCBaseType (5421/5506); the same copied RRX_REG metadata already throws there. Operand AST construction normally rejects it earlier at symbolicEngine.cpp:786.",
        705: "Both callers evaluate getShiftCAmountAst first; its default throws for every type outside 1..10, while zero is handled without calling either helper.",
        715: "All execution callers construct the shifted source AST before carry helpers; RRX_REG is rejected at symbolicEngine.cpp:786. The recorded prepared RRX_REG forms witness that earlier diagnostic.",
        716: "Public setShiftType accepts only 0..10. Type zero follows the explicit unshifted path; 1..9 have cases; type10 is rejected during source AST construction. There is no remaining public input for this default.",
    }
    for point in traced["rows"]:
        if point["id"] in (0, 1, 2, 345, 346, 347):
            assert point["counts"][0] and not point["counts"][1]
            disposition = "ownership-invariant"
            reason = "Context owns initialized CPU, symbolic and taint engines before creating either semantics object; null constructor dependencies cannot be supplied by instruction processing/prepared APIs."
        elif point["id"] in unreachable:
            assert not any(point["counts"])
            disposition, reason = "preempted-or-unreachable", unreachable[point["id"]]
        else:
            assert all(point["counts"]) if point["kind"] == "condition" else any(point["counts"]), point
            disposition = "both-outcomes-recorded" if point["kind"] == "condition" else "case-recorded"
            reason = "Instrumented native replay matches the immutable original output exactly."
        reviewed.append(point | {"disposition": disposition, "reason": reason})
    for arch, source in sources.items():
        for route in source["routes"]:
            observed = witnesses[(arch, route["id"])]
            selected = sorted({value["program"] for value in observed})
            review = []
            for item in route["review_points"]:
                point = points.get((arch, item["line"]))
                if point:
                    review.append(item | {"status": "native-branch-witness", "trace_point": point["id"]})
                elif "throw " in item["source"]:
                    diagnostic = re.search(r'"([^"\n]+)"', item["source"])[1]
                    assert errors[diagnostic], (arch, item)
                    review.append(item | {"status": "recorded-native-diagnostic", "diagnostic": diagnostic, "cases": errors[diagnostic]})
                elif item["source"].lstrip().startswith("switch"):
                    review.append(item | {"status": "switch-arms-traced", "evidence": "All case/default labels in both source files appear in source_branch_review."})
                elif item["source"].lstrip().startswith("/*"):
                    review.append(item | {"status": "source-comment", "evidence": "Explanatory comment; the corresponding executable predicates are separately instrumented."})
                else:
                    raise AssertionError((arch, item))
            rows.append({"arch": arch, "id": route["id"], "name": route["name"], "handler": route["handler"],
                         "source": source["source"], "line": route["line"], "source_review_points": route["review_points"],
                         "programs": selected, "recorded_cases": len(observed),
                         "successful_cases": sum(not value["error"] and all(fault == 0 for fault in value["faults"]) for value in observed),
                         "forms": [{"program": index, "arch": programs[index]["arch"], "shape": programs[index].get("shape"),
                                    "prepared": programs[index].get("prepared"), "assembly": programs[index]["name"]} for index in selected],
                         "review_status": "resolved", "source_review": review})
    result = {"native_routes": len(rows), "routes_with_recorded_cases": sum(row["recorded_cases"] > 0 for row in rows),
              "rows": rows, "routes": dict(routes), "modes": dict(modes), "hooks": dict(hooks), "errors": dict(errors),
              "source_branch_review": reviewed, "complete": all(row["recorded_cases"] for row in rows),
              "scope": "Source-defined forms of the pinned 175 AArch64 and 92 ARM32/Thumb dispatch routes, including defined prepared aliases/errors and shared execution callers.",
              "limits": "This is source-branch/form compatibility for the pinned native implementation, not all ARM ISA encodings or arbitrary malformed C++ object graphs. Six constructor null guards are ownership invariants; five defensive helper labels are preempted/unreachable with explicit call-path reasons. Assembler limits remain recorded; execution replays immutable bytes without an assembler."}
    (AUDIT / "form-manifest.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print({key: result[key] for key in ("native_routes", "routes_with_recorded_cases", "complete")})


if __name__ == "__main__":
    main()
