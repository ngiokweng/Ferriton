"""Native ownership fixtures; expected outcomes are asserted separately in verify.py."""

from itertools import product


def workloads():
    for arch, action, graph, seed in product(
        ("arm32", "aarch64"),
        ("copy", "assign", "assign-cross", "self-assign", "source-destroyed"),
        ("none", "bitvector", "aligned", "array"),
        range(4),
    ):
        yield {"arch": arch, "action": action, "graph": graph, "seed": seed, "wrapping": False}
    for arch, action, seed in product(
        ("arm32", "aarch64"),
        ("copy", "assign", "assign-cross", "self-assign", "source-destroyed"),
        (1, 3),
    ):
        yield {"arch": arch, "action": action, "graph": "bitvector", "seed": seed, "wrapping": True}


def invalid_requests(compact):
    yield from ("", "{", "null", "[]", "true", "0", '"text"', "{}")
    base = {"arch": "arm32", "action": "copy", "graph": "none", "seed": 0, "wrapping": False}
    for field, invalid in (
        ("arch", "x86"), ("arch", None), ("action", "unknown"), ("graph", []),
        ("seed", -1), ("seed", 4), ("seed", True), ("seed", 0.0), ("seed", "0"),
        ("wrapping", 0), ("wrapping", None),
    ):
        yield compact({**base, field: invalid})
    for field in base:
        yield compact({key: value for key, value in base.items() if key != field})
    yield compact({**base, "extra": False})
