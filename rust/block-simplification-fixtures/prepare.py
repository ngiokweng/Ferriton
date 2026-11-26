"""Prepare one block simplification capability and preserve its entry state."""

import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
AUDIT = ROOT / "rust/block-simplification-integration"


def write(path, value):
    """Write UTF-8 structured input or evidence."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def main():
    """Save old artifacts once and generate capability-level native inputs."""
    assert not (AUDIT / "baseline.json").exists(), "Never replace the entry snapshot"
    prior = json.loads((ROOT / "rust/symbolic-export-integration/baseline.json").read_text())
    names = set(prior["files"])
    for folder in ("symbolic-export-unit", "symbolic-export-fixtures", "symbolic-export-integration"):
        for path in (ROOT / "rust" / folder).rglob("*"):
            if path.is_file() and not any(part in ("before", "gated", "cache-before", "shadow-generated", "logs", "__pycache__", "target", ".rust-anything") for part in path.parts) and path.suffix not in (".dll", ".pyd", ".log"):
                names.add(path.relative_to(ROOT).as_posix())
    approved = ["Cargo.toml", "Cargo.lock", "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/GLOSSARY.md", "rust/delivery-plan.md", "rust/semantics-plan.md", "rust/arm-context-core/src/lib.rs", "rust/arm-context-core/src/cpu.rs", "rust/aarch64-unit/src/port.rs", "rust/arm32-unit/src/port.rs", "rust/ast-foundation-unit/src/port.rs"]
    files = {}
    for name in sorted(names | set(approved)):
        path = ROOT / name
        if path.is_file():
            files[name] = hashlib.sha256(path.read_bytes()).hexdigest()
    for name in approved:
        target = AUDIT / "before" / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / name, target)
    write(AUDIT / "baseline.json", dict(approved=approved, files=files))
    programs = []

    def add(name, code, arch="aarch64", **kwargs):
        programs.append(dict(name=name, arch=arch, code=code, **kwargs))

    add("empty", [])
    add("unconfigured-empty", [], unconfigured=True)
    add("unconfigured-code", ["1f2003d5"], unconfigured=True)
    a64 = {
        "dead-register-chain": ["200080d2", "400080d2", "600080d2"],
        "used-register-chain": ["200080d2", "01040091", "400080d2"],
        "dead-flags": ["000001ab", "020001ab"],
        "dead-memory-store": ["600100f9", "610100f9"],
        "overlap-memory-store": ["600100f9", "610100b9"],
        "effective-address": ["4a050091", "400140f9", "000080d2", "0a0080d2"],
        "loaded-value": ["400140f9", "0200018b", "620100f9"],
        "dead-load-live-address": ["4a050091", "400140f9", "000080d2"],
        "padding-gaps": ["200080d2", "400080d2", "600080d2", "01040091"],
        "nop-trailing": ["200080d2", "1f2003d5", "1f2003d5"],
        "branch-last": ["200080d2", "400080d2", "02000014"],
        "branch-middle-error": ["02000014", "200080d2"],
        "fault-before-store": ["000020d4", "600100f9"],
        "invalid-opcode": ["ffffffff"],
        "fault-after-write": ["200080d2", "00000000", "400080d2"],
        "exclusive-snapshot": ["607d5fc8", "617d02c8"],
    }
    for name, code in a64.items(): add("a64-" + name, code)
    arm = {
        "dead-register-chain": ["0100a0e3", "0200a0e3", "0300a0e3"],
        "used-register-chain": ["0100a0e3", "011080e2", "0200a0e3"],
        "effective-address": ["04a08ae2", "00009ae5", "0000a0e3", "00a0a0e3"],
        "dead-store": ["00008be5", "00108be5"],
        "load-store": ["00009ae5", "012080e0", "00208be5"],
        "branch-last": ["0100a0e3", "000000ea"],
        "branch-middle-error": ["000000ea", "0100a0e3"],
        "nop-trailing": ["0100a0e3", "00f020e3", "00f020e3"],
        "conditional-flags": ["000050e3", "0110a003", "0210a013"],
        "fault": ["f000f0e7", "0100a0e3"],
    }
    for name, code in arm.items(): add("arm-" + name, code, "arm32")
    for code in (["0120", "0220"], ["01200220"], ["00bf"], ["0100a0e3", "0200a0e3"], []):
        add("thumb-owner-" + str(len(programs)), code, "arm32", thumb=True)
    # Long chains exercise transitive graph liveness without a per-instruction bridge.
    add("a64-long-chain", ["01040091"] * 96 + ["200080d2"])
    add("arm-long-chain", ["011080e2"] * 64 + ["0100a0e3"], "arm32")
    write(HERE / "programs.json", programs)
    inputs = []
    for index in range(len(programs)):
        for padding in (False, True):
            for seed in range(3):
                for hook in range(7):
                    inputs.append(dict(fn="scenario", args=[json.dumps(dict(program=index, padding=padding, seed=seed, hook=hook), separators=(",", ":"))]))
    (HERE / "inputs.jsonl").write_text("".join(json.dumps(row, separators=(",", ":")) + "\n" for row in inputs), encoding="utf-8")
    print(f"Preserved {len(files)} files; {len(programs)} programs and {len(inputs)} native requests")


if __name__ == "__main__":
    main()
