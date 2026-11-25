"""Archive the preflight and add corrected chains before production changes."""

from pathlib import Path
import shutil
import subprocess
import sys


def main():
    """Preserve original observations and re-record an additive input corpus."""
    root = Path(__file__).resolve().parents[2]
    archive = root / "rust/aarch64-arithmetic-integration/preflight-invalid-chains"
    assert not archive.exists()
    for name in ("rust/aarch64-arithmetic-fixtures/programs.json",
                 "rust/aarch64-arithmetic-fixtures/inputs.jsonl",
                 "rust/aarch64-arithmetic-fixtures/recording-seal.json",
                 "rust/aarch64-arithmetic-unit/cases.jsonl",
                 "rust/aarch64-arithmetic-unit/recorded-from.json"):
        target = archive / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(root / name, target)
    subprocess.run([sys.executable, str(Path(__file__).with_name("generate.py"))], check=True)
    subprocess.run([sys.executable, str(Path(__file__).with_name("setup.py"))], check=True)


if __name__ == "__main__":
    main()
