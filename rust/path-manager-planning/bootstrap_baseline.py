"""Seal the currently verified workspace before the PathManager plan update."""
import hashlib
import json
import os
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ORIGINAL = REPO.parent / "Triton"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
DLL_SHA = "1be976a3ebda552e0afdf56a2e632f75303bc0ca430ba0dd1cf1e49f062a2044"
MUTABLE = ("rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md",
           "rust/GLOSSARY.md", "rust/PORT_MAP.md")
EXCLUDED_PATHS = ("rust/path-manager-planning/", "rust/path-manager-plan.md",
                  "rust/reference/path_manager.py", "rust/research/path-manager-contracts.md")
EXCLUDED_DIRS = {".git", "target", "native-build", "__pycache__", ".pytest_cache", "node_modules"}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    assert subprocess.run(["git", "-C", str(ORIGINAL), "rev-parse", "HEAD"],
                          capture_output=True, text=True, check=True).stdout.strip() == PIN
    clean = subprocess.run(["git", "-C", str(ORIGINAL), "status", "--porcelain"],
                           capture_output=True, text=True, check=True).stdout
    assert not clean, clean

    recorded = {}
    for current, directories, files in os.walk(REPO):
        here = Path(current)
        relative_directory = here.relative_to(REPO).as_posix()
        if any(relative_directory == prefix.rstrip("/") or relative_directory.startswith(prefix)
               for prefix in EXCLUDED_PATHS):
            directories[:] = []
            continue
        directories[:] = sorted(name for name in directories if name not in EXCLUDED_DIRS)
        for name in sorted(files):
            path = here / name
            relative = path.relative_to(REPO).as_posix()
            if any(relative == prefix or relative.startswith(prefix) for prefix in EXCLUDED_PATHS):
                continue
            recorded[relative] = digest(path)

    prior = HERE / "before/rust"
    prior.mkdir(parents=True, exist_ok=True)
    for name in MUTABLE:
        target = REPO / name
        (prior / Path(name).name).write_bytes(target.read_bytes())

    source_lock = json.loads((REPO / "rust/source-lock.json").read_text(encoding="utf-8"))
    assert len(source_lock) == 39
    dll = ORIGINAL.parent / "Ferriton/rust/path-constraint-planning/native-build/Release/triton.dll"
    assert hashlib.sha256(dll.read_bytes()).hexdigest() == DLL_SHA
    output = {"checkpoint": "before PathManager native planning",
              "pinned_oracle": {"commit": PIN, "worktree_clean": True,
                                "dll_sha256": DLL_SHA},
              "source_lock_entries": len(source_lock),
              "mutable_checkpoint_docs": list(MUTABLE),
              "excluded_new_planning_paths": list(EXCLUDED_PATHS),
              "sha256": recorded}
    (HERE / "baseline.json").write_text(
        json.dumps(output, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"passed": True, "baseline_artifacts": len(recorded),
                      "pinned_source": PIN, "preserved_docs": list(MUTABLE)}, ensure_ascii=False))


if __name__ == "__main__":
    main()
