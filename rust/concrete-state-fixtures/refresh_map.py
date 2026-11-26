"""Publish the measured map while retaining the historical root map's exact entry bytes."""

import hashlib
import json
from pathlib import Path
import shutil


def main():
    """Save the old root report once and replace it with the current measured output."""
    root=Path(__file__).resolve().parents[2]
    audit=root / "rust/concrete-state-integration"
    name="rust/PORT_MAP.md"
    baseline=json.loads((audit / "baseline.json").read_text(encoding="utf-8"))
    before=audit / "before" / name
    if name not in baseline["approved"]:
        before.parent.mkdir(parents=True,exist_ok=True)
        shutil.copyfile(root / name,before)
        baseline["files"][name]=hashlib.sha256(before.read_bytes()).hexdigest()
        baseline["approved"].append(name)
        (audit / "baseline.json").write_text(json.dumps(baseline,indent=2)+"\n",encoding="utf-8")
    shutil.copyfile(audit / "PORT_MAP.md",root / name)
    print("Root PORT_MAP.md now contains the current isolated measurement; historical report retained")


if __name__ == "__main__":main()
