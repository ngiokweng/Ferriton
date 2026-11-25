"""Preserve the entry boundary and adapt the retained capability transport for F3."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/arm32-execution-integration"


def main():
    """Capture before-images once, then create new ARM32-only verification sources."""
    AUDIT.mkdir(exist_ok=True)
    approved = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/execution.rs",
                "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md",
                "rust/delivery-plan.md", "rust/semantics-plan.md", "rust/GLOSSARY.md"]
    baseline = AUDIT / "baseline.json"
    if not baseline.exists():
        names = subprocess.check_output(["git", "ls-files", "--cached", "--others", "--exclude-standard"], cwd=ROOT).decode().splitlines()
        names = [n for n in names if not n.startswith(("rust/arm32-execution-", "rust/research/arm32-")) and (ROOT / n).is_file()]
        files = {n: hashlib.sha256((ROOT / n).read_bytes()).hexdigest() for n in names}
        for name in approved:
            dest = AUDIT / "before" / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, dest)
        baseline.write_text(json.dumps(dict(approved=approved, files=files), indent=2) + "\n", encoding="utf-8")
    target = ROOT / "rust/reference/arm32_execution.py"
    if target.exists():
        return
    source = (ROOT / "rust/reference/aarch64_controlflow.py").read_text(encoding="utf-8")
    source = source.replace("AArch64 conditional paths", "ARM32/Thumb execution").replace("aarch64-controlflow-fixtures", "arm32-execution-fixtures")
    for a, b in [("x30", "r14"), ("x20", "r12"), ("x11", "r11"), ("x0", "r0"), ("x1", "r1"), ("x2", "r2"), ("x3", "r3")]:
        source = source.replace(a, b)
    source = source.replace("0r", "0x")
    source = source.replace("t.ARCH.AARCH64", "t.ARCH.ARM32").replace("SEEDS[arg[\"seed\"] % 8]", "SEEDS[arg[\"seed\"] % 8] & 0xffffffff")
    source = source.replace("nested = t.Instruction(bytes.fromhex(\"08000014\"))", "nested = t.Instruction(bytes.fromhex(\"00bf\" if owner.isThumb() else \"00f020e3\"))")
    source = source.replace("for index, code in enumerate(definition[\"code\"]):", "offset = 0\n        for code in definition[\"code\"]:")
    source = source.replace("inst.setAddress(address + 4 * index)", "inst.setAddress(address + offset)\n            offset += len(bytes.fromhex(code))")
    source = source.replace("trace, faults, error = [], [], None", "ctx.setThumb(_programs()[arg[\"program\"]][\"thumb\"])\n    trace, faults, error = [], [], None")
    source = source.replace('"predicate": _node(ctx.getPathPredicate()),', '"predicate": _node(ctx.getPathPredicate()), "thumb": ctx.isThumb(),')
    target.write_text(source, encoding="utf-8")


if __name__ == "__main__":
    main()
