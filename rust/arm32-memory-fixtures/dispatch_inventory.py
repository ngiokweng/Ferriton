"""Inventory remaining native ARM32 handlers without equating routing with conformance."""

import hashlib
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[2]


def numbers(pattern):
    """Expand integer alternatives and inclusive ranges from a Rust match pattern."""
    result = set()
    for a, b in re.findall(r"(\d+)(?:\.\.=\s*(\d+))?", pattern):
        result.update(range(int(a), int(b or a) + 1))
    return result


def main():
    """Compare the native dispatch switch to existing ARM32 routes and record the open IDs."""
    native = ROOT / "rust/oracle-native/triton-pinned/src/libtriton"
    paths = [native / "includes/triton/arm32Specifications.hpp", native / "arch/arm/arm32/arm32Semantics.cpp"]
    source = paths[0].read_text(encoding="utf-8")
    source = source[source.index("enum instruction_e"):]
    source = source[:source.index("};")]
    ids = {name: i for i, name in enumerate(re.findall(r"\b(ID_INS_[A-Z0-9_]+)\b(?=\s*(?:=\s*0)?\s*,)", source))}
    source = paths[1].read_text(encoding="utf-8")
    source = source[source.index("exception_e Arm32Semantics::buildSemantics"):source.index("inline triton::ast::SharedAbstractNode Arm32Semantics::buildConditionalSemantics")]
    dispatched = {ids[name]: name for name in re.findall(r"case (ID_INS_[A-Z0-9_]+):", source)}
    path = ROOT / "rust/arm-context-core/src/execution_arm32.rs"
    paths.append(path)
    source = path.read_text(encoding="utf-8")
    routed = numbers(re.search(r"if !matches!\(kind,([^\)]+)\)", source).group(1))
    routed |= {ids["ID_INS_NOP"], ids["ID_INS_HINT"]}
    for name in ("fields", "memory"):
        path = ROOT / f"rust/arm-context-core/src/execution_arm32_{name}.rs"
        paths.append(path)
        source = path.read_text(encoding="utf-8")
        routed |= numbers(re.search(r"matches!\(kind,([^\)]+)\)", source).group(1))
    missing = {str(key): name for key, name in sorted(dispatched.items()) if key not in routed}
    assert set(missing.values()) == {"ID_INS_" + name for name in ("ADR", "LDM", "POP", "PUSH", "STM", "STMIB", "TBB", "TBH",
        "PKHBT", "PKHTB", "SMLABB", "SMLABT", "SMLATB", "SMLATT", "UMAAL")}, missing
    result = dict(passed=True, native_dispatched_ids=len(dispatched), rust_routed_ids=len(dispatched.keys() & routed),
        missing=missing, source_sha256={str(path.relative_to(ROOT)).replace("\\", "/"): hashlib.sha256(path.read_bytes()).hexdigest() for path in paths},
        limits="Static native handler routing; finite recorded forms and native errors define behavioral coverage.")
    (ROOT / "rust/arm32-memory-integration/arm32-dispatch-inventory.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(result)


if __name__ == "__main__":
    main()
