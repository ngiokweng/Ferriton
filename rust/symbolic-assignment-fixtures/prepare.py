"""Preserve the preceding milestone and prepare symbolic state injection cases."""

import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
AUDIT = ROOT / "rust/symbolic-assignment-integration"


def main():
    """Save entry bytes and emit a finite native workload matrix before Rust edits."""
    assert not (AUDIT / "baseline.json").exists()
    prior = json.loads((ROOT / "rust/context-taint-integration/baseline.json").read_text())
    names = set(prior["files"])
    excluded = {"before", "gated", "cache-before", "shadow-generated", "logs", "__pycache__", "target", ".rust-anything", "native-build", "replays"}
    for folder in ("context-taint-unit", "context-taint-fixtures", "context-taint-integration"):
        for path in (ROOT / "rust" / folder).rglob("*"):
            if path.is_file() and not excluded.intersection(path.parts) and path.suffix not in (".dll", ".pyd", ".log"):
                names.add(path.relative_to(ROOT).as_posix())
    approved = ["Cargo.toml", "Cargo.lock", "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/GLOSSARY.md", "rust/delivery-plan.md", "rust/arm-context-core/src/lib.rs"]
    files = {name: hashlib.sha256((ROOT / name).read_bytes()).hexdigest() for name in sorted(names | set(approved)) if (ROOT / name).is_file()}
    for name in approved:
        target = AUDIT / "before" / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / name, target)
    (AUDIT / "baseline.json").write_text(json.dumps(dict(files=files, approved=approved), indent=2) + "\n")
    inputs = []
    for arch in range(3):
        for mode in range(4):
            for seed in range(3):
                for action in range(6):
                    for hook in range(6):
                        for entry in range(2):
                            arg = dict(arch=arch, mode=mode, seed=seed, action=action, hook=hook, entry=entry)
                            inputs.append(dict(fn="scenario", args=[json.dumps(arg, separators=(",", ":"))]))
    for request in ('{"arch":3,"mode":0,"seed":0,"action":0,"hook":0,"entry":0}', '{"arch":-0,"mode":0,"seed":0,"action":0,"hook":0,"entry":0}', '{"arch":2,"arch":0,"mode":0,"seed":0,"action":0,"hook":0,"entry":0}', '{"arch":0.0,"mode":0,"seed":0,"action":0,"hook":0,"entry":0}'):
        inputs.append(dict(fn="scenario", args=[request]))
    (HERE / "inputs.jsonl").write_text("".join(json.dumps(row) + "\n" for row in inputs), encoding="utf-8")
    print(f"Preserved {len(files)} artifacts; {len(inputs)} native requests", flush=True)


if __name__ == "__main__":
    main()
