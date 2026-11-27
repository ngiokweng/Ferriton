"""Retain explicit DLL directories for Solver CLI verification subprocesses on Windows."""

import os
from pathlib import Path

if os.name == "nt":
    _root = Path(__file__).resolve().parents[3]
    _handles = [os.add_dll_directory(str(path)) for path in (
        _root / "target/solver-native/z3-4.13.3-x64-win/bin",
        _root / "target/solver-native/bitwuzla-shared",
        _root / "rust/oracle-native",
    )]
