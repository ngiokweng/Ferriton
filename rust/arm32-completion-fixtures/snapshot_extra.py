"""Preserve an additional shared source before extending its paired-multiply path."""

import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/arm32-completion-integration"
path = AUDIT / "baseline.json"
baseline = json.loads(path.read_text(encoding="utf-8"))
name = "rust/arm-context-core/src/execution_arm32_multiply.rs"
assert hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == baseline["files"][name]
if name not in baseline["approved"]:
    target = AUDIT / "before" / name
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(ROOT / name, target)
    baseline["approved"].append(name)
    path.write_text(json.dumps(baseline, indent=2) + "\n", encoding="utf-8")
