"""Retain the exact initial observer before rebuilding its added C++ query."""

import hashlib
import json
from pathlib import Path
import shutil

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def main():
    """Recover the original source by reversing only the unbuilt observer extension."""
    seal = json.loads((HERE / "recording-seal.json").read_text())
    source = (HERE / "native/observe.cpp").read_bytes()
    start = source.index(b"static PyObject* is_tainted(")
    end = source.index(b"static PyMethodDef methods[]", start)
    source = source[:start] + source[end:]
    line = b'    {"is_tainted", is_tainted, METH_VARARGS, "Query native OperandWrapper dispatch."},\n'
    source = source.replace(line, b"")
    expected = seal["sha256"]["rust/context-taint-fixtures/native/observe.cpp"]
    assert hashlib.sha256(source).hexdigest() == expected
    (HERE / "initial-observe.cpp").write_bytes(source)
    artifact = HERE / "native-build/Release/_context_taint_oracle.pyd"
    assert hashlib.sha256(artifact.read_bytes()).hexdigest() == seal["sha256"]["rust/context-taint-fixtures/native-build/Release/_context_taint_oracle.pyd"]
    shutil.copyfile(artifact, HERE / "initial-oracle.pyd")


if __name__ == "__main__":
    main()
