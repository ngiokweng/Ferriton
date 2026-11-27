"""Fingerprint the pinned LLVM module and its existing Rust integration points."""

import hashlib
import json
from pathlib import Path
import re
import subprocess


ROOT = Path(__file__).resolve().parents[2]
PIN = ROOT / "rust/oracle-native/triton-pinned"


def main():
    """Write source hashes, native entry points and conversion inventories to JSON."""
    native = (
        "src/libtriton/ast/llvm/tritonToLLVM.cpp",
        "src/libtriton/ast/llvm/llvmToTriton.cpp",
        "src/libtriton/engines/lifters/liftingToLLVM.cpp",
        "src/libtriton/includes/triton/tritonToLLVM.hpp",
        "src/libtriton/includes/triton/llvmToTriton.hpp",
        "src/libtriton/includes/triton/liftingToLLVM.hpp",
        "src/libtriton/includes/triton/liftingEngine.hpp",
        "src/libtriton/context/context.cpp",
        "src/libtriton/includes/triton/context.hpp",
        "src/libtriton/bindings/python/objects/pyTritonContext.cpp",
        "src/testers/unittests/test_ast_simplification.py",
        "src/testers/unittests/test_ast_representation.py",
        "src/testers/unittests/test_smt_array.py",
        "CMakeLists.txt",
        "src/libtriton/CMakeLists.txt",
    )
    rust = (
        "rust/arm-context-core/Cargo.toml",
        "rust/arm-context-core/src/lib.rs",
        "rust/arm-context-core/src/solver.rs",
        "rust/arm-context-core/src/engine_lifecycle.rs",
        "rust/ast-foundation-core/Cargo.toml",
        "rust/ast-foundation-unit/src/port.rs",
        "rust/solver-core/Cargo.toml",
        "rust/RULES.md",
        "Cargo.toml",
        "Cargo.lock",
    )
    paths = [PIN / name for name in native] + [ROOT / name for name in rust]
    contracts = {}
    for name in native[:3]:
        lines = (PIN / name).read_text(encoding="utf-8").splitlines()
        contracts[name] = [
            {"line": index, "declaration": line.strip()}
            for index, line in enumerate(lines, 1)
            if re.search(r"(?:TritonToLLVM|LLVMToTriton|LiftingToLLVM)::\w+\(", line)
            and not line.lstrip().startswith(("throw ", "//", 'triton::exceptions::'))
        ]
    forward = (PIN / native[0]).read_text(encoding="utf-8")
    reverse = (PIN / native[1]).read_text(encoding="utf-8")
    receipt = {
        "status": "planning only; module implementation awaits plan approval",
        "source_revision": subprocess.check_output(
            ["git", "-C", str(PIN), "rev-parse", "HEAD"], text=True
        ).strip(),
        "native_worktree_status": subprocess.check_output(
            ["git", "-C", str(PIN), "status", "--porcelain"], text=True
        ).splitlines(),
        "source_sha256": {
            path.relative_to(ROOT).as_posix(): hashlib.sha256(path.read_bytes()).hexdigest()
            for path in paths
        },
        "contracts": contracts,
        "forward_node_kinds": sorted(set(re.findall(r"case triton::ast::(\w+):", forward))),
        "reverse_instruction_opcodes": sorted(set(re.findall(r"case llvm::Instruction::(\w+):", reverse))),
        "reverse_comparison_predicates": sorted(set(re.findall(r"case llvm::ICmpInst::(\w+):", reverse))),
        "reverse_intrinsic_families": re.findall(r'find\("(llvm\.\w+\.i)"\)', reverse),
        "rust_llvm_implemented": False,
        "rust_gate_claimed": False,
    }
    output = Path(__file__).with_name("source-inventory.json")
    output.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({
        "files": len(paths),
        "forward_kinds": len(receipt["forward_node_kinds"]),
        "reverse_opcodes": len(receipt["reverse_instruction_opcodes"]),
        "predicates": len(receipt["reverse_comparison_predicates"]),
        "intrinsics": receipt["reverse_intrinsic_families"],
        "clean_native_worktree": not receipt["native_worktree_status"],
    }))


if __name__ == "__main__":
    main()
