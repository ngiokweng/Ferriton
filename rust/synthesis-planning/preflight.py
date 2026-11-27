"""Probe pinned native Synthesis behavior before proposing its Rust module port."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[2]
PIN = ROOT / "rust/oracle-native/triton-pinned"


def load_native(enabled):
    """Load one isolated oracle and return its module and retained DLL handles."""
    if enabled:
        folders = [
            ROOT / "target/solver-native/triton-z3/src/libtriton/Release",
            ROOT / "target/solver-native/z3-4.13.3-x64-win/bin",
            ROOT / "target/solver-native/bitwuzla-shared",
            ROOT / "rust/oracle-native",
        ]
    else:
        folders = [ROOT / "rust/oracle-native"]
    handles = [os.add_dll_directory(str(path)) for path in folders]
    sys.path.insert(0, str(folders[0]))
    import triton

    if Path(triton.__file__).resolve().parent != folders[0].resolve():
        raise RuntimeError("Synthesis preflight loaded an unexpected oracle")
    if bool(triton.VERSION.Z3_INTERFACE) != enabled:
        raise RuntimeError("Synthesis preflight loaded unexpected Z3 features")
    return triton, handles


def observe(t, architecture, name):
    """Return exact output and observable variable/input state for one native call."""
    ctx = t.TritonContext(getattr(t.ARCH, architecture))
    ast = ctx.getAstContext()
    width = 24 if name == "unsupported-width" else 8
    variables = [ctx.newSymbolicVariable(width, alias) for alias in ("x", "y", "z")]
    x, y, z = [ast.variable(variable) for variable in variables]
    for variable, value in zip(variables, (18, 37, 9)):
        ctx.setConcreteVariableValue(variable, value)
    xor = (x & ~y) | (~x & y)
    nodes = {
        "unary": -(x + 0),
        "binary": xor,
        "constant": -~x,
        "constant-off": -~x,
        "opaque": (x | y) - (x + y) + (x & y),
        "children": xor + z,
        "unsupported-width": -(x + 0),
        "no-match": ast.bv(42, width),
    }
    node = nodes[name]
    before = str(node)
    before_values = [ctx.getConcreteVariableValue(variable) for variable in variables]
    before_ids = sorted(ctx.getSymbolicVariables())
    output = ctx.synthesize(
        node,
        constant=name != "constant-off",
        subexpr=name == "children",
        opaque=name == "opaque",
    )
    return {
        "architecture": architecture,
        "scenario": name,
        "width": width,
        "input": before,
        "input_after": str(node),
        "output": str(output) if output is not None else None,
        "output_value": str(output.evaluate()) if output is not None else None,
        "values_before": before_values,
        "values_after": [ctx.getConcreteVariableValue(variable) for variable in variables],
        "variable_ids_before": before_ids,
        "variable_ids_after": sorted(ctx.getSymbolicVariables()),
        "next_variable_id": ctx.newSymbolicVariable(width).getId(),
    }


def main():
    """Write a reproducible native smoke receipt; this is not a Rust differential gate."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--oracle", choices=("enabled", "disabled"), required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    t, handles = load_native(args.oracle == "enabled")
    names = ("unary", "binary", "constant", "constant-off", "opaque", "children", "unsupported-width", "no-match")
    first = [observe(t, arch, name) for arch in ("AARCH64", "ARM32") for name in names]
    second = [observe(t, arch, name) for arch in ("AARCH64", "ARM32") for name in names]
    if first != second:
        raise RuntimeError("Native Synthesis smoke observations are not repeatable")
    if any(row["input"] != row["input_after"] or row["values_before"] != row["values_after"] for row in first):
        raise RuntimeError("Successful smoke calls did not preserve inputs and variable values")
    ctx = t.TritonContext()
    try:
        ctx.synthesize(ctx.getAstContext().bv(1, 8))
    except TypeError as error:
        missing_engine_error = str(error)
    else:
        raise RuntimeError("Missing symbolic engine did not raise its native guard")
    native = Path(t.__file__).resolve()
    receipt = {
        "purpose": "planning-only native smoke; no Rust implementation or gate claimed",
        "source_revision": subprocess.check_output(["git", "-C", str(PIN), "rev-parse", "HEAD"], text=True).strip(),
        "oracle": args.oracle,
        "python": sys.version,
        "native_module": native.relative_to(ROOT).as_posix(),
        "native_module_sha256": hashlib.sha256(native.read_bytes()).hexdigest(),
        "features": {"z3": bool(t.VERSION.Z3_INTERFACE), "bitwuzla": bool(t.VERSION.BITWUZLA_INTERFACE)},
        "scenarios_per_pass": len(first),
        "repeat_differences": [],
        "missing_engine_error": missing_engine_error,
        "observations": first,
    }
    args.out.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"oracle": args.oracle, "scenarios_per_pass": len(first), "repeat_differences": 0, "out": str(args.out)}))
    # Keep explicit Windows DLL search handles alive through all observations.
    del handles


if __name__ == "__main__":
    main()
