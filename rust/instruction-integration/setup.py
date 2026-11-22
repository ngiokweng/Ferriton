"""Freeze the pre-implementation checkpoint before bridge/record/port."""
import hashlib
import json
from pathlib import Path
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
paths = set(json.loads((ROOT / "rust/instruction-planning/baseline.json").read_text())["sha256"])
for folder in (ROOT / "rust/instruction-planning", ROOT / "rust/reference", ROOT / "rust/research"):
    paths.update(p.relative_to(ROOT).as_posix() for p in folder.rglob("*")
                 if p.is_file() and not any(x in ("native-build", "__pycache__", "before") for x in p.parts)
                 and p.suffix != ".zip")
paths.add("rust/instruction-plan.md")
assert not (HERE / "before.zip").exists(), "never replace the baseline"
with zipfile.ZipFile(HERE / "before.zip", "w", zipfile.ZIP_DEFLATED) as archive:
    hashes = {}
    for name in sorted(paths):
        data = (ROOT / name).read_bytes()
        hashes[name] = hashlib.sha256(data).hexdigest()
        archive.writestr(name, data)
(HERE / "baseline.json").write_text(json.dumps({"checkpoint": "before approved Instruction implementation", "sha256": hashes}, indent=2) + "\n")
print(f"Archived {len(hashes)} pre-implementation artifacts")
