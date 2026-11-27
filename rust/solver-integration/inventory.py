"""Seal source contracts and describe the unchanged recorded Solver scenarios."""

from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

ROOT=Path(__file__).resolve().parents[2]
AUDIT=Path(__file__).resolve().parent
NATIVE=ROOT / "rust/oracle-native/triton-pinned"
FIXTURES=ROOT / "rust/solver-fixtures"


def main():
    """Write a scenario inventory, not an assertion of exhaustive source-line coverage."""
    source=NATIVE / "src/libtriton"
    files=[source / name for name in (
        "engines/solver/solverEngine.cpp","engines/solver/solverModel.cpp",
        "engines/solver/z3/z3Solver.cpp","engines/solver/bitwuzla/bitwuzlaSolver.cpp",
        "ast/z3/tritonToZ3.cpp","ast/z3/z3ToTriton.cpp","ast/bitwuzla/tritonToBitwuzla.cpp",
        "includes/triton/solverEngine.hpp","includes/triton/solverInterface.hpp",
        "includes/triton/solverModel.hpp","includes/triton/solverEnums.hpp","context/context.cpp")]
    files += [NATIVE / "src/testers/unittests/test_solver.py",ROOT / "rust/reference/solver.py",Path(__file__)]
    for folder in (ROOT / "rust/solver-core",ROOT / "rust/arm-context-core"):
        files+=list(folder.rglob("*.rs"))
    files += list((FIXTURES / "native").glob("*"))
    files += [FIXTURES / name for name in ("caught-raise-tool.patch","trace_errors.py","test_trace_errors.py")]
    counts,operations,errors=Counter(),Counter(),Counter()
    def visit(value):
        if not isinstance(value,list) or not value: return
        operations[str(value[0])]+=1
        for child in value[1:]: visit(child)
    cases=[json.loads(line) for line in (ROOT / "rust/solver-unit/cases.jsonl").read_text(encoding="utf-8").split("\n") if line]
    for case in cases:
        try:
            request=json.loads(case["args"][0])
            if isinstance(request,dict) and "backend" in request:
                counts[(request["backend"],request["op"])]+=1
                visit(request["expr"])
            result=json.loads(case["ok"])
            if isinstance(result,dict) and "error" in result: errors[result["error"]]+=1
        except (ValueError,KeyError,TypeError): continue
    probe=subprocess.check_output([sys.executable,str(FIXTURES / "test_trace_errors.py")],text=True).strip()
    assert probe=="4 caught-raise coverage checks passed"
    digest=lambda path:hashlib.sha256(path.read_bytes()).hexdigest()
    receipt=dict(passed=True,source_revision=subprocess.check_output(["git","-C",str(NATIVE),"rev-parse","HEAD"],text=True).strip(),
                 source_sha256={p.relative_to(ROOT).as_posix():digest(p) for p in files},cases=len(cases),
                 backend_operations={"/".join(k):v for k,v in sorted(counts.items())},dsl_operations=dict(sorted(operations.items())),
                 observed_errors=dict(sorted(errors.items())),caught_raise_probe_tests=probe,
                 tool_executable_sha256=digest(ROOT / "target/solver-tool/debug/rust-anything.exe"),
                 exhaustive_source_line_coverage_claimed=False)
    (AUDIT / "coverage.json").write_text(json.dumps(receipt,indent=2)+"\n",encoding="utf-8")
    print(f"Sealed {len(files)} source inputs and inventoried {len(cases)} recorded cases")


if __name__=="__main__": main()
