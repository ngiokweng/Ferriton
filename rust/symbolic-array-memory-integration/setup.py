"""Capture the approved pre-implementation workspace before scaffolding."""
from hashlib import sha256
import json
from pathlib import Path
import zipfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
PLANNING = REPO / "rust/symbolic-array-memory-planning"

def main():
    assert not (HERE / "baseline.json").exists(), "Keep the initial implementation baseline"
    old = json.loads((PLANNING / "baseline.json").read_text(encoding="utf-8"))
    assert all(sha256((REPO / p).read_bytes()).hexdigest() == h for p, h in old.items())
    paths = [REPO / p for p in old]
    paths += [p for p in PLANNING.iterdir() if p.is_file()]
    paths += [REPO / "rust" / p for p in (
        "symbolic-array-memory-plan.md", "research/symbolic-array-memory-contracts.md",
        "reference/symbolic_array_memory.py", "MAP.md", "DECISIONS.md", "HANDOFF.md", "PORT_MAP.md")]
    baseline = {p.relative_to(REPO).as_posix(): sha256(p.read_bytes()).hexdigest() for p in sorted(set(paths))}
    (HERE / "baseline.json").write_text(json.dumps(baseline, indent=2) + "\n", encoding="utf-8")
    with zipfile.ZipFile(HERE / "before.zip", "x", compression=zipfile.ZIP_DEFLATED) as archive:
        for path in baseline:
            if Path(path).suffix in {".rs", ".toml", ".lock", ".md"}:
                archive.write(REPO / path, path)
    print(f"Captured {len(baseline)} pre-implementation artifacts")

if __name__ == "__main__":
    main()
