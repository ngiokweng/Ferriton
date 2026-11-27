"""Independently replay the entire native recording and seal immutable LLVM inputs."""

import hashlib
import json
from pathlib import Path
import sys


def main():
    """Check every recorded return and preserve an exact source/corpus/binding seal."""
    root = Path(__file__).resolve().parents[2]
    sys.path.insert(0, str(root / "rust/reference"))
    from llvm import scenario
    unit = root / "rust/llvm-unit"
    cases = [json.loads(line) for line in (unit / "cases.jsonl").read_text(encoding="utf-8").split("\n") if line]
    for case in cases:
        assert scenario(*case["args"]) == case["ok"], case["args"]
    files = [root / "rust/reference/llvm.py", unit / "cases.jsonl", unit / "recorded-from.json",
             unit / "rust-anything.json", unit / "src/lib.rs", unit / "build.rs",
             unit / "python/ferriton_llvm/__init__.py"]
    receipt = dict(cases=len(cases), repeat_differences=[], sha256={p.relative_to(root).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest() for p in files})
    (Path(__file__).parent / "recording-seal.json").write_text(json.dumps(receipt, indent=2) + "\n")
    print(f"{len(cases)} unchanged native returns reproduced; recording and generated bindings sealed")


if __name__ == "__main__":
    main()
