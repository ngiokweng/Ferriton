"""Read-only Triton source inventory and oracle capability probes for planning.

These probes establish that the existing oracle can expose the proposed scope.
They are not rust-anything recordings or evidence of a new Rust port passing gate.
"""

import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path


HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ORIGINAL = REPO.parent / "Triton"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"


def git(*args):
    return subprocess.check_output(
        ["git", "-C", str(ORIGINAL), *args], text=True
    ).strip()


def source_inventory():
    assert git("rev-parse", "HEAD") == PIN, "original commit changed"
    assert not git("status", "--porcelain"), "original worktree changed"
    base = ORIGINAL / "src/libtriton"
    folders = ["ast", "engines/symbolic", "engines/taint", "modes", "callbacks"]
    files = {p for folder in folders for p in (base / folder).rglob("*.cpp")}
    for name in [
        "context/context.cpp", "arch/architecture.cpp", "arch/irBuilder.cpp",
        "arch/instruction.cpp", "arch/basicBlock.cpp", "arch/bitsVector.cpp",
        "arch/operandWrapper.cpp", "arch/immediate.cpp", "arch/register.cpp",
        "arch/memoryAccess.cpp", "arch/arm/aarch64/aarch64Semantics.cpp",
        "arch/arm/arm32/arm32Semantics.cpp",
    ]:
        files.add(base / name)
    # Headers are included as evidence, not automatically independent port units.
    for p in list(files):
        header = base / "includes/triton" / (p.stem + ".hpp")
        if header.exists():
            files.add(header)
    for name in ["astEnums.hpp", "symbolicEnums.hpp", "modesEnums.hpp",
                 "cpuSize.hpp", "tritonTypes.hpp", "archEnums.hpp",
                 "callbacksEnums.hpp"]:
        files.add(base / "includes/triton" / name)
    inventory = {}
    dispatch = {}
    for path in sorted(files):
        raw = path.read_bytes()
        lines = raw.decode("utf-8").splitlines()
        rel = path.relative_to(ORIGINAL).as_posix()
        inventory[rel] = {
            "sha256": hashlib.sha256(raw).hexdigest(),
            "lines": len(lines),
            "includes": [
                {"line": i, "header": m.group(1)}
                for i, line in enumerate(lines, 1)
                if (m := re.match(r"#include <triton/(.+)>", line))
            ],
        }
        if path.name in ("aarch64Semantics.cpp", "arm32Semantics.cpp"):
            entries = []
            calls = {}
            for i, line in enumerate(lines, 1):
                m = re.search(r"case (ID_INS_\w+):\s+this->(\w+)\(", line)
                if m:
                    entries.append({"instruction": m[1], "handler": m[2], "line": i})
                for owner, method in re.findall(
                    r"this->(astCtxt|symbolicEngine|taintEngine|architecture)->(\w+)\(", line
                ):
                    calls.setdefault(owner, {}).setdefault(method, []).append(i)
            dispatch[path.stem] = {
                "source": rel, "dispatch_entries": entries,
                "distinct_handlers": len({x["handler"] for x in entries}),
                "direct_dependency_calls": calls,
            }
    previous = json.loads((REPO / "rust/source-lock.json").read_text())
    previous_matches = all(
        hashlib.sha256((ORIGINAL / name).read_bytes()).hexdigest() == digest
        for name, digest in previous.items()
    )
    assert previous_matches, "existing oracle source fingerprints changed"
    return {
        "purpose": "source-derived planning inventory, not a C++ analyzer result",
        "commit": PIN, "original_worktree_clean": True,
        "previous_source_fingerprints_matched": len(previous),
        "files": inventory, "arm_dispatch": dispatch,
        "limits": [
            "Includes record source references, not a semantic call graph or full dependency closure.",
            "AST conversion backends listed by inventory remain optional scope decisions.",
            "Dispatch counts are case labels in buildSemantics, not ISA coverage counts.",
        ],
    }


def oracle_probe():
    native = REPO / "rust/oracle-native"
    sys.path.insert(0, str(native))
    import triton

    assert Path(triton.__file__).resolve().parent == native.resolve()

    def variable(v):
        return {"id": v.getId(), "name": v.getName(), "alias": v.getAlias(),
                "comment": v.getComment(), "bits": v.getBitSize(),
                "type": v.getType(), "origin": hex(v.getOrigin()), "text": str(v)}

    def run_once():
        ctx = triton.TritonContext(triton.ARCH.AARCH64)
        widths = []
        for size in [0, 1, 8, 32, 64, 128, 511, 512, 513]:
            try:
                widths.append({"size": size, "value": variable(ctx.newSymbolicVariable(size))})
            except Exception as error:
                widths.append({"size": size, "error": str(error)})
        v = ctx.newSymbolicVariable(64, "source")
        v.setAlias("符號_🙂")
        v.setComment("ARM planning probe")
        alias = variable(v)
        v.setAlias("")
        alias_cleared = variable(v)
        executions = []
        for arch, regname, code, thumb in [
            (triton.ARCH.AARCH64, "pc", "1f2003d5", False),
            (triton.ARCH.ARM32, "pc", "00f020e3", False),
            (triton.ARCH.ARM32, "pc", "00bf", True),
        ]:
            ctx = triton.TritonContext(arch)
            ctx.setThumb(thumb)
            reg = ctx.getRegister(regname)
            ctx.setConcreteRegisterValue(reg, 0x1000)
            ctx.taintRegister(reg)
            inst = triton.Instruction(0x1000, bytes.fromhex(code))
            fault = ctx.processing(inst)
            assert fault == triton.EXCEPTION.NO_FAULT
            expressions = [
                {"id": e.getId(), "ast": str(e.getAst()), "value": hex(e.getAst().evaluate()),
                 "comment": e.getComment(), "tainted": e.isTainted()}
                for e in inst.getSymbolicExpressions()
            ]
            assert expressions, "NOP must emit PC expression"
            executions.append({
                "arch": arch, "thumb": thumb, "code": code, "fault": fault,
                "disassembly": inst.getDisassembly(),
                "pc": hex(ctx.getConcreteRegisterValue(reg)),
                "pc_tainted": ctx.isRegisterTainted(reg),
                "expressions": expressions,
                "written_registers": sorted(r.getId() for r, _ in inst.getWrittenRegisters()),
            })
        return {"variable_widths": widths, "alias": alias,
                "alias_cleared": alias_cleared, "nop_execution": executions}

    first, second = run_once(), run_once()
    assert first == second, "oracle capability probes are nondeterministic"
    return {"module": str(Path(triton.__file__).resolve()), "build": triton.VERSION.BUILD,
            "runs": 2, "identical": True, "observations": first,
            "limits": "Exploratory original-only probes; no Rust comparison or gate."}


def main():
    inventory = source_inventory()
    probes = oracle_probe()
    baseline = json.loads((REPO / "rust/decoder-properties/validation.json").read_text())
    for name, digest in baseline["implementation_sha256"].items():
        assert hashlib.sha256((REPO / name).read_bytes()).hexdigest() == digest, name
    for name, result in baseline["diff"].items():
        crate = "arm-operands-unit" if name == "arm-operands" else name + "-unit"
        path = REPO / "rust" / crate / "cases.jsonl"
        assert hashlib.sha256(path.read_bytes()).hexdigest() == result["sha256"], str(path)
    (HERE / "source-inventory.json").write_text(
        json.dumps(inventory, indent=2) + "\n", encoding="utf-8")
    (HERE / "oracle-capabilities.json").write_text(
        json.dumps(probes, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    validation = {
        "checkpoint": "ARM execution dependency planning", "date": "2026-11-21",
        "original_commit": PIN, "original_worktree_clean": True,
        "original_source_files_fingerprinted": len(inventory["files"]),
        "previous_source_fingerprints_matched": inventory["previous_source_fingerprints_matched"],
        "previous_implementation_hashes_matched": len(baseline["implementation_sha256"]),
        "previous_corpus_hashes_matched": len(baseline["diff"]),
        "oracle_probe_runs": probes["runs"], "oracle_probes_identical": probes["identical"],
        "oracle_binary_sha256": hashlib.sha256(Path(probes["module"]).read_bytes()).hexdigest(),
        "production_code_changed": False, "gates_rerun": False,
        "new_implementation_unit": None,
        "limits": "Source/transport capability evidence only; no new Rust behavior or gate result.",
    }
    (HERE / "validation.json").write_text(
        json.dumps(validation, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"source_files": len(inventory["files"]),
                      "dispatch": {name: {"case_labels": len(d["dispatch_entries"]),
                                           "handlers": d["distinct_handlers"]}
                                   for name, d in inventory["arm_dispatch"].items()},
                      "oracle_probe_runs": probes["runs"], "identical": probes["identical"]}))


if __name__ == "__main__":
    main()
