"""Preserve the entry state and generate complete concolic replay requests."""

import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
AUDIT = ROOT / "rust/concolic-integration"


def main():
    """Save historical evidence once, then write the capability's native inputs."""
    assert not (AUDIT / "baseline.json").exists()
    prior = json.loads((ROOT / "rust/block-simplification-integration/baseline.json").read_text())
    names = set(prior["files"])
    for folder in ("block-simplification-unit", "block-simplification-fixtures", "block-simplification-integration"):
        for path in (ROOT / "rust" / folder).rglob("*"):
            if path.is_file() and not any(part in ("before", "gated", "cache-before", "shadow-generated", "logs", "__pycache__", "target", ".rust-anything") for part in path.parts) and path.suffix not in (".dll", ".pyd", ".log"):
                names.add(path.relative_to(ROOT).as_posix())
    approved = ["Cargo.toml", "Cargo.lock", "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/GLOSSARY.md", "rust/delivery-plan.md", "rust/semantics-plan.md", "rust/arm-context-core/src/lib.rs"]
    files = {}
    for name in sorted(names | set(approved)):
        path = ROOT / name
        if path.is_file(): files[name] = hashlib.sha256(path.read_bytes()).hexdigest()
    for name in approved:
        target = AUDIT / "before" / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / name, target)
    (AUDIT / "baseline.json").write_text(json.dumps(dict(files=files, approved=approved), indent=2) + "\n")
    inputs = []
    for arch in range(3):
        for seed in range(5):
            for mode in range(3):
                for hook in range(4):
                    for action in range(5):
                        inputs.append(dict(fn="scenario", args=[json.dumps(dict(arch=arch, seed=seed, mode=mode, hook=hook, action=action), separators=(",", ":"))]))
    (HERE / "inputs.jsonl").write_text("".join(json.dumps(row) + "\n" for row in inputs), encoding="utf-8")
    print(f"Preserved {len(files)} files; {len(inputs)} native requests")


if __name__ == "__main__":
    main()
