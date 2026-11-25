"""Preserve the approved implementation boundary and prepare its native reference."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess


def main():
    """Archive entry bytes before any production change; return no value."""
    audit = Path(__file__).resolve().parent
    root = audit.parents[1]
    assert not (audit / "baseline.json").exists(), "Never replace an entry baseline."
    paths = sorted({name for name in subprocess.check_output(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"], cwd=root).decode().split("\0")
        if name and (root / name).is_file() and not name.startswith("rust/basic-block-integration/")})
    approved = ["Cargo.toml", "Cargo.lock", "rust/ast-foundation-unit/src/port.rs",
                "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md"]
    files = {name: sha256((root / name).read_bytes()).hexdigest() for name in paths}
    for name in approved:
        target = audit / "before" / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes((root / name).read_bytes())
    baseline = dict(files=files, approved=approved,
                    initial_git_status=subprocess.check_output(["git", "status", "--porcelain=v1"], cwd=root).decode())
    (audit / "baseline.json").write_text(json.dumps(baseline, indent=2) + "\n", encoding="utf-8", newline="\n")
    reference = root / "rust/reference/basic_block.py"
    assert not reference.exists()
    source = (root / "rust/basic-block-planning/adapter/basic_block.py").read_bytes()
    reference.write_bytes(source.replace(b'/ "native-build/Release/', b'/ "basic-block-planning/native-build/Release/'))
    print(f"Boundary frozen: {len(files)} files, {len(approved)} approved before-images; native reference prepared")


if __name__ == "__main__":
    main()
