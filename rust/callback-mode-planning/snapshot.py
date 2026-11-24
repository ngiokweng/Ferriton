"""Capture the pre-planning workspace bytes, including earlier uncommitted work."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
DOCS = ("rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md")


def main():
    """Archive the three editable documents and freeze every other existing file hash."""
    destination = HERE / "baseline.json"
    if destination.exists():
        raise RuntimeError("The initial preservation boundary already exists.")
    names = subprocess.check_output(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"], cwd=ROOT
    ).decode("utf-8").split("\0")
    files = {}
    for name in sorted(set(filter(None, names))):
        if name.startswith("rust/callback-mode-planning/") or name in (
            "rust/callback-mode-plan.md", "rust/research/concrete-state-contracts.md",
            "rust/research/callback-mode-contracts.md",
        ):
            continue
        path = ROOT / name
        if path.is_file():
            content = path.read_bytes()
            files[name] = sha256(content).hexdigest()
            if name in DOCS:
                archived = HERE / "before" / name
                archived.parent.mkdir(parents=True, exist_ok=True)
                archived.write_bytes(content)
    result = {
        "files": files,
        "docs": list(DOCS),
        "git_status": subprocess.check_output(
            ["git", "status", "--porcelain=v1", "-z"], cwd=ROOT
        ).decode("utf-8"),
    }
    destination.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8", newline="\n")
    print(f"Captured {len(files)} existing files and {len(DOCS)} document before-images.")


if __name__ == "__main__":
    main()
