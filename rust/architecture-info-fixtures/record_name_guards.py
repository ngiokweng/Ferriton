"""Supplement the initial corpus with native name-lookup guard observations."""

import json
from pathlib import Path
import sys


def main():
    """Repeat the pinned unconfigured lookup twice and write an immutable supplement."""
    root = Path(__file__).resolve().parents[2]
    sys.path.insert(0, str(root / "rust/reference"))
    from aarch64_dataflow import _native
    native, _ = _native()
    rows = []
    for repeat in range(2):
        actual = []
        for name in ("x0", "r0", "", "NO_REGISTER", "X0", "x0\0other"):
            owner = native.TritonContext()
            try:
                value = owner.getRegister(name)
                result = ["ok", str(value)]
            except Exception as error:
                result = ["error", str(error)]
            actual.append(dict(name=name, result=result))
        if repeat:
            assert actual == rows
        else:
            rows = actual
    path = Path(__file__).with_name("native-name-guards.json")
    assert not path.exists(), "Preserve the existing native supplement."
    path.write_text(json.dumps(dict(native_repeats=2, rows=rows), indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
