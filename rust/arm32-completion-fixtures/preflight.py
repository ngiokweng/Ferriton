"""Probe native inputs in deterministic order before recording the bounded corpus."""

import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "rust/reference"))
from arm32_completion import scenario


def main():
    """Print progress so a native process failure names the exact unrecorded request."""
    for line in (Path(__file__).parent / "inputs.jsonl").read_text(encoding="utf-8").splitlines():
        request = json.loads(line)["args"][0]
        print(request, flush=True)
        try:
            scenario(request)
        except Exception as caught:
            print(type(caught).__name__ + ": " + str(caught), flush=True)


if __name__ == "__main__":
    main()
