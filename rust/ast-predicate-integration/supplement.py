"""Native copy/reference snapshot characterization added by ADR-022."""
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
sys.path.insert(0, str(REPO / "rust/reference"))
sys.path.insert(0, str(REPO / "rust/ast-predicate-planning"))
from ast_predicate import scenario
from corpus import Case


def workloads():
    for wrapped in (False, True):
        c = Case(f"copied-logical-reference-snapshot-{wrapped}", "copied-logical-reference-snapshot")
        c.bv("one", 1, 1).bv("zero", 0, 1)
        c.binary("t", "equal", "one", "one").binary("f", "distinct", "one", "one")
        c.expression(node="t").node("ref", "reference", expr="e")
        if wrapped:
            c.node("root", "ite", **{"if": "ref", "then": "one", "else": "zero"})
        else:
            c.add("alias", key="root", node="ref")
        c.add("duplicate", key="copy", node="root").add("unroll", key="unrolled", node="root")
        if wrapped:
            c.add("child", key="copy_ref", node="copy", index=0)
        else:
            c.add("alias", key="copy_ref", node="copy")
        c.add("expression_ast", expr="e", node="f").state("ref", "root", "copy", "unrolled", "copy_ref")
        c.add("init", node="copy_ref", parents=True).state("copy", "copy_ref")
        c.add("expression_ast", expr="e", node="t").state("ref", "root", "copy", "copy_ref")
        yield c.result()


def main():
    observations = []
    for case in workloads():
        request = json.dumps(case["request"], ensure_ascii=False, separators=(",", ":"))
        first = scenario(request)
        assert first == scenario(request), case["name"]
        actual = json.loads(first)
        states = [row["result"] for op, row in zip(case["request"]["ops"], actual) if op["op"] == "node_state"]
        assert states[0]["value"] == states[1]["value"] == "0x0"
        assert states[2]["value"] == states[4]["value"] == "0x1"
        assert states[5]["value"] == states[6]["value"] == "0x0"
        observations.append(dict(case, result=actual))
    (HERE / "supplement-observations.jsonl").write_text("".join(json.dumps(row, ensure_ascii=False, separators=(",", ":"))+"\n" for row in observations), encoding="utf-8")
    inputs = [json.dumps({"fn": "scenario", "args": [json.dumps(row["request"], ensure_ascii=False, separators=(",", ":"))]}, ensure_ascii=False)+"\n" for row in observations]
    (HERE / "supplement-inputs.jsonl").write_text("".join(inputs), encoding="utf-8")
    (HERE / "record-inputs.jsonl").write_bytes((REPO / "rust/ast-predicate-planning/inputs.jsonl").read_bytes()+"".join(inputs).encode("utf-8"))
    print(json.dumps({"native_scenarios": len(observations), "exact_runs_each": 2, "normalization": None}))


if __name__ == "__main__":
    main()
