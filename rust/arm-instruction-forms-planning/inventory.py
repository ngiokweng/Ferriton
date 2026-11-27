"""Inventory native ARM dispatch and decoded input shapes without executing semantics."""

import ast
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
NATIVE = ROOT / "rust/oracle-native/triton-pinned"
LIB = NATIVE / "src/libtriton"
FIXTURES = {
    "aarch64": [
        "aarch64-dataflow", "aarch64-controlflow", "aarch64-bitops",
        "aarch64-arithmetic", "aarch64-select", "aarch64-comparison",
        "aarch64-memory", "aarch64-system", "aarch64-simd",
    ],
    "arm32": ["arm32-execution", "arm32-integer", "arm32-memory", "arm32-completion"],
}


def relative(path):
    """Return a repository-relative, platform-independent path for an inventory input."""
    return path.relative_to(ROOT).as_posix()


def sha256(path):
    """Return the SHA-256 digest of the exact input file bytes."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write_json(name, value):
    """Write one generated planning artifact as stable UTF-8 JSON."""
    (HERE / name).write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def source_inventory(architecture, inputs):
    """Return dispatch IDs, handler locations and branch/error review points from native source."""
    spec = LIB / f"includes/triton/{architecture}Specifications.hpp"
    path = LIB / f"arch/arm/{architecture}/{architecture}Semantics.cpp"
    inputs.update((spec, path))
    enum = spec.read_text(encoding="utf-8").split("enum instruction_e", 1)[1].split("};", 1)[0]
    ids = {name: index for index, name in enumerate(re.findall(
        r"\b(ID_INS_[A-Z0-9_]+)\b(?=\s*(?:=\s*0)?\s*,)", enum))}
    source = path.read_text(encoding="utf-8")
    methods = list(re.finditer(
        r"^[ \t]*(?:(?:inline[ \t]+)?[A-Za-z_:][A-Za-z0-9_:<>]*[ \t]+)?"
        r"(?:AArch64|Arm32)Semantics::([A-Za-z0-9_]+)\(", source, re.MULTILINE))
    handlers = {}
    for index, method in enumerate(methods):
        end = methods[index + 1].start() if index + 1 < len(methods) else len(source)
        line = source.count("\n", 0, method.start()) + 1
        body = source[method.start():end]
        handlers[method[1]] = {
            "line": line,
            "review_points": [{"line": line + offset, "source": text.strip()}
                              for offset, text in enumerate(body.splitlines())
                              if re.search(r"\b(?:if|switch|case|throw)\b", text)
                              and not text.lstrip().startswith(("//", "*"))],
        }
    routes = []
    for match in re.finditer(r"case (ID_INS_[A-Z0-9_]+):\s*this->([a-zA-Z0-9_]+)\(inst(?:,\s*(?:true|false))?\)", source):
        routes.append({"id": ids[match[1]], "name": match[1], "handler": match[2],
                       "dispatch_line": source.count("\n", 0, match.start()) + 1,
                       **handlers[match[2]]})
    documented = [{"line": index, "form": line.split("|", 1)[0].strip()}
                  for index, line in enumerate(source.splitlines(), 1)
                  if re.match(r"^[A-Z][A-Z0-9]*(?:\s+\([^|]+\))?\s+\|", line)]
    assert len(routes) == {"aarch64": 175, "arm32": 92}[architecture], len(routes)
    return {"source": relative(path), "routes": routes, "documented_forms": documented}


def fixture_inputs(inputs):
    """Yield all bytecode entries from the retained execution program input files."""
    for arch, families in FIXTURES.items():
        paths = [ROOT / f"rust/{family}-fixtures/programs.json" for family in families]
        paths.append(ROOT / f"rust/arm-field-fixtures/{arch}-programs.json")
        for path in paths:
            inputs.add(path)
            for program in json.loads(path.read_text(encoding="utf-8")):
                blocks = program.get("blocks", [{"address": 0x4000, "code": program.get("code", [])}])
                for block in blocks:
                    address = block["address"]
                    for code in block["code"]:
                        yield {"arch": arch, "thumb": program.get("thumb", False), "code": code,
                               "address": address, "origin": relative(path), "label": program["name"],
                               "group": "retained-program-input"}
                        address += len(bytes.fromhex(code))


def upstream_inputs(inputs):
    """Yield literal instruction tuples from original Unicorn tests without importing the tests."""
    for arch in ("aarch64", "arm32"):
        for path in sorted((NATIVE / f"src/testers/{arch}").glob("unicorn_test*.py")):
            inputs.add(path)
            tree = ast.parse(path.read_text(encoding="utf-8"))
            for node in ast.walk(tree):
                if not isinstance(node, ast.Tuple) or len(node.elts) != 2:
                    continue
                first, second = node.elts
                if not (isinstance(first, ast.Constant) and isinstance(first.value, bytes)
                        and isinstance(second, ast.Constant) and isinstance(second.value, str)):
                    continue
                yield {"arch": arch, "thumb": "thumb" in path.name, "code": first.value.hex(),
                       "address": 0x100000, "origin": relative(path), "line": node.lineno,
                       "label": second.value, "group": "upstream-literal-input"}


def register_shape(operand, aliases):
    """Describe register width, role, alias overlap, shift and extension exposed by Python."""
    name = operand.getName()
    role = re.sub(r"\d+$", "#", name)
    identity = operand.getId()
    aliases.setdefault(identity, len(aliases))
    return {"kind": "register", "role": role, "alias": aliases[identity],
            "bits": operand.getBitSize(), "shift": operand.getShiftType(),
            "shift_immediate": operand.getShiftImmediate(),
            "shift_register": bool(operand.getShiftRegister()), "extend": operand.getExtendType(),
            "extend_size": operand.getExtendSize(), "vas": operand.getVASType()}


def immediate_shape(operand):
    """Preserve immediate values and shifts; these sample keys are deliberately conservative."""
    return {"kind": "immediate", "bits": operand.getBitSize(), "value": str(operand.getValue()),
            "shift": operand.getShiftType(), "shift_immediate": operand.getShiftImmediate()}


def decode(t, row):
    """Return a native decoded sample signature; this never calls processing/buildSemantics."""
    ctx = t.TritonContext(t.ARCH.AARCH64 if row["arch"] == "aarch64" else t.ARCH.ARM32)
    if row["arch"] == "arm32":
        ctx.setThumb(row["thumb"])
    try:
        inst = t.Instruction(bytes.fromhex(row["code"]))
        inst.setAddress(row["address"])
        ctx.disassembly(inst)
    except Exception as error:
        return None, {"error": str(error), "sample": row}
    aliases, operands = {}, []
    for operand in inst.getOperands():
        kind = operand.getType()
        if kind == t.OPERAND.REG:
            operands.append(register_shape(operand, aliases))
        elif kind == t.OPERAND.IMM:
            operands.append(immediate_shape(operand))
        else:
            operands.append({"kind": "memory", "bits": operand.getBitSize(),
                             "base": register_shape(operand.getBaseRegister(), aliases),
                             "index": register_shape(operand.getIndexRegister(), aliases),
                             "displacement": immediate_shape(operand.getDisplacement()),
                             "scale": immediate_shape(operand.getScale())})
    # Lane indices and subtraction are absent from this Python metadata API.
    # Keep the decoded text too, so those distinctions are not silently merged.
    text = re.sub(r"\b([xwvrqdsbh])\d+\b", r"\1#", inst.getDisassembly())
    shape = {"arch": row["arch"], "thumb": row["thumb"], "id": inst.getType(),
             "size": inst.getSize(), "condition": inst.getCodeCondition(),
             "update_flags": inst.isUpdateFlag(), "writeback": inst.isWriteBack(),
             "operands": operands, "decoded_text": text}
    return shape, row | {"decoded": inst.getDisassembly()}


def main():
    """Write reproducible source and input-coverage inventories; preserve every existing input."""
    sys.path.insert(0, str(ROOT / "rust/reference"))
    from aarch64_dataflow import _native
    t, _directory = _native()
    assert Path(t.__file__).resolve().parent == ROOT / "rust/oracle-native"
    inputs = {Path(t.__file__).resolve(), Path(__file__).resolve()}
    sources = {arch: source_inventory(arch, inputs) for arch in ("aarch64", "arm32")}
    inputs.update((ROOT / "rust/arm-context-core/src").glob("execution*.rs"))
    for arch in ("aarch64", "arm32"):
        inputs.add(LIB / f"arch/arm/{arch}/{arch}Cpu.cpp")
        inputs.add(LIB / f"includes/triton/{arch}Semantics.hpp")
    inputs.add(LIB / "arch/arm/armOperandProperties.cpp")
    rows = list(fixture_inputs(inputs)) + list(upstream_inputs(inputs))
    before = {relative(path): sha256(path) for path in sorted(inputs)}
    shapes = defaultdict(dict)
    errors, counts = [], Counter()
    for row in rows:
        counts[(row["arch"], row["group"])] += 1
        shape, sample = decode(t, row)
        if shape is None:
            errors.append(sample)
            continue
        key = json.dumps(shape, sort_keys=True, separators=(",", ":"))
        shapes[(row["arch"], row["group"])].setdefault(key, sample)
    report = {}
    for arch in ("aarch64", "arm32"):
        retained = shapes[(arch, "retained-program-input")]
        upstream = shapes[(arch, "upstream-literal-input")]
        native_ids = {route["id"] for route in sources[arch]["routes"]}
        candidates = [{"shape": json.loads(key), "sample": upstream[key]}
                      for key in sorted(upstream.keys() - retained.keys())
                      if json.loads(key)["id"] in native_ids]
        seen_ids = {json.loads(key)["id"] for key in retained}
        examples, example_counts = [], Counter()
        for candidate in candidates:
            group = (candidate["shape"]["id"], candidate["shape"]["thumb"])
            if example_counts[group] < 2:
                examples.append(candidate)
                example_counts[group] += 1
        report[arch] = {
            "native_dispatch_ids": len(native_ids),
            "retained_program_instruction_entries": counts[(arch, "retained-program-input")],
            "retained_decoded_sample_signatures": len(retained),
            "upstream_literal_instruction_entries": counts[(arch, "upstream-literal-input")],
            "upstream_decoded_sample_signatures": len(upstream),
            "native_ids_absent_from_selected_program_inputs": sorted(native_ids - seen_ids),
            "upstream_native_sample_signatures_absent_from_selected_program_inputs": len(candidates),
            "candidate_signatures_by_native_id": dict(sorted(Counter(
                candidate["shape"]["id"] for candidate in candidates).items())),
            "candidate_examples": examples,
        }
    after = {relative(path): sha256(path) for path in sorted(inputs)}
    assert before == after, "An input changed during the inventory"
    write_json("source-inventory.json", {"source_pin": "0ff0315021c416995e169334b25eb84f818caaeb",
                                        "sources": sources, "input_sha256": before})
    write_json("input-coverage.json", {
        "schema": "ferriton/arm-instruction-form-survey@1", "architectures": report,
        "decode_errors": errors, "preservation_passed": True,
        "limits": [
            "Disassembly/input presence only: no new semantic execution, diff, gate or Rust coverage is claimed.",
            "Selected retained execution program files exclude other adapters and prepared-only cases.",
            "Exact immediate/disassembly sample keys can overcount semantic form classes; a candidate is not a proven bug.",
            "Candidate examples are capped at two per native ID/Thumb state; counts include all surveyed signatures.",
            "Sequential IT state, runtime PC-mode transitions, callbacks and lane/subtraction metadata need contract probes.",
            "Native documented rows and source branches require a reviewed form manifest before complete-form claims.",
        ],
    })
    print(json.dumps({arch: {key: value for key, value in data.items()
                            if key not in ("candidate_examples", "candidate_signatures_by_native_id")}
                      for arch, data in report.items()} | {"decode_errors": len(errors), "input_files": len(before)}, indent=2))


if __name__ == "__main__":
    main()
