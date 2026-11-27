"""Collect source-derived ARM form inputs before observing or changing their semantics."""

import importlib.util
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def main():
    """Write unique executable instruction samples with original provenance and decoder metadata."""
    path = ROOT / "rust/arm-instruction-forms-planning/inventory.py"
    spec = importlib.util.spec_from_file_location("form_inventory", path)
    survey = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(survey)
    sys.path.insert(0, str(ROOT / "rust/reference"))
    from aarch64_dataflow import _native
    t, _directory = _native()
    programs, skipped, keys, inputs = [], [], {}, set()
    for row in [*survey.fixture_inputs(inputs), *survey.upstream_inputs(inputs)]:
        if len(bytes.fromhex(row["code"])) not in (2, 4):
            skipped.append(row | {"reason": "Literal data table, not one ARM instruction"})
            continue
        if row["arch"] == "arm32" and len(bytes.fromhex(row["code"])) == 2:
            row["thumb"] = True
        arch = "aarch64" if row["arch"] == "aarch64" else ("thumb" if row["thumb"] else "arm")
        key = (arch, row["code"])
        if key in keys:
            programs[keys[key]]["origins"].append({k: row[k] for k in ("origin", "label", "line") if k in row})
            continue
        shape, sample = survey.decode(t, row)
        program = {"arch": arch, "code": [row["code"]], "name": row["label"],
                   "native_id": shape["id"] if shape else None, "shape": shape,
                   "origins": [{k: row[k] for k in ("origin", "label", "line") if k in row}]}
        keys[key] = len(programs)
        programs.append(program)
    (HERE / "programs.json").write_text(json.dumps(programs, indent=2) + "\n", encoding="utf-8")
    (HERE / "excluded-data.json").write_text(json.dumps(skipped, indent=2) + "\n", encoding="utf-8")
    print(f"Collected {len(programs)} unique decoded/raw instruction inputs; {len(skipped)} data-table tuples excluded")


if __name__ == "__main__":
    main()
