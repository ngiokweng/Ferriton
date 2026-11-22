"""Run unchanged original getter methods with the documented direct-native fixture.

--rust selects the new verification module; x86 setUp/manager/solver are not run.
The native mode also supplies --from-tests calls to rust-anything record.
"""
import importlib.util
import json
from pathlib import Path
import sys
import types

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path[:0] = [str(ROOT / "rust/reference"), str(ROOT / "rust/path-constraint-planning")]
spec = importlib.util.spec_from_file_location("_pc_planning", ROOT / "rust/path-constraint-planning/verify.py")
planning = importlib.util.module_from_spec(spec)
spec.loader.exec_module(planning)
if "--rust" in sys.argv:
    sys.path.insert(0, str(ROOT / "rust/path-constraint-unit/python"))
    from ferriton_path_constraint import scenario
else:
    from path_constraint import scenario

planning._oracle = types.SimpleNamespace(
    scenario=lambda ops: json.loads(scenario(json.dumps({"ops": ops}, ensure_ascii=False)))
)
planning.scenario = scenario
report = planning.original_methods()
report["backend"] = "Rust shared model" if "--rust" in sys.argv else "pinned native Triton"
report["malformed_requests_rejected"] = planning.transport_checks()
print(json.dumps(report, ensure_ascii=False, indent=2))
