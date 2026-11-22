"""Replay the untouched upstream method calls through the recorder's export."""

import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
sys.path.insert(0, str(REPO / "rust/reference"))
from ast_foundation import scenario


def test_captured_native_calls():
    observations = HERE / "observations.jsonl"
    cases = [
        json.loads(line)
        for line in observations.read_text(encoding="utf-8").splitlines()
        if line and json.loads(line)["area"] == "original-tests"
    ]
    assert cases
    for case in cases:
        request = json.dumps(
            case["request"], ensure_ascii=False, separators=(",", ":")
        )
        actual = json.loads(scenario(request))
        assert actual == case["result"], case["name"]
