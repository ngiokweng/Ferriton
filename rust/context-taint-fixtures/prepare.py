"""Preserve the previous milestone and generate Context taint workloads."""

import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
AUDIT = ROOT / "rust/context-taint-integration"


def main():
    """Save entry bytes once and write the complete native request matrix."""
    assert not (AUDIT / "baseline.json").exists()
    prior = json.loads((ROOT / "rust/concolic-integration/baseline.json").read_text())
    names = set(prior["files"])
    for folder in ("concolic-unit", "concolic-fixtures", "concolic-integration"):
        for path in (ROOT / "rust" / folder).rglob("*"):
            if path.is_file() and not any(part in ("before", "gated", "cache-before", "shadow-generated", "logs", "__pycache__", "target", ".rust-anything", "native-build") for part in path.parts) and path.suffix not in (".dll", ".pyd", ".log"):
                names.add(path.relative_to(ROOT).as_posix())
    approved = ["Cargo.toml", "Cargo.lock", "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/GLOSSARY.md", "rust/delivery-plan.md", "rust/arm-context-core/src/lib.rs"]
    files = {}
    for name in sorted(names | set(approved)):
        path = ROOT / name
        if path.is_file():
            files[name] = hashlib.sha256(path.read_bytes()).hexdigest()
    for name in approved:
        target = AUDIT / "before" / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / name, target)
    (AUDIT / "baseline.json").write_text(json.dumps(dict(files=files, approved=approved), indent=2) + "\n")
    inputs = []
    for arch in range(3):
        for mode in range(4):
            for seed in range(4):
                for action in range(5):
                    for entry in range(3):
                        inputs.append(dict(fn="scenario", args=[json.dumps(dict(arch=arch, mode=mode, seed=seed, action=action, entry=entry), separators=(",", ":"))]))
    inputs.append(dict(fn="scenario", args=['{"arch":3,"mode":0,"seed":0,"action":0,"entry":0}']))
    for text in ('{"arch":-0,"mode":0,"seed":0,"action":0,"entry":0}', '{"arch":2,"arch":0,"mode":0,"seed":0,"action":0,"entry":0}', '{"arch":0.0,"mode":0,"seed":0,"action":0,"entry":0}'):
        inputs.append(dict(fn="scenario", args=[text]))
    (HERE / "inputs.jsonl").write_text("".join(json.dumps(row) + "\n" for row in inputs), encoding="utf-8")
    print(f"Preserved {len(files)} artifacts; {len(inputs)} requests", flush=True)


if __name__ == "__main__":
    main()
