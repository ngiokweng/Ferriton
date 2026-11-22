"""Run nine unchanged original methods with the documented data fixture.

Native mode supplies --from-tests calls; --rust uses the shared Rust model.
No original x86 processing fixture or execution semantics is claimed.
"""
import importlib.util
import json
from pathlib import Path
import sys
import types

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path[:0] = [str(ROOT / "rust/reference"), str(ROOT / "rust/instruction-planning")]
spec = importlib.util.spec_from_file_location("_instruction_planning", ROOT / "rust/instruction-planning/verify.py")
planning = importlib.util.module_from_spec(spec)
spec.loader.exec_module(planning)
if "--rust" in sys.argv:
    sys.path.insert(0, str(ROOT / "rust/instruction-unit/python"))
    from ferriton_instruction import scenario
else:
    from instruction import scenario

planning._oracle = types.SimpleNamespace(
    scenario=lambda ops: json.loads(scenario(json.dumps({"ops": ops}, ensure_ascii=False)))
)
planning.scenario = scenario
report = planning.original_methods()
report["backend"] = "Rust shared model" if "--rust" in sys.argv else "pinned native Triton"
report["malformed_requests_rejected"] = planning.transport_checks()
print(json.dumps(report, ensure_ascii=False, indent=2))
