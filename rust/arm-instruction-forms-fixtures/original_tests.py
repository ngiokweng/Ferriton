"""Run unchanged original ARM suites and capture actual concrete XTN calls as form inputs."""

import importlib
import json
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
AUDIT = ROOT / "rust/arm-instruction-forms-integration"


def main():
    """Capture original calls once, or verify their native postconditions through rebuilt Rust."""
    sys.path.insert(0, str(ROOT / "rust/reference"))
    from arm_instruction_forms import _registers
    from aarch64_dataflow import _native
    t, _directory = _native()
    sys.path.insert(0, str(ROOT / "rust/oracle-native/triton-pinned/src/testers/unittests"))
    xtn = importlib.import_module("test_aarch64_xtn")
    captured = []

    class Proxy:
        """Forward original Context calls and snapshot the actual concrete test inputs/results."""
        def __init__(self, *args):
            self.owner = t.TritonContext(*args)

        def __getattr__(self, name):
            return getattr(self.owner, name)

        def processing(self, instruction):
            before = {name: str(self.owner.getConcreteRegisterValue(getattr(self.owner.registers, name), False))
                      for name in _registers("aarch64")}
            fault = self.owner.processing(instruction)
            after = {name: str(self.owner.getConcreteRegisterValue(getattr(self.owner.registers, name), False))
                     for name in _registers("aarch64") if name != "pc"}
            captured.append({"code": instruction.getOpcode().hex(), "before": before, "after": after, "fault": fault})
            return fault

    xtn.TritonContext = Proxy
    suite = unittest.TestSuite(xtn.TestAArch64Xtn(name) for name in ("test_issue_1435", "test_concrete"))
    result = unittest.TextTestRunner(verbosity=1).run(suite)
    assert result.wasSuccessful() and not result.skipped and len(captured) == 19
    xtn.TritonContext = t.TritonContext
    suite = unittest.TestSuite(xtn.TestAArch64Xtn(name) for name in ("test_symbolic", "test_taint"))
    exclusive = importlib.import_module("test_exclusive_memory_access")
    suite.addTests(unittest.defaultTestLoader.loadTestsFromModule(exclusive))
    additional = unittest.TextTestRunner(verbosity=1).run(suite)
    assert additional.wasSuccessful() and not additional.skipped and additional.testsRun == 4
    if "--capture" in sys.argv:
        initial = AUDIT / "before-original-tests/rust/arm-instruction-forms-fixtures/programs.json"
        programs = json.loads(initial.read_text(encoding="utf-8"))
        for row in captured:
            row["program"] = len(programs)
            programs.append({"arch": "aarch64", "code": [row["code"]], "name": "Actual original XTN test call", "native_id": t.OPCODE.AARCH64.XTN,
                             "registers": row["before"], "origins": [{"origin": "actual-original-test-call", "suite": "test_aarch64_xtn"}]})
        (HERE / "programs.json").write_text(json.dumps(programs, indent=2) + "\n", encoding="utf-8")
        (HERE / "original-calls.json").write_text(json.dumps(captured, indent=2) + "\n", encoding="utf-8")
        print(f"Captured {len(captured)} actual calls from six passing original tests")
        return
    recorded = json.loads((HERE / "original-calls.json").read_text(encoding="utf-8"))
    assert captured == [{k: v for k, v in row.items() if k != "program"} for row in recorded]
    sys.path.insert(0, str(HERE))
    from devcheck import rust_module
    rust = rust_module()
    for row in recorded:
        for entry in range(6):
            output = json.loads(rust.scenario(json.dumps(dict(program=row["program"], seed=0, mode=0, entry=entry, hook=0))))
            assert output["error"] is None and output["faults"] == [row["fault"]]
            assert {name: output["registers"][name][0] for name in row["after"]} == row["after"]
    receipt = dict(passed=True, original_tests=6, skipped=0, actual_captured_calls=19, rust_caller_replays=114,
                   note="Original tests run unchanged; all concrete call register postconditions replay on every Rust caller. Address-specific PC assertions remain in the original suite and independent exact form recordings.")
    (AUDIT / "original-tests.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(receipt)


if __name__ == "__main__":
    main()
