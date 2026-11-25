"""Build and diff the capability while retaining full diagnostic output."""

import importlib.util
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main():
    """Report exact counts and compact mismatch context without changing recordings."""
    spec = importlib.util.spec_from_file_location("f4d_dev_verifier", ROOT / "rust/aarch64-comparison-unit/verify.py")
    verifier = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(verifier)
    verifier.run("rust-anything", "build", verifier.UNIT, log="dev-build")
    result = json.loads(verifier.run("rust-anything", "diff", verifier.UNIT, "--json", log="dev-diff"))
    verifier.write(verifier.AUDIT / "dev-diff.json", result)
    print(json.dumps({k: v for k, v in result.items() if k != "mismatches"}, ensure_ascii=False)[:3000])
    for mismatch in result.get("mismatches", [])[:2]:
        print(json.dumps(mismatch, ensure_ascii=False)[:4500])


if __name__ == "__main__":
    main()
