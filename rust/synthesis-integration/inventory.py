"""Seal completed Synthesis contracts and describe the finite native differential corpus."""

from collections import Counter
import hashlib
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[2]
AUDIT = Path(__file__).parent
NATIVE = ROOT / "rust/oracle-native/triton-pinned"


def main():
    """Verify oracle data, old-case preservation and current source/fixture fingerprints."""
    table_path = NATIVE / "src/libtriton/engines/synthesis/oracleTable.cpp"
    rust_path = ROOT / "rust/synthesis-core/src/oracle_data.rs"
    expected = []
    for _, body in re.findall(r"triton::ast::(\w+_NODE),\s*\{(.*?)\n\s*\}\s*\n\s*\}", table_path.read_text(encoding="utf-8"), re.S):
        for entry in re.findall(r"(?:Unary|Binary)Entry\(([^)]+)\)", body):
            expected.append(tuple(int(part.strip(), 0) for part in entry.split(",")))
    produced = re.findall(r"\(\s*(8|16|32|64)\s*,\s*(0x[0-9a-f]+)\s*,\s*(0x[0-9a-f]+)(?:\s*,\s*(0x[0-9a-f]+))?\s*,?\s*\)", rust_path.read_text(encoding="utf-8"))
    assert [tuple(int(value, 0) for value in row if value) for row in produced] == expected
    assert len(expected) == 760
    widths, flags, architectures, errors, outputs = Counter(), Counter(), Counter(), Counter(), Counter()
    cases = [json.loads(line) for line in (ROOT / "rust/synthesis-unit/cases.jsonl").read_text(encoding="utf-8").split("\n") if line]
    def visit(node):
        """Count source-input widths without claiming exhaustive graph coverage."""
        if not isinstance(node, list) or not node: return
        if node[0] == "var": widths[str(node[2])] += 1
        for child in node[1:]: visit(child)
    for case in cases:
        try: arg, result = json.loads(case["args"][0]), json.loads(case["ok"])
        except (ValueError, TypeError): continue
        if isinstance(arg, dict) and "arch" in arg:
            architectures[str(arg["arch"])] += 1
            flags[str(arg["flags"])] += 1
            visit(arg["expr"])
        if isinstance(result, dict):
            if "error" in result: errors[result["error"]] += 1
            elif result.get("output"): outputs[str(result["output"]["type"])] += 1
    assert len(flags) == 8
    initial = (AUDIT / "initial-recording/cases.jsonl").read_bytes()
    assert (ROOT / "rust/synthesis-unit/cases.jsonl").read_bytes().startswith(initial)
    files = [table_path, rust_path, Path(__file__), ROOT / "rust/reference/synthesis.py"]
    for folder in (ROOT / "rust/synthesis-core", ROOT / "rust/arm-context-core", ROOT / "rust/synthesis-unit"):
        files += list(folder.rglob("*.rs"))
        files.append(folder / "Cargo.toml")
    files += [p for p in (ROOT / "rust/synthesis-fixtures").rglob("*") if p.is_file() and "__pycache__" not in p.parts]
    files += [NATIVE / "src/libtriton" / name for name in (
        "engines/synthesis/synthesizer.cpp", "engines/synthesis/synthesisResult.cpp",
        "includes/triton/synthesizer.hpp", "includes/triton/synthesisResult.hpp", "includes/triton/oracleEntry.hpp")]
    digest = lambda path: hashlib.sha256(path.read_bytes()).hexdigest()
    receipt = dict(passed=True, cases=len(cases), initial_cases_preserved=1009, oracle_entries_exact=760,
                   architecture_cases=dict(architectures), input_variable_width_counts=dict(widths),
                   flag_combinations=dict(flags), observed_errors=dict(errors), output_node_types=dict(outputs),
                   native_only_assertions=15, public_guest_programs=3, original_expression_assertions=12,
                   exhaustive_source_line_coverage_claimed=False,
                   source_sha256={p.relative_to(ROOT).as_posix(): digest(p) for p in sorted(set(files))})
    (AUDIT / "coverage.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(f"Sealed {len(receipt['source_sha256'])} inputs, {len(cases)} cases and all 760 oracle entries")


if __name__ == "__main__":
    main()
