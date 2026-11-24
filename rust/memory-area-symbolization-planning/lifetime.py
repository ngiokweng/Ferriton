"""Check loop-local variable release independently against the immutable native matrix."""

import json
from pathlib import Path

from verify import digest, freeze, read_lines


def main():
    """Assert expected owner lifetimes across iterations, freezing a separate finite receipt."""
    here = Path(__file__).resolve().parent
    scenarios = assertions = 0
    for case in read_lines(here / "observations.jsonl"):
        if case["ok"] == '"invalid request"':
            continue
        request = json.loads(case["args"][0])
        if not isinstance(request, dict) or request.get("mode") not in ("replace", "wrong_width"):
            continue
        if request["storage"] not in ("bitvector", "aligned"):
            continue
        rows = json.loads(case["ok"])
        selected = request["position"]
        variable = request["prepopulate"] * 3 + selected
        variable_ids = next(row[3] for row in rows if row[0] == "after")
        expected_live = request["storage"] == "aligned"
        assert (variable in variable_ids) == expected_live, request
        assertions += 1
        if selected < 2:
            next_read = [i for i, row in enumerate(rows) if row[0] == "read" and row[2] == 0][selected + 1]
            snapshot = rows[next_read + 1]
            assert snapshot[0] == "read-state", request
            assert (variable in snapshot[3]) == expected_live, request
            assertions += 2
        # No range-level result keeps a replaced variable alive after return.
        released = [row[1] for row in rows if row[0] == "released-variable"]
        assert (variable in released) == expected_live, request
        assertions += 1
        scenarios += 1
    assert scenarios == 192
    result = {"scenarios": scenarios, "independent_lifetime_assertions": assertions,
              "frozen_observations_sha256": digest(here / "observations.jsonl"),
              "validator_sha256": digest(Path(__file__)),
              "boundary": "Independent checks of selected variable lifetime in already-repeated non-array native rows; no additional inputs, Rust unit or gate."}
    freeze("lifetime-results.json", result)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
