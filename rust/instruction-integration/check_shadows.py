"""Replay every generated shadow mode and per-unit kill switch."""
import importlib.util
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("_retained_shadow_checks", ROOT / "rust/path-constraint-integration/check_shadows.py")
retained = importlib.util.module_from_spec(spec)
spec.loader.exec_module(retained)
retained.UNITS = {"instruction": 1245, **retained.UNITS}
if __name__ == "__main__":
    print(json.dumps({unit: retained.check(unit) for unit in (sys.argv[1:] or retained.UNITS)}, indent=2))
