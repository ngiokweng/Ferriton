"""Capture the planning boundary without changing earlier migration evidence."""

from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
DOCS = ["rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md"]


def main():
    """Archive current documentation and hash every pre-existing nonignored file."""
    target = HERE / "baseline.json"
    if target.exists():
        raise RuntimeError("The baseline already exists; do not refresh it.")
    names = subprocess.check_output(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"], cwd=ROOT
    ).decode("utf-8").split("\0")
    files = {}
    for name in sorted(set(names)):
        path = ROOT / name
        if path.is_file() and not name.startswith("rust/symbolic-simplification-planning/"):
            files[name] = sha256(path.read_bytes()).hexdigest()
    for name in DOCS:
        archived = HERE / "before" / name
        archived.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / name, archived)
    target.write_text(json.dumps({"files": files, "docs": DOCS}, indent=2) + "\n",
                      encoding="utf-8", newline="\n")
    print(f"Captured {len(files)} prior files and {len(DOCS)} documentation before-images.")


if __name__ == "__main__":
    main()
