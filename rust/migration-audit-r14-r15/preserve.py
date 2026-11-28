"""Snapshot or verify retained recordings and historical acceptance evidence."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def digest(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--snapshot", action="store_true", help="Create once before work; never replace a baseline")
    args = parser.parse_args()
    baseline = HERE / "historical-baseline.json"
    if args.snapshot:
        if baseline.exists():
            raise RuntimeError("Historical baseline already exists")
        names = subprocess.check_output(["git", "ls-files", "-z", "rust"], cwd=ROOT).decode().split("\0")
        selected = [name for name in names if name and Path(name).suffix in {".json", ".jsonl"}
                    and not name.startswith("rust/migration-audit-r14-r15/")]
        selected.append("Cargo.lock")
        value = {
            "schema": "ferriton-retained-evidence@1",
            "baseline_revision": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
            "files": {name: digest(ROOT / name) for name in sorted(selected)},
        }
        baseline.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")
        print(f"Preserved baseline: {len(selected)} evidence files")
        return
    value = json.loads(baseline.read_text(encoding="utf-8"))
    changed = [name for name, expected in value["files"].items()
               if not (ROOT / name).is_file() or digest(ROOT / name) != expected]
    if changed:
        raise RuntimeError("Retained evidence changed: " + ", ".join(changed))
    print(f"Retained evidence unchanged: {len(value['files'])} files")


if __name__ == "__main__":
    main()
