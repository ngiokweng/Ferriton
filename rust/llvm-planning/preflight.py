"""Observe LLVM-disabled guards and dispatch using the existing enabled-SMT oracle."""

import hashlib
import json
import os
from pathlib import Path
import sys


ROOT = Path(__file__).resolve().parents[2]


def observe(triton):
    """Return native outcomes for both ARM architectures and unconfigured callers."""
    outcomes = []
    for architecture in ("ARM32", "AARCH64"):
        ctx = triton.TritonContext(getattr(triton.ARCH, architecture))
        ast = ctx.getAstContext()
        x = ast.variable(ctx.newSymbolicVariable(8, "x"))
        y = ast.variable(ctx.newSymbolicVariable(8, "y"))
        node = (x & ~y) | (~x & y)
        expression = ctx.newSymbolicExpression(node)
        calls = [
            (f"lift-{kind}-{optimize}", lambda obj=obj, optimize=optimize:
             ctx.liftToLLVM(obj, fname="probe", optimize=optimize))
            for kind, obj in (("node", node), ("expression", expression))
            for optimize in (False, True)
        ]
        calls.extend([
            ("simplify-llvm", lambda: ctx.simplify(node, llvm=True)),
            ("simplify-solver-and-llvm", lambda: ctx.simplify(node, solver=True, llvm=True)),
            ("simplify-callback-path", lambda: ctx.simplify(node)),
        ])
        unconfigured = triton.TritonContext()
        calls.extend([
            ("unconfigured-lift", lambda: unconfigured.liftToLLVM(node)),
            ("unconfigured-simplify-llvm", lambda: unconfigured.simplify(node, llvm=True)),
        ])
        for scenario, call in calls:
            try:
                result = {"result": str(call())}
            except TypeError as error:
                result = {"error_type": type(error).__name__, "error": str(error)}
            outcomes.append({"architecture": architecture, "scenario": scenario, **result})
    return outcomes


def main():
    """Write a repeatability receipt; do not claim enabled-LLVM or Rust coverage."""
    native = ROOT / "target/solver-native/triton-z3/src/libtriton/Release"
    folders = [
        native,
        ROOT / "target/solver-native/z3-4.13.3-x64-win/bin",
        ROOT / "target/solver-native/bitwuzla-shared",
        ROOT / "rust/oracle-native",
    ]
    handles = [os.add_dll_directory(str(path)) for path in folders]
    sys.path.insert(0, str(native))
    import triton

    if Path(triton.__file__).resolve().parent != native.resolve():
        raise RuntimeError("Loaded an unexpected native oracle")
    if triton.VERSION.LLVM_INTERFACE:
        raise RuntimeError("This planning witness requires the retained LLVM-disabled oracle")
    first, second = observe(triton), observe(triton)
    if first != second:
        raise RuntimeError("Native planning observations were not repeatable")
    for item in first:
        scenario = item["scenario"]
        if scenario.startswith("lift-") or scenario == "simplify-llvm":
            if "not built with LLVM" not in item.get("error", ""):
                raise RuntimeError(f"Missing feature guard: {item}")
        elif scenario.startswith("unconfigured-"):
            if "Context::checkLifting()" not in item.get("error", ""):
                raise RuntimeError(f"Missing engine precedence: {item}")
        elif "result" not in item:
            raise RuntimeError(f"Unexpected dispatch failure: {item}")
    receipt = {
        "status": "planning witness only; LLVM-enabled oracle not built; no Rust port/gate",
        "python": sys.version,
        "native_features": {name: bool(getattr(triton.VERSION, name)) for name in
                            ("LLVM_INTERFACE", "Z3_INTERFACE", "BITWUZLA_INTERFACE")},
        "oracle_sha256": {str(path.relative_to(ROOT)): hashlib.sha256(path.read_bytes()).hexdigest()
                          for path in (Path(triton.__file__), native / "triton.dll")},
        "repeatable": True,
        "cases": len(first),
        "observations": first,
    }
    Path(__file__).with_name("native-disabled-smoke.json").write_text(
        json.dumps(receipt, indent=2) + "\n", encoding="utf-8"
    )
    print(json.dumps({"cases": len(first), "repeatable": True,
                      "native_features": receipt["native_features"]}))
    for handle in handles:
        handle.close()


if __name__ == "__main__":
    main()
