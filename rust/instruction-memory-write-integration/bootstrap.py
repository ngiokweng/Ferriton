"""Archive the approved implementation boundary before bridging or production edits."""

from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
APPROVED = ["Cargo.toml", "Cargo.lock", "rust/MAP.md", "rust/HANDOFF.md",
            "rust/DECISIONS.md", "rust/GLOSSARY.md", "rust/arm-context-core/src/lib.rs",
            "rust/ast-foundation-unit/src/port.rs"]


def main():
    """Write a one-time inventory and exact before-images of approved existing paths."""
    target = HERE / "baseline.json"
    if target.exists():
        raise RuntimeError("The implementation boundary already exists; never refresh it.")
    names = subprocess.check_output(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"], cwd=ROOT
    ).decode("utf-8").split("\0")
    files = {}
    for name in sorted(set(names)):
        path = ROOT / name
        if not path.is_file() or name.startswith("rust/instruction-memory-write-integration/"):
            continue
        files[name] = sha256(path.read_bytes()).hexdigest()
    for name in APPROVED:
        archived = HERE / "before" / name
        archived.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / name, archived)
    target.write_text(json.dumps({"files": files, "approved": APPROVED}, indent=2) + "\n",
                      encoding="utf-8", newline="\n")
    print(f"Archived {len(files)} files and {len(APPROVED)} approved before-images.")


if __name__ == "__main__":
    main()
