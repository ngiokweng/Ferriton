"""Append native uint32 and zero-width field boundaries without changing prior inputs."""

from copy import deepcopy
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def main():
    """Derive prepared forms from already verified encodings, keeping the entire prefix."""
    initial = ROOT / "rust/arm-instruction-forms-integration/before-native-boundaries/rust/arm-instruction-forms-fixtures/programs.json"
    programs = json.loads(initial.read_text(encoding="utf-8"))
    for kind in range(465, 471):
        for width in (32, 64):
            source = next(row for row in programs if row["arch"] == "aarch64" and row.get("prepared", {}).get("type") == kind
                          and row["prepared"].get("operands", [{}])[0].get("size") == width // 8)
            for lsb, field in ((0, 0), (0, width + 1), (width + 1, 1), (0xffffffff, 1)):
                row = deepcopy(source)
                row["name"] += f" [prepared lsb={lsb}, width={field}]"
                row["prepared"]["operands"][0]["immediate"] = lsb
                row["prepared"]["operands"][1]["immediate"] = field
                row["origins"] = [{"origin": "native-uint32-field-boundary-review"}]
                programs.append(row)
    (HERE / "programs.json").write_text(json.dumps(programs, indent=2) + "\n", encoding="utf-8")
    print(f"Appended 48 uint32/zero-width boundaries; {len(programs)} programs")


if __name__ == "__main__":
    main()
