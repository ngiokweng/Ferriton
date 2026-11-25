"""Archive actual first passing diff/gate output and the generated binding boundary."""

import importlib.util
from pathlib import Path


def main():
    """Bind already observed tool results to exact sources without recreating gate output."""
    audit = Path(__file__).resolve().parent
    root = audit.parents[1]
    spec = importlib.util.spec_from_file_location("block_decode_observed_proof", root / "rust/block-disassembly-unit/verify.py")
    verify = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(verify)
    verify.preserve()
    assert not (audit / "tool-proof-sources.json").exists(), "Never replace the first observed proof."
    diff = verify.read(root / "rust/block-disassembly-unit/.rust-anything/diff.json")
    gate = verify.read(audit / "gate.json")
    assert diff["total"] == diff["passed"] == 1688 and diff["failed"] == 0
    assert gate["passed"] and len(gate["checks"]) == 12 and all(row["passed"] for row in gate["checks"])
    verify.write(audit / "diff.json", diff)
    verify.write(audit / "tool-proof-sources.json", verify.proof_sources())
    names = [".gitignore", "build.rs", "README.md", "src/lib.rs", "python/ferriton_block_disassembly/__init__.py"]
    verify.write(audit / "generated.json", {(root / "rust/block-disassembly-unit" / name).relative_to(root).as_posix():
                                            verify.digest(root / "rust/block-disassembly-unit" / name) for name in names})
    print("Archived actual 1688/1688 diff, actual 12/12 gate and immutable generated files")


if __name__ == "__main__":
    main()
