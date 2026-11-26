"""Run the focused generated build and exact differential replay."""

import importlib.util
import json
from pathlib import Path


def main():
    """Persist tool output in this capability's evidence directory."""
    root = Path(__file__).resolve().parents[2]
    spec = importlib.util.spec_from_file_location("explicit_verify", root / "rust/explicit-callback-unit/verify.py")
    verifier = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(verifier)
    verifier.preserve()
    m, _ = verifier.load()
    print(m.run("rust-anything", "build", verifier.UNIT, log="build"), flush=True)
    try:
        output = m.run("rust-anything", "diff", verifier.UNIT, "--json", log="diff")
    except RuntimeError:
        output = (verifier.AUDIT / "logs/diff.log").read_text(encoding="utf-8")
    result = json.loads(output)
    verifier.write(verifier.AUDIT / "diff.json", result)
    print(json.dumps(result)[:6000], flush=True)


if __name__ == "__main__":
    main()
