"""Restore a damaged shared corpus only from independently sealed exact bytes."""

import hashlib
import json
import os
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/engine-lifecycle-integration"
WANTED = "8df6e77d069594677cfdb4ee1b6037e9a3707ffa0f0c71e74d3bc9c8f6bbafc1"
DAMAGED = "0b50618e6acac634a3c1aa3b8e4c553dd2940e8b80c2a96d81a13802554508a2"


def sha(raw):
    """Return the exact byte fingerprint of a corpus or archived before-image."""
    return hashlib.sha256(raw).hexdigest()


def main():
    """Archive anomalous bytes and restore the original shared file in place."""
    destination = ROOT / "rust/memory-area-symbolization-unit/cases.jsonl"
    copies = [ROOT / f"rust/{name}/native-build/map-crates/memory-area-symbolization-unit/cases.jsonl"
              for name in ("memory-area-symbolization-integration", "memory-disassembly-integration", "memory-concretization-integration")]
    originals = [path.read_bytes() for path in copies]
    assert all(sha(raw) == WANTED and raw == originals[0] for raw in originals)
    assert all(not os.path.samefile(destination, path) for path in copies)
    expected = originals[0]
    baseline = json.loads((AUDIT / "baseline.json").read_text(encoding="utf-8"))
    assert baseline["files"][destination.relative_to(ROOT).as_posix()] == WANTED
    seal = json.loads((ROOT / "rust/memory-area-symbolization-integration/recording.json").read_text(encoding="utf-8"))
    assert WANTED in json.dumps(seal)
    before = destination.read_bytes()
    assert sha(before) == DAMAGED
    archive = AUDIT / "integrity-incident/cases-before-repair.jsonl.bin"
    archive.parent.mkdir(parents=True, exist_ok=True)
    if archive.exists():
        assert archive.read_bytes() == before
    else:
        archive.write_bytes(before)
    prior_lines, original_lines = before.splitlines(keepends=True), expected.splitlines(keepends=True)
    assert len(prior_lines) == len(original_lines)
    changed = [dict(line=index + 1, before_sha256=sha(left), sealed_sha256=sha(right),
                    before_size=len(left), sealed_size=len(right))
               for index, (left, right) in enumerate(zip(prior_lines, original_lines)) if left != right]
    aliases = [ROOT / name for name in baseline["files"] if os.path.samefile(destination, ROOT / name)]
    # Replacing the directory entry would strand damaged aliases; overwrite the shared inode.
    with destination.open("r+b") as stream:
        stream.write(expected)
        stream.truncate()
        stream.flush()
        os.fsync(stream.fileno())
    assert all(path.read_bytes() == expected for path in aliases)
    receipt = dict(passed=True, expected_sha256=WANTED, anomalous_sha256=DAMAGED,
                   independent_backups=[p.relative_to(ROOT).as_posix() for p in copies],
                   archived_before=archive.relative_to(ROOT).as_posix(),
                   restored_baseline_aliases=[p.relative_to(ROOT).as_posix() for p in aliases],
                   changed_lines=changed, expected_outputs_edited=False,
                   cause="Undetermined; exact sealed bytes restored without reconstructing expected outputs.")
    (AUDIT / "integrity-repair.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(receipt, indent=2), flush=True)


if __name__ == "__main__":
    main()
