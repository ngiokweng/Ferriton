"""Generate compact Rust oracle constants from the exact pinned native table, without random inputs."""

from pathlib import Path
import re


def main():
    """Write the native 760 entries and numeric map keys into production Rust data."""
    root = Path(__file__).resolve().parents[2]
    native = root / "rust/oracle-native/triton-pinned/src/libtriton"
    table = (native / "engines/synthesis/oracleTable.cpp").read_text(encoding="utf-8")
    enums = (native / "includes/triton/astEnums.hpp").read_text(encoding="utf-8")
    values = {name: int(value) for name, value in re.findall(r"(\w+_NODE)\s*=\s*(\d+)", enums)}
    lines = ["//! Exact Triton oracle data (Apache-2.0), generated from the pinned oracleTable.cpp.",
             "use super::{OracleTables, UnaryEntry, BinaryEntry};", "use std::collections::BTreeMap;",
             "pub(super) fn tables() -> OracleTables {", "OracleTables { unary: BTreeMap::from(["]
    count = 0
    sections = re.findall(r"triton::ast::(\w+_NODE),\s*\{(.*?)\n\s*\}\s*\n\s*\}", table, re.S)
    for kind in ("Unary", "Binary"):
        if kind == "Binary": lines.append("]), binary: BTreeMap::from([")
        for name, body in sections:
            entries = re.findall(kind + r"Entry\(([^)]+)\)", body)
            if not entries: continue
            assert len(entries) == 40
            count += len(entries)
            lines.append(f"({values[name]}, [")
            lines.extend(f"({entry})," for entry in entries)
            fields = "bits, x, r" if kind == "Unary" else "bits, x, y, r"
            lines.append(f"].map(|({fields})| {kind}Entry {{ {fields} }})),")
    assert count == 760
    lines += ["]) }", "}"]
    (root / "rust/synthesis-core/src/oracle_data.rs").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"Generated {count} original oracle entries")


if __name__ == "__main__":
    main()
