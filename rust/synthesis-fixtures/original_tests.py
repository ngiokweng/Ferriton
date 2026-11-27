"""Capture the original twelve AST-only synthesis assertions through the module seam."""

import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "rust/reference"))
from synthesis import scenario


def main():
    """Run the source-derived expression inputs and retain their original text assertions."""
    cases = json.loads((Path(__file__).parent / "original-expressions.json").read_text())
    for case in cases:
        result = json.loads(scenario(json.dumps(case["request"])))
        assert result["output"]["text"] == case["expected"]
    print(f"{len(cases)} original AST-only assertions passed")


if __name__ == "__main__":
    main()
