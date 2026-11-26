"""Install source-derived export helpers after the native characterization seal."""

import hashlib
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def main():
    """Extract literal native helper text and add the verification package to the workspace."""
    for name, wanted in json.loads((HERE / "recording-seal.json").read_text())["sha256"].items():
        assert hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == wanted, name
    constants = []
    for language in ("Python", "SMT"):
        source = (ROOT / f"rust/oracle-native/triton-pinned/src/libtriton/engines/lifters/liftingTo{language}.cpp").read_text()
        body = source.split("::requiredFunctions(std::ostream& stream) {")[1].split("\n      }")[0]
        text = ""
        for line in body.splitlines():
            match = re.search(r'stream << (".*") << std::endl;', line)
            if match:
                text += json.loads(match[1]) + "\n"
            elif "stream << std::endl;" in line:
                text += "\n"
        constants.append(f'const {language.upper()}_EXPORT_HELPERS: &str = r#"{text}"#;\n')
    path = ROOT / "rust/ast-foundation-unit/src/port.rs"
    source = path.read_text(encoding="utf-8")
    assert "PYTHON_EXPORT_HELPERS" not in source
    marker = "enum PrintPart {"
    source = source.replace(marker, "\n".join(constants) + "\n" + marker, 1)
    path.write_text(source, encoding="utf-8")
    path = ROOT / "Cargo.toml"
    source = path.read_text(encoding="utf-8")
    path.write_text(source.replace('members = [', 'members = ["rust/symbolic-export-unit", ', 1), encoding="utf-8")


if __name__ == "__main__":
    main()
