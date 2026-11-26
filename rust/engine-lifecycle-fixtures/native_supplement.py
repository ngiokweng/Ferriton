"""Independently verify native ownership and callback invariants used by Rust tests."""

import hashlib
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def observe():
    """Exercise native displaced owners, partial transplant, decoder and suppression rules."""
    sys.path.insert(0, str(ROOT / "rust/reference"))
    from engine_lifecycle import _observer
    from aarch64_dataflow import _native
    t, _ = _native()
    native = _observer()
    result = {}
    for arch in (t.ARCH.AARCH64, t.ARCH.ARM32):
        owner = t.TritonContext(arch)
        reg = owner.getRegister("x0" if arch == t.ARCH.AARCH64 else "r0")
        width = reg.getBitSize()
        owner.setConcreteRegisterValue(reg, 37, False)
        owner.symbolizeRegister(reg, "old_owner")
        native.control(owner, "init")
        fresh = owner.newSymbolicVariable(width, "new_owner")
        reused = owner.getAstContext().variable(fresh)
        assert str(reused) == "old_owner"
        owner.setConcreteVariableValue(fresh, 9)
        assert reused.evaluate() == 9
        native.control(owner, "init")
        narrow = owner.newSymbolicVariable(8, "narrow")
        try: owner.getAstContext().variable(narrow)
        except Exception as error: mismatch = str(error)
        else: raise AssertionError("Native variable size mismatch disappeared")
        assert mismatch == "AstContext::variable(): Missmatching variable size."
        result[str(arch)] = [str(reused), reused.evaluate(), mismatch]

    owner = t.TritonContext(t.ARCH.ARM32)
    calls = []
    memory = t.MemoryAccess(0x1000, 1)
    owner.initLeaAst(memory)
    def remove(owner, memory):
        """Delete engines after a memory hook but before its native LEA refresh."""
        calls.append(memory.getAddress())
        native.control(owner, "remove")
    owner.addCallback(t.CALLBACK.GET_CONCRETE_MEMORY_VALUE, remove)
    try: owner.getConcreteMemoryValue(memory)
    except Exception as error: missing = str(error)
    else: raise AssertionError("Native LEA refresh did not check the missing engine")
    assert missing == "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first."
    native.control(owner, "init")
    owner.getConcreteMemoryValue(0x1000)
    assert calls == [memory.getAddress()], calls
    result["lea"] = [calls, missing]

    owner = t.TritonContext(t.ARCH.ARM32)
    owner.setThumb(True)
    it = t.Instruction(bytes.fromhex("08bf"))
    owner.disassembly(it)
    native.control(owner, "remove")
    native.control(owner, "init")
    inst = t.Instruction(bytes.fromhex("0120"))
    owner.disassembly(inst)
    assert inst.getCodeCondition() != 0
    result["it"] = [inst.getDisassembly(), inst.getCodeCondition()]
    empty = t.TritonContext()
    register = owner.getRegister("r0")
    guards = []
    for operation in (empty.getSymbolicExpressions, empty.getSymbolicVariables, lambda: empty.getSymbolicRegister(register), lambda: empty.isRegisterSymbolized(register)):
        try: operation()
        except Exception as error: guards.append(str(error))
        else: raise AssertionError("Native missing-engine guard disappeared")
    assert guards == [missing] * 4
    result["guards"] = guards
    return result


def main():
    """Repeat the native supplement twice and seal its independent observations."""
    rows = observe()
    assert rows == observe() == observe()
    paths = [Path(__file__), HERE / "native-build/Release/_engine_lifecycle_oracle.pyd"]
    value = dict(passed=True, native_repeats=2, observations=rows, sha256={p.relative_to(ROOT).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in paths})
    path = ROOT / "rust/engine-lifecycle-integration/native-supplement.json"
    path.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(rows), flush=True)


if __name__ == "__main__": main()
