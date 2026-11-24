"""Archive ADR-082's boundary and record the approved native mode-control unit."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
UNIT = ROOT / "rust/callback-mode-unit"
PLAN = ROOT / "rust/callback-mode-planning"
APPROVED = ("Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/lib.rs",
            "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md")


def save(path, value):
    """Save an immutable initial receipt, rejecting replacement of prior evidence."""
    content = (json.dumps(value, indent=2) + "\n").encode("utf-8")
    if path.exists():
        assert path.read_bytes() == content, path
    else:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(content)


def run(*args, log):
    """Execute one preparation command and retain its complete output for review."""
    result = subprocess.run(list(map(str, args)), cwd=ROOT, capture_output=True,
                            encoding="utf-8", errors="replace", timeout=1800)
    logs = HERE / "logs"
    logs.mkdir(exist_ok=True)
    (logs / f"{log}.log").write_text(result.stdout + result.stderr, encoding="utf-8")
    if result.returncode:
        raise RuntimeError((result.stdout + result.stderr)[-6000:])
    return result.stdout


def snapshot():
    """Capture every existing file and exact approved before-images before any migration edit."""
    assert not (HERE / "baseline.json").exists(), "Initial boundary is already captured."
    names = subprocess.check_output(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "-z"], cwd=ROOT
    ).decode("utf-8").split("\0")
    files = {}
    for name in sorted(set(filter(None, names))):
        if name.startswith("rust/callback-mode-integration/"):
            continue
        path = ROOT / name
        if path.is_file():
            content = path.read_bytes()
            files[name] = sha256(content).hexdigest()
            if name in APPROVED:
                before = HERE / "before" / name
                before.parent.mkdir(parents=True, exist_ok=True)
                before.write_bytes(content)
    save(HERE / "baseline.json", {"files": files, "approved": list(APPROVED)})
    print(f"Captured {len(files)} existing files and {len(APPROVED)} approved before-images.", flush=True)


def record():
    """Copy only the observer path, bridge one unit, and freeze native recordings before coding."""
    assert sys.version.split()[0] == "3.14.6", "Use retained isolated Python 3.14.6."
    reference = ROOT / "rust/reference/callback_mode.py"
    content = (PLAN / "adapter/callback_mode.py").read_text(encoding="utf-8").replace(
        '/ "native-build/Release/', '/ "callback-mode-planning/native-build/Release/'
    )
    if reference.exists():
        assert reference.read_text(encoding="utf-8") == content
    else:
        reference.write_text(content, encoding="utf-8", newline="\n")
    if not UNIT.exists():
        analysis = json.loads(run("rust-anything", "analyze", reference.parent, "--lang", "python", "--json", log="analysis"))
        save(HERE / "analysis.json", analysis)
        run("rust-anything", "bridge", reference.parent, "callback_mode.py", "--name", "ferriton-callback-mode",
            "--out", UNIT, log="bridge")
    assert not (UNIT / "cases.jsonl").exists(), "Do not replace a recording."
    text = run("rust-anything", "record", UNIT, "--inputs", PLAN / "inputs.jsonl", log="record")
    count = len((UNIT / "cases.jsonl").read_text(encoding="utf-8").splitlines())
    save(HERE / "record-result.json", {"output": text, "cases": count, "frozen_inputs": 2572})
    names = ("rust-anything.json", "recorded-from.json", "cases.jsonl", "src/lib.rs",
             "python/ferriton_callback_mode/__init__.py")
    hashes = {
        (UNIT / name).relative_to(ROOT).as_posix(): sha256((UNIT / name).read_bytes()).hexdigest()
        for name in names
    }
    for path in (UNIT / "build.rs", reference):
        if path.exists():
            hashes[path.relative_to(ROOT).as_posix()] = sha256(path.read_bytes()).hexdigest()
    save(HERE / "recording.json", {"sha256": hashes, "cases": count, "frozen_inputs": 2572})
    (HERE / "recorded-manifest.json").write_bytes((UNIT / "rust-anything.json").read_bytes())
    print(text, flush=True)


if __name__ == "__main__":
    {"snapshot": snapshot, "record": record}[sys.argv[1]]()
