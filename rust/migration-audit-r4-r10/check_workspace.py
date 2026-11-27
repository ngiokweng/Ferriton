"""Run source-bound complete workspace and independent backend-matrix acceptance."""

import argparse
import hashlib
import importlib.util
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def main():
    """Reuse the proven checks, writing every receipt under this milestone only."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--phase", choices=("workspace", "features"), required=True)
    args = parser.parse_args()
    spec = importlib.util.spec_from_file_location("audit_current", HERE / "verify.py")
    current = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(current)
    checks = current.PREVIOUS
    checks.AUDIT = HERE / args.phase
    checks.AUDIT.mkdir(parents=True, exist_ok=True)
    pin = current.source_pin()
    pin[Path(__file__).relative_to(ROOT).as_posix()] = current.digest(Path(__file__))
    identity = hashlib.sha256(json.dumps(pin, sort_keys=True).encode()).hexdigest()
    checks.write(checks.AUDIT / "source-pin.json", dict(run_id=identity, source_sha256=pin))
    getattr(checks, args.phase)()
    after = current.source_pin()
    after[Path(__file__).relative_to(ROOT).as_posix()] = current.digest(Path(__file__))
    assert after == pin, "Sources changed during acceptance; rerun the affected phase"
    checks.write(checks.AUDIT / "accepted.json", dict(passed=True, run_id=identity, source_sha256=pin))
    print(f"Accepted {args.phase}: {identity}", flush=True)


if __name__ == "__main__":
    main()
