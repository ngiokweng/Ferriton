"""Audit native handler IDs against Rust routing; this is not decoded-form conformance."""

import hashlib
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[2]


def numbers(expression):
    """Expand literal Rust match alternatives and inclusive ranges into instruction IDs."""
    result = set()
    for first, last in re.findall(r"(\d+)(?:\.\.=?(\d+))?", expression):
        result.update(range(int(first), int(last) + 1) if last else [int(first)])
    return result


def main():
    """Compare pinned C++ dispatch with the existing capability routing declarations."""
    base = ROOT / "rust/oracle-native/triton-pinned/src/libtriton"
    header = base / "includes/triton/aarch64Specifications.hpp"
    native_source = base / "arch/arm/aarch64/aarch64Semantics.cpp"
    header_text = header.read_text(encoding="utf-8")
    scope = header_text[header_text.index("enum instruction_e"):]
    scope = scope[:scope.index("};")]
    ids = {name: index for index, name in enumerate(re.findall(r"\b(ID_INS_[A-Z0-9_]+)\b(?=\s*(?:=\s*0)?\s*,)", scope))}
    text = native_source.read_text(encoding="utf-8")
    scope = text[text.index("exception_e AArch64Semantics::buildSemantics"):text.index("void AArch64Semantics::controlFlow_s")]
    native = {ids[name]: name for name in re.findall(r"case (ID_INS_[A-Z0-9_]+):", scope)}
    paths = [header, native_source]
    routing = {}
    for name in ("bitops", "arithmetic", "select", "comparison", "fields", "memory", "system"):
        path = ROOT / f"rust/arm-context-core/src/execution_{name}.rs"
        paths.append(path)
        source = path.read_text(encoding="utf-8")
        scope = source[source.index("fn supports"):]
        scope = scope[:scope.index("\n}")]
        routing[name] = numbers(re.search(r"matches!\(\s*kind,([\s\S]+?)\)", scope).group(1))
        if name == "system":
            scope = source[source.index("fn branches"):]
            scope = scope[:scope.index("\n}")]
            routing[name] |= numbers(re.search(r"matches!\(\s*kind,([\s\S]+?)\)", scope).group(1))
    path = ROOT / "rust/arm-context-core/src/execution.rs"
    paths.append(path)
    source = path.read_text(encoding="utf-8")
    routing["common"] = numbers(re.search(r"\|\| matches!\(\s*kind,([\s\S]+?)\)", source).group(1)) | {ids["ID_INS_NOP"]}
    path = ROOT / "rust/arm-context-core/src/execution_simd.rs"
    paths.append(path)
    routing["simd"] = numbers(re.search(r"matches!\(kind,([^\)]+)\)", path.read_text(encoding="utf-8")).group(1))
    covered = set().union(*routing.values())
    missing = {key: value for key, value in native.items() if key not in covered}
    assert not missing, missing
    receipt = dict(passed=True, native_dispatched_ids=len(native), rust_routed_ids=len(native.keys() & covered),
        missing=missing, handlers={str(key): value for key, value in sorted(native.items())},
        routing={key: sorted(value) for key, value in routing.items()},
        source_sha256={str(path.relative_to(ROOT)).replace("\\", "/"): hashlib.sha256(path.read_bytes()).hexdigest() for path in paths},
        limits="Static handler-ID routing only; finite native differential corpora establish the recorded decoded forms, not all encodings or arbitrary prepared operands.")
    (ROOT / "rust/aarch64-simd-integration/dispatch-inventory.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print({key: value for key, value in receipt.items() if key in ("passed", "native_dispatched_ids", "rust_routed_ids", "missing")})


if __name__ == "__main__":
    main()
