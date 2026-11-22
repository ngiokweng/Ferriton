"""Run original Immediate and BitsVector test bodies and capture native calls."""
import importlib.util
import json
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "reference"))
from architecture_values import scenario
import triton

SOURCE = HERE.parents[1].parent / "Triton/src/testers/unittests"
rows = []


def load(name):
    spec = importlib.util.spec_from_file_location(name, SOURCE / (name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


module = load("test_immediate")
original = module.Immediate


def observed(value, size):
    result = original(value, size)
    request = json.dumps({"kind": "immediate", "ops": [{"op": "new", "value": value % (1 << 64), "size": size}]})
    state = json.loads(scenario(request))[0]["state"]
    assert (state["value"], state["size"], state["bits"], state["type"]) == (
        result.getValue(), result.getSize(), result.getBitSize(), result.getType())
    rows.append({"fn": "scenario", "args": [request]})
    return result


module.Immediate = observed
# The original fixture only creates a context; the value test bodies stay unchanged.
class ArmFixture:
    def __init__(self): self.native = triton.TritonContext(triton.ARCH.AARCH64)
    def setArchitecture(self, architecture): self.native.setArchitecture(triton.ARCH.AARCH64)


module.TritonContext = ArmFixture
suite = unittest.defaultTestLoader.loadTestsFromModule(module)
bitmodule = load("test_bitvector")


class ObservedRange:
    def __init__(self, high, low):
        request = json.dumps({"kind": "range", "ops": [{"op": "new", "high": high, "low": low}]})
        self.state = json.loads(scenario(request))[0]["state"]
        rows.append({"fn": "scenario", "args": [request]})

    def getHigh(self): return self.state["high"]
    def getLow(self): return self.state["low"]
    def getVectorSize(self): return self.state["bits"]
    def getMaxValue(self): return int(self.state["max"])


for name, high, low in (("TestRAXBitvector", 63, 0), ("TestCHBitvector", 15, 8), ("TestDLBitvector", 7, 0)):
    cls = getattr(bitmodule, name)
    cls.setUp = lambda self, high=high, low=low: setattr(self, "bv", ObservedRange(high, low))
    suite.addTests(unittest.defaultTestLoader.loadTestsFromTestCase(cls))
result = unittest.TextTestRunner(verbosity=1).run(suite)
assert result.wasSuccessful()
(HERE / "original-test-inputs.jsonl").write_text("".join(json.dumps(row) + "\n" for row in rows), encoding="utf-8")
report = {"tests_run": result.testsRun, "captured_calls": len(rows),
          "scope": "Unchanged Immediate test bodies with AArch64 context fixture; unchanged BitsVector accessor test bodies with explicit native ranges matching their fixtures.",
          "native_immediate_results_checked_against_adapter": True}
(HERE / "original-test-capture.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
print(json.dumps(report, indent=2))
