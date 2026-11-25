"""Revalidate the final source-read ordering against the complete rebuilt workspace."""

import importlib.util
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
VERIFY = ROOT / "rust/aarch64-arithmetic-unit/verify.py"


def main():
    """Replay retained Rust corpora after the final source-order review and rebuild."""
    subprocess.run([sys.executable, str(VERIFY), "--phase", "workspace"], check=True)
    spec = importlib.util.spec_from_file_location("f4b_final_review", VERIFY)
    verifier = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(verifier)
    retained = verifier.read(verifier.AUDIT / "retained.json")
    results = {}
    # This process loads DLLs only after all compilation is complete, then exits
    # before the unit gate and benchmark can compile again.
    helper = verifier.legacy()
    for unit in verifier.units():
        if unit == verifier.UNIT:
            continue
        name = unit.name.removesuffix("-unit").replace("-", "_")
        count = helper.rust_replay(unit)
        assert count == retained["replays"][name]["native"]
        results[name] = count
    assert len(results) == retained["adapters"]
    verifier.write(verifier.AUDIT / "final-rust-replay.json", dict(
        passed=True, adapters=len(results), cases=sum(results.values()), replays=results,
        source_sha256={name: verifier.digest(ROOT / name) for name in (
            "rust/arm-context-core/src/execution_arithmetic.rs", "rust/arm-context-core/src/execution.rs")}))
    print(json.dumps(dict(final_rust_adapters=len(results), cases=sum(results.values()))))


if __name__ == "__main__":
    main()
