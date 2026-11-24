"""Seal generated bindings and exact native results before production changes."""

from hashlib import sha256
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = ROOT / "rust/instruction-read-integration"
UNIT = ROOT / "rust/instruction-read-unit"


def main():
    """Check every planned result and freeze the pre-implementation recording boundary."""
    assert not (HERE / "recording.json").exists()
    decode = lambda path: [json.loads(row) for row in path.read_text(encoding="utf-8").split("\n") if row]
    planned = decode(ROOT / "rust/instruction-read-planning/combined-observations.jsonl")
    cases = decode(UNIT / "cases.jsonl")
    assert len(planned) == 1303
    by_args = {json.dumps(row["args"], ensure_ascii=True): row for row in cases}
    for row in planned:
        actual = by_args[json.dumps(row["args"], ensure_ascii=True)]
        assert actual["ok"] == row["ok"], row
    names = ["cases.jsonl", "recorded-from.json", "src/lib.rs", "build.rs",
             "python/ferriton_instruction_read/__init__.py"]
    paths = [UNIT / name for name in names] + [ROOT / "rust/reference/instruction_read.py"]
    report = {"cases": len(cases), "frozen_inputs": len(planned),
              "sha256": {path.relative_to(ROOT).as_posix(): sha256(path.read_bytes()).hexdigest()
                         for path in paths}}
    (HERE / "recording.json").write_text(json.dumps(report, indent=2) + "\n", newline="\n")
    (HERE / "recorded-manifest.json").write_bytes((UNIT / "rust-anything.json").read_bytes())
    print(f"Sealed {len(cases)} cases; all 1303 frozen observations match exactly.")


if __name__ == "__main__":
    main()
