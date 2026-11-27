"""Characterize direct native SMT converter APIs through a length-safe C++ observer."""

from functools import cache
import ctypes
import json
import os
from pathlib import Path


@cache
def _native():
    """Load the dedicated observer, retaining each native dependency search handle."""
    root = Path(__file__).resolve().parents[2]
    folders = [root / 'target/solver-native/triton-z3/src/libtriton/Release', root / 'target/solver-native/z3-4.13.3-x64-win/bin', root / 'target/solver-native/bitwuzla-shared', root / 'rust/oracle-native']
    handles = [os.add_dll_directory(str(p)) for p in folders]
    library = ctypes.CDLL(str(root / 'target/smt-converter-native/Release/smt_converter_probe.dll'))
    library.smt_observe.argtypes = [ctypes.c_char_p, ctypes.c_uint, ctypes.c_uint, ctypes.c_char_p, ctypes.c_char_p]
    library.smt_observe.restype = ctypes.c_char_p
    return library, handles


def scenario(request: str) -> str:
    """Observe forward terms, reverse results and persistent public converter inventories."""
    try:
        arg = json.loads(request)
        if type(arg) is not dict or set(arg) != {'backend', 'eval', 'width', 'value', 'op'}:
            return '"invalid request"'
        if arg['backend'] not in ('z3', 'bitwuzla') or type(arg['eval']) is not bool or type(arg['width']) is not int or not 1 <= arg['width'] <= 512:
            return '"invalid request"'
        if arg['op'] not in ('arith', 'predicate', 'array', 'errors', 'reuse') or type(arg['value']) is not str or not arg['value'].isascii() or not arg['value'].isdigit() or len(arg['value']) > 155 or int(arg['value']) >= 2**arg['width']:
            return '"invalid request"'
    except (ValueError, TypeError, KeyError, RecursionError):
        return '"invalid request"'
    library, _ = _native()
    return library.smt_observe(arg['backend'].encode(), arg['eval'], arg['width'], arg['value'].encode(), arg['op'].encode()).decode('utf-8')
