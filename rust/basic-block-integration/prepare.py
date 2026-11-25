"""Archive immutable pre-implementation recordings and assemble verification-only helpers."""

from hashlib import sha256
import json
from pathlib import Path


def main():
    """Check frozen coverage, archive generator bytes and prepare the new bridge; return no value."""
    audit = Path(__file__).resolve().parent
    root = audit.parents[1]
    unit = root / "rust/basic-block-unit"
    assert not (audit / "recording.json").exists()
    baseline = json.loads((audit / "baseline.json").read_text())
    shared = "rust/ast-foundation-unit/src/port.rs"
    assert sha256((root / shared).read_bytes()).hexdigest() == baseline["files"][shared]
    cases = [json.loads(line) for line in (unit / "cases.jsonl").read_text(encoding="utf-8").split("\n") if line]
    frozen = [json.loads(line) for line in (root / "rust/basic-block-planning/observations.jsonl").read_text(encoding="utf-8").split("\n") if line]
    assert len(cases) == 1431 and len(frozen) == 1220 and all(case in cases for case in frozen)
    names = ["cases.jsonl", "recorded-from.json", "rust-anything.json", "src/lib.rs", "build.rs",
             "python/ferriton_basic_block/__init__.py"]
    hashes = {(unit / name).relative_to(root).as_posix(): sha256((unit / name).read_bytes()).hexdigest() for name in names}
    (audit / "recorded-manifest.json").write_bytes((unit / "rust-anything.json").read_bytes())
    receipt = dict(cases=len(cases), frozen_inputs=len(frozen), sha256=hashes,
                   reference_sha256=sha256((root / "rust/reference/basic_block.py").read_bytes()).hexdigest(),
                   production_sha256_at_recording=baseline["files"][shared])
    (audit / "recording.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8", newline="\n")
    source = (root / "rust/memory-disassembly-unit/src/port.rs").read_text(encoding="utf-8")
    helpers = source[source.index("fn properties("):source.index("const COUNTS:")]
    snapshot = source[source.index("fn snapshot("):source.index("fn record_result(")]
    snapshot = snapshot.replace("pc: u64) ->", "pc: u64, anchor: &NodeHandle, held: &ExpressionHandle) ->")
    snapshot = snapshot.replace("                false,\n                false,", "                expression.ptr_eq(held),\n                root.ptr_eq(anchor),")
    snapshot = snapshot.replace(", None,", ", Some(anchor),")
    (audit / "verification-helpers.rs").write_text(helpers + snapshot, encoding="utf-8", newline="\n")
    manifest = json.loads((unit / "rust-anything.json").read_text())
    manifest["size_sources"] = ["../reference/basic_block.py", "../basic-block-planning/native/observe.cpp",
                                "../memory-disassembly-planning/native/observe.cpp", "../context-disassembly-planning/native/observe.cpp"]
    (unit / "rust-anything.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8", newline="\n")
    print("Archived 1431 pre-implementation cases, all 1220 frozen inputs and immutable generated bindings")


if __name__ == "__main__":
    main()
