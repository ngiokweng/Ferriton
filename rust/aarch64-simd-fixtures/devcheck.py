"""Build and exactly replay SIMD cases, retaining compact structural mismatch paths."""

import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/aarch64-simd-integration"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def main():
    """Save complete CLI diagnostics and print only the first divergent observations."""
    os.environ["PYO3_PYTHON"] = sys.executable
    for command in ("build", "diff"):
        args = [str(TOOL), command, str(ROOT / "rust/aarch64-simd-unit")]
        if command == "diff":
            args.append("--json")
        result = subprocess.run(args, cwd=ROOT, capture_output=True, encoding="utf-8", errors="replace")
        (AUDIT / ("dev-" + command + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
        if result.returncode:
            raise RuntimeError((result.stdout + result.stderr)[-5000:])
    value = json.loads(result.stdout)
    (AUDIT / "dev-diff.json").write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")
    print({k: v for k, v in value.items() if k != "mismatches"})
    for mismatch in value.get("mismatches", [])[:2]:
        print(json.dumps(mismatch, ensure_ascii=False)[:6000])


if __name__ == "__main__":
    main()
