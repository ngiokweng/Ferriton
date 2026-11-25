"""Preserve the approved ADR-106 implementation boundary before recording or editing Rust."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess


def main():
    """Archive entry bytes and prepare the native reference; return no value."""
    audit = Path(__file__).resolve().parent
    root = audit.parents[1]
    assert not (audit / "baseline.json").exists(), "Never replace an entry baseline."
    paths = sorted({name for name in subprocess.check_output(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"], cwd=root).decode().split("\0")
        if name and (root / name).is_file() and not name.startswith("rust/control-flow-disassembly-integration/")})
    approved = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/lib.rs",
                "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/GLOSSARY.md"]
    files = {name: sha256((root / name).read_bytes()).hexdigest() for name in paths}
    for name in approved:
        target = audit / "before" / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes((root / name).read_bytes())
    baseline = dict(files=files, approved=approved,
                    initial_git_status=subprocess.check_output(["git", "status", "--porcelain=v1"], cwd=root).decode())
    (audit / "baseline.json").write_text(json.dumps(baseline, indent=2) + "\n", encoding="utf-8", newline="\n")
    reference = root / "rust/reference/control_flow_disassembly.py"
    assert not reference.exists()
    source = (root / "rust/control-flow-disassembly-planning/adapter/control_flow_disassembly.py").read_bytes()
    reference.write_bytes(source.replace(b'/ "native-build/Release/', b'/ "control-flow-disassembly-planning/native-build/Release/'))
    print(f"Boundary frozen: {len(files)} files, {len(approved)} approved before-images; native reference prepared")


if __name__ == "__main__":
    main()
