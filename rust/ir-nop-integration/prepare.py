"""Seal recordings and generated bindings before the approved production edit."""

from hashlib import sha256
import json
from pathlib import Path


def main():
    """Validate frozen observations, retain byte receipts, and configure the verification crate."""
    audit = Path(__file__).resolve().parent
    root = audit.parents[1]
    unit = root / "rust/ir-nop-unit"
    assert not (audit / "recording.json").exists(), "Never reseal recordings."
    def rows(path):
        """Return JSONL objects split only at physical LF boundaries."""
        return [json.loads(line) for line in path.read_text(encoding="utf-8").split("\n") if line]
    cases = rows(unit / "cases.jsonl")
    frozen = rows(root / "rust/ir-nop-planning/observations.jsonl")
    assert len(cases) == 3087 and len(frozen) == 2876
    assert all(dict(fn=case["fn"], args=case["args"], ok=case["result"]) in cases for case in frozen)
    names = ["cases.jsonl", "recorded-from.json", "rust-anything.json", "src/lib.rs", "build.rs",
             "python/ferriton_ir_nop/__init__.py"]
    digest = lambda path: sha256(path.read_bytes()).hexdigest()
    value = dict(cases=len(cases), frozen_inputs=len(frozen),
                 sha256={(unit / name).relative_to(root).as_posix(): digest(unit / name) for name in names},
                 reference_sha256=digest(root / "rust/reference/ir_nop.py"),
                 production_sha256_at_recording=digest(root / "rust/arm-context-core/src/lib.rs"))
    (audit / "recording.json").write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8", newline="\n")
    (audit / "recorded-manifest.json").write_bytes((unit / "rust-anything.json").read_bytes())
    generated = [".gitignore", "build.rs", "README.md", "src/lib.rs",
                 "python/ferriton_ir_nop/__init__.py"]
    (audit / "generated.json").write_text(json.dumps({(unit / name).relative_to(root).as_posix():
        digest(unit / name) for name in generated}, indent=2) + "\n", encoding="utf-8", newline="\n")
    manifest = json.loads((unit / "rust-anything.json").read_text(encoding="utf-8"))
    manifest["size_sources"] = ["../reference/ir_nop.py",
        "../ir-nop-planning/native/observe.cpp",
        "../context-disassembly-planning/native/observe.cpp"]
    (unit / "rust-anything.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8", newline="\n")
    cargo = (root / "rust/filter-disassembly-unit/Cargo.toml").read_text(encoding="utf-8")
    (unit / "Cargo.toml").write_text(cargo.replace("filter-disassembly", "ir-nop")
        .replace("filter_disassembly", "ir_nop"), encoding="utf-8", newline="\n")
    cargo = root / "Cargo.toml"
    content = cargo.read_text(encoding="utf-8")
    assert '"rust/ir-nop-unit"' not in content
    cargo.write_text(content.replace("members = [", 'members = ["rust/ir-nop-unit", ', 1),
                     encoding="utf-8", newline="\n")
    print("Sealed 3087 cases including all 2876 frozen inputs before production edits")


if __name__ == "__main__":
    main()
