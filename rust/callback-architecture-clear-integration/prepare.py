"""Prepare the approved ADR-090 bridge and preserve the initial workspace boundary."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def main():
    """Archive approved before-images, scaffold the reference, and record native cases."""
    assert sys.version.split()[0] == "3.14.6"
    approved = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/lib.rs",
                "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md"]
    names = {name.decode("utf-8") for name in subprocess.check_output(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"], cwd=ROOT).split(b"\0") if name}
    names = sorted(name for name in names if not name.startswith("rust/callback-architecture-clear-integration/"))
    files = {name: sha256((ROOT / name).read_bytes()).hexdigest() for name in names if (ROOT / name).is_file()}
    assert not (HERE / "baseline.json").exists(), "Preparation must not reseal an existing baseline."
    for name in approved:
        path = HERE / "before" / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes((ROOT / name).read_bytes())
    (HERE / "baseline.json").write_text(json.dumps(dict(files=files, approved=approved), indent=2) + "\n", encoding="utf-8", newline="\n")
    source = (ROOT / "rust/callback-architecture-clear-planning/adapter/callback_architecture_clear.py").read_text(encoding="utf-8")
    source = source.replace('/ "native-build/Release/', '/ "callback-architecture-clear-planning/native-build/Release/')
    source = source.replace('"""Return complete native rows for a strict request, or the malformed-request result."""',
                            '"""Return scoped-clear rows, projecting native-only exclusive probes from valid output."""')
    old = '    return _observer()(arch, kind, failure, clears, position, nesting, thumb, lea).decode("utf-8")'
    new = '''    result = json.loads(_observer()(arch, kind, failure, clears, position, nesting, thumb, lea).decode("utf-8"))
    # ArmContext has no tag observer; keep this probe in the frozen native evidence only.
    if isinstance(result, list):
        for row in result:
            if isinstance(row, dict):
                del row["exclusive"]
    return json.dumps(result, separators=(",", ":"))'''
    assert source.count(old) == 1
    reference = ROOT / "rust/reference/callback_architecture_clear.py"
    reference.write_text(source.replace(old, new), encoding="utf-8", newline="\n")
    map_path = ROOT / "rust/MAP.md"
    current = map_path.read_text(encoding="utf-8")
    claim = ("ADR-091 implementation of approved ADR-090 is claimed by\n"
             "`codex-callback-architecture-clear-2026-11-24` (in progress).\n"
             "The user approved this one scoped delegate with \"是\". Frozen planning\n"
             "and the initial workspace boundary remain preserved.\n\n")
    map_path.write_text(current.replace("# Triton Rust port map\n\n", "# Triton Rust port map\n\n" + claim, 1), encoding="utf-8", newline="\n")
    commands = [
        ("analysis", ["rust-anything", "analyze", ROOT / "rust/reference", "--lang", "python", "--json"]),
        ("bridge", ["rust-anything", "bridge", ROOT / "rust/reference", "callback_architecture_clear.py",
                    "--out", ROOT / "rust/callback-architecture-clear-unit", "--name", "ferriton-callback-architecture-clear"]),
        ("record", ["rust-anything", "record", ROOT / "rust/callback-architecture-clear-unit", "--inputs",
                    ROOT / "rust/callback-architecture-clear-planning/inputs.jsonl"]),
    ]
    for name, args in commands:
        result = subprocess.run(list(map(str, args)), cwd=ROOT, capture_output=True, encoding="utf-8", errors="replace", timeout=600)
        logs = HERE / "logs"
        logs.mkdir(exist_ok=True)
        (logs / (name + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
        if result.returncode:
            raise RuntimeError((result.stdout + result.stderr)[-6000:])
        print(name + " passed", flush=True)


if __name__ == "__main__":
    main()
