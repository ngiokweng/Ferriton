"""Replay the immutable ARM form corpus and group real differences without editing cases."""

from collections import Counter
import importlib.machinery
import importlib.util
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
UNIT = ROOT / "rust/arm-instruction-forms-unit"
AUDIT = ROOT / "rust/arm-instruction-forms-integration"


def rust_module():
    """Load the newly built verification DLL with Python's native extension loader."""
    path = ROOT / "target/debug/ferriton_arm_instruction_forms.dll"
    name = "_native"
    loader = importlib.machinery.ExtensionFileLoader(name, str(path))
    spec = importlib.util.spec_from_file_location(name, path, loader=loader)
    result = importlib.util.module_from_spec(spec)
    loader.exec_module(result)
    return result


def differences(expected, actual, path="$"):
    """Return the first structural difference while keeping exact recorded values."""
    if type(expected) != type(actual):
        return path, expected, actual
    if isinstance(expected, dict):
        if expected.keys() != actual.keys():
            return path + ".keys", sorted(expected), sorted(actual)
        for key in expected:
            result = differences(expected[key], actual[key], path + "." + key)
            if result:
                return result
    elif isinstance(expected, list):
        if len(expected) != len(actual):
            return path + ".length", len(expected), len(actual)
        for index, (left, right) in enumerate(zip(expected, actual)):
            result = differences(left, right, path + "[" + str(index) + "]")
            if result:
                return result
    elif expected != actual:
        return path, expected, actual
    return None


def main():
    """Save complete exact-diff diagnostics and print compact groups for the next fix."""
    rust = rust_module()
    programs = json.loads((ROOT / "rust/arm-instruction-forms-fixtures/programs.json").read_text(encoding="utf-8"))
    groups, mismatches, count = Counter(), [], 0
    for line in (UNIT / "cases.jsonl").read_text(encoding="utf-8").split("\n"):
        if not line:
            continue
        case = json.loads(line)
        count += 1
        try:
            actual = rust.scenario(*case["args"])
        except Exception as error:
            actual = json.dumps({"transport_error": str(error)})
        if actual == case["ok"]:
            continue
        expected, actual = json.loads(case["ok"]), json.loads(actual)
        difference = differences(expected, actual)
        assert difference is not None, "Only JSON serialization differs"
        arg = json.loads(case["args"][0])
        program = programs[arg["program"]]
        group = (program["arch"], program["native_id"], difference[0], str(expected.get("error")) if isinstance(expected, dict) else "invalid", str(actual.get("error")) if isinstance(actual, dict) else "invalid")
        groups[group] += 1
        mismatches.append({"args": arg, "name": program["name"], "difference": difference, "native_error": expected.get("error") if isinstance(expected, dict) else None, "rust_error": actual.get("error") if isinstance(actual, dict) else None})
    result = {"total": count, "matched": count - len(mismatches), "failed": len(mismatches),
              "groups": [{"key": key, "count": value} for key, value in groups.most_common()], "mismatches": mismatches}
    (AUDIT / "dev-diff.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print({key: result[key] for key in ("total", "matched", "failed")})
    for key, value in groups.most_common(12):
        print(value, key)
    for mismatch in mismatches[:3]:
        print(json.dumps(mismatch)[:2000])


if __name__ == "__main__":
    main()
