"""Seal the native sources and reusable Rust interfaces inspected for Synthesis planning."""

import hashlib
import json
from pathlib import Path
import re
import subprocess


ROOT = Path(__file__).resolve().parents[2]
PIN = ROOT / "rust/oracle-native/triton-pinned"
OUT = Path(__file__).resolve().parent


def main():
    """Write source hashes, contract locations and default oracle entry counts."""
    native_names = (
        "src/libtriton/engines/synthesis/synthesizer.cpp",
        "src/libtriton/engines/synthesis/synthesisResult.cpp",
        "src/libtriton/engines/synthesis/oracleTable.cpp",
        "src/libtriton/includes/triton/synthesizer.hpp",
        "src/libtriton/includes/triton/synthesisResult.hpp",
        "src/libtriton/includes/triton/oracleEntry.hpp",
        "src/libtriton/includes/triton/astEnums.hpp",
        "src/libtriton/context/context.cpp",
        "src/libtriton/includes/triton/context.hpp",
        "src/libtriton/bindings/python/objects/pyTritonContext.cpp",
        "src/libtriton/ast/ast.cpp",
        "src/testers/unittests/test_synthesizer.py",
        "src/examples/python/synthesizing_obfuscated_expressions.py",
        "src/examples/python/synthesizing_obfuscated_code.py",
        "src/scripts/gen_oracle_table.py",
    )
    rust_names = (
        "rust/solver-core/Cargo.toml",
        "rust/solver-core/src/lib.rs",
        "rust/arm-context-core/Cargo.toml",
        "rust/arm-context-core/src/lib.rs",
        "rust/arm-context-core/src/solver.rs",
        "rust/arm-context-core/src/engine_lifecycle.rs",
        "rust/ast-foundation-core/Cargo.toml",
        "rust/ast-foundation-unit/src/port.rs",
        "rust/RULES.md",
    )
    files = [PIN / name for name in native_names] + [ROOT / name for name in rust_names]
    hashes = {path.relative_to(ROOT).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest() for path in files}
    contracts = {}
    for name in native_names:
        if name.endswith(("synthesizer.cpp", "synthesisResult.cpp")):
            lines = (PIN / name).read_text(encoding="utf-8").splitlines()
            contracts[name] = [
                {"line": index, "declaration": line.strip()}
                for index, line in enumerate(lines, 1)
                if re.search(r"(?:Synthesizer|SynthesisResult)::(?:\w+|operator=)\(", line)
                and not line.lstrip().startswith(("throw ", "//"))
            ]
    table = (PIN / native_names[2]).read_text(encoding="utf-8")
    counts = {kind: len(re.findall(kind + r"Entry\(", table)) for kind in ("Unary", "Binary")}
    if counts != {"Unary": 120, "Binary": 640}:
        raise RuntimeError("Pinned oracle table inventory changed")
    receipt = {
        "status": "planning only; implementation awaits module plan approval",
        "source_revision": subprocess.check_output(["git", "-C", str(PIN), "rev-parse", "HEAD"], text=True).strip(),
        "native_worktree_status": subprocess.check_output(["git", "-C", str(PIN), "status", "--porcelain"], text=True).splitlines(),
        "source_sha256": hashes,
        "contracts": contracts,
        "default_oracle_entries": counts,
        "default_oracle_operators": {"unary": 3, "binary": 16},
        "default_oracle_widths": [8, 16, 32, 64],
        "rust_synthesis_implemented": False,
        "rust_gate_claimed": False,
    }
    (OUT / "source-inventory.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(f"Sealed {len(hashes)} planning inputs and {sum(counts.values())} native oracle entries")


if __name__ == "__main__":
    main()
