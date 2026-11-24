"""Derive finite LEA fixture expectations from source, without querying its observer.

The model checks every event and the first sixteen fields of each nineteen-field
state row. SMT text, native hash and depth remain in complete frozen native
recordings; this module does not independently model those final three fields.
"""

from dataclasses import dataclass
import json
from typing import Callable


_FIELDS = ("shape", "entry", "flags", "address", "effect", "symbolic")
_KEYS = {"arch", *_FIELDS}
_FAILURE = "segment register failure"
_WIDTH_ERROR = "BvaddNode::init(): Must take two nodes of same size."
_U64_MASK = (1 << 64) - 1
_STATE_PREFIX = 16
_STATE_FIELDS = 19


def canonical(request):
    """Return request as stable compact JSON, preserving its numeric and string values."""
    return json.dumps(request, sort_keys=True, separators=(",", ":"))


def _valid(request):
    if not isinstance(request, dict) or request.keys() != _KEYS:
        return False
    if request["arch"] not in ("arm32", "aarch64"):
        return False
    if any(type(request[key]) is not int for key in _FIELDS):
        return False
    shape, entry, flags, address, effect, symbolic = (request[key] for key in _FIELDS)
    shapes = (*range(6 if request["arch"] == "arm32" else 10), 10)
    return (shape in shapes
            and 0 <= entry < 6 and 0 <= flags < 8 and 0 <= address < 3
            and 0 <= effect < 6 and symbolic in (0, 1)
            and not (shape == 5 and entry >= 4) and not (shape in (3, 10) and symbolic))


def workloads():
    """Yield unique orthogonal requests spanning every declared fixture parameter value."""
    seen = set()
    for arch in ("arm32", "aarch64"):
        for shape in (*range(6 if arch == "arm32" else 10), 10):
            symbols = (0,) if shape in (3, 10) else (0, 1)
            entries = range(4 if shape == 5 else 6)
            for entry in entries:
                for flags in range(8):
                    for symbolic in symbols:
                        request = dict(arch=arch, shape=shape, entry=entry, flags=flags,
                                       address=(shape + 2 * entry + flags + symbolic) % 3,
                                       effect=(shape + entry + flags + 3 * symbolic) % 6,
                                       symbolic=symbolic)
                        key = canonical(request)
                        if key not in seen:
                            seen.add(key)
                            yield request
            # Rotate address and sign/PC/subtraction flags while explicitly
            # crossing each effect with direct, forced and automatic refreshes.
            for entry in (0, 2, 3, 4, 5):
                if shape == 5 and entry >= 4:
                    continue
                for effect in range(6):
                    for symbolic in symbols:
                        flags = (effect % 2) | (2 if entry & 1 else 0) | (4 if shape & 1 else 0)
                        request = dict(arch=arch, shape=shape, entry=entry, flags=flags,
                                       address=(effect + entry + symbolic) % 3,
                                       effect=effect, symbolic=symbolic)
                        key = canonical(request)
                        if key not in seen:
                            seen.add(key)
                            yield request


@dataclass(frozen=True)
class _Expression:
    """Retain a numeric graph whose variable leaves can outlive symbolic ownership."""

    width: int
    evaluate: Callable[[], int]
    symbolized: bool = False
    extension: str = "-"


def _constant(value, width):
    masked = value & ((1 << width) - 1)
    return _Expression(width, lambda: masked)


def _binary(left, right, operation):
    if left.width != right.width:
        raise ValueError(_WIDTH_ERROR)
    mask = (1 << left.width) - 1
    return _Expression(left.width, lambda: operation(left.evaluate(), right.evaluate()) & mask,
                       left.symbolized or right.symbolized)


def _extend(child, target):
    if child.width == target:
        return child
    # Native subtraction and SX result-size addition both wrap in uint32.
    # A narrower canonical target therefore truncates, with a large SX count.
    extension = (target - child.width) & ((1 << 32) - 1)
    mask = (1 << target) - 1

    def value():
        original = child.evaluate()
        if original & (1 << (child.width - 1)):
            original -= 1 << child.width
        return original & mask

    return _Expression(target, value, child.symbolized, str(extension))


class _Fixture:
    """Mirror only the native fixture's public numeric state and ordered events."""

    def __init__(self, request):
        self.shape, self.entry, self.flags, address, self.effect, symbolic = (
            request[key] for key in _FIELDS)
        self.arch_width = 32 if request["arch"] == "arm32" else 64
        self.segment_valid = self.shape not in (3, 10)
        self.base_width = 32 if self.shape == 6 else self.arch_width
        self.segment_width = (32 if self.shape in (7, 9) else
                              128 if self.shape == 8 else self.arch_width)
        self.base_name = ("r0" if self.arch_width == 32 else
                          "w0" if self.shape == 6 else "x0")
        self.index_name = ("r1" if self.arch_width == 32 else
                           "w1" if self.shape == 6 else "x1")
        self.segment_name = ("r2" if self.arch_width == 32 else
                             "w2" if self.shape in (7, 9) else
                             "v2" if self.shape == 8 else "x2")
        self.physical = {"base": ((1 << self.base_width) - 32 if self.flags & 1 else 19),
                         "index": 3, "segment": 48}
        if self.shape == 2:
            self.segment_name = self.base_name
            self.segment_width = self.base_width
        self.symbolic_owner = bool(symbolic)
        self.has_variable = bool(symbolic)
        self.variable_value = self._physical("segment") if symbolic else 0
        self.address = (0, 8192, _U64_MASK)[address]
        self.sentinel = _constant(9, 8)
        self.node = self.sentinel
        self.held = None
        self.register_suppressed = False
        self.memory_suppressed = False
        self.armed = True
        self.rows = []

    def _alias(self, register):
        return "base" if register == "segment" and self.shape == 2 else register

    def _physical(self, register):
        if register == "segment" and not self.segment_valid:
            return 0
        return self.physical[self._alias(register)]

    def _write_context(self, register, value):
        self.physical[self._alias(register)] = value
        if self._alias(register) == self._alias("segment"):
            self.symbolic_owner = False

    def _register_ast(self, register):
        is_segment = (self.segment_valid
                      and self._alias(register) == self._alias("segment"))
        is_base = self._alias(register) == "base"
        is_index = register == "index"
        name = {"base": self.base_name, "index": self.index_name,
                "segment": self.segment_name}[register]
        if not self.register_suppressed:
            self.rows.append(["read", name, self._physical(register)])
            self.register_suppressed = True
            if is_segment and self.effect == 1:
                self._write_context("segment", 80)
            if is_segment and self.effect == 3:
                self._write_context("base", 64)
            fail = ((self.effect == 2 and is_segment)
                    or (self.effect == 4 and is_base)
                    or (self.effect == 5 and is_index))
            if self.armed and fail:
                self.armed = False
                if self.segment_valid:
                    self._write_context("segment", 80)
                raise ValueError(_FAILURE)
            self.register_suppressed = False
        width = self.segment_width if register == "segment" else self.base_width
        if is_segment and self.symbolic_owner:
            mask = (1 << width) - 1
            node = _Expression(width, lambda: self.variable_value & mask, True)
        else:
            node = _constant(self._physical(register), width)
        if register == "segment" and self.shape == 4:
            original = node
            mask = (1 << width) - 1
            node = _Expression(width, lambda: (original.evaluate() << 1) & mask,
                               original.symbolized)
        elif register == "segment" and self.shape == 9:
            original = node
            node = _Expression(64, lambda: original.evaluate() & ((1 << 32) - 1),
                               original.symbolized)
        return node

    def _initialize(self, force):
        if self.shape == 5:
            return
        width = 8 if self.shape == 1 else self.base_width
        if self.flags & 2:
            base = _constant(1024, width)
        elif self.shape == 1:
            base = _constant(0, width)
        else:
            base = self._register_ast("base")
        index = (_constant(0, width) if self.shape == 1
                 else self._register_ast("index"))
        index = _binary(index, _constant(2, width), lambda left, right: left * right)
        combined = _binary(base, index, (lambda left, right: left - right) if self.flags & 4
                           else (lambda left, right: left + right))
        displacement = ((240 if self.flags & 1 else 16) if self.shape == 1 else 8)
        result = _binary(combined, _constant(displacement, width), lambda left, right: left + right)
        if self.segment_valid:
            extended = _extend(result, self.segment_width)
            segment = self._register_ast("segment")
            result = _binary(segment, extended, lambda left, right: left + right)
            result = _Expression(result.width, result.evaluate, result.symbolized,
                                 extended.extension)
        self.node = result
        if self.address == 0 or force:
            self.address = result.evaluate() & _U64_MASK

    def _state(self, label):
        self.rows.append(["state", label, self.address, str(self.node.evaluate()),
                          self.node.width, self.node.symbolized, self.node is self.sentinel,
                          self.node.extension, str(self._physical("base")),
                          str(self._physical("index")), str(self._physical("segment")),
                          self.segment_valid and self.symbolic_owner,
                          str(self.variable_value),
                          str(self.held.evaluate()) if self.held else "0",
                          bool(self.held and self.held.symbolized),
                          bool(self.held and self.held is self.node)])

    def _attempt(self, label):
        try:
            if self.entry < 4:
                self._initialize(self.entry != 2)
            else:
                if not self.memory_suppressed:
                    for slot in range(self.entry - 3):
                        self.memory_suppressed = True
                        self.rows.append(["memory", slot])
                        self._initialize(True)
                        self.memory_suppressed = False
                self.rows.append(["value", 0])
            self.rows.append(["status", label, "ok"])
        except ValueError as error:
            self.rows.append(["status", label, str(error)])
        self._state(label)

    def run(self):
        """Return complete ordered event rows with independently derived state prefixes."""
        self._state("before")
        self._attempt("first")
        self.held = self.node
        if self.has_variable:
            self.variable_value = 97
            # The symbolic-engine setter writes through Architecture rather than
            # Context, so it synchronizes physical state without concretization.
            self.physical[self._alias("segment")] = 97
        self._state("updated")
        self._attempt("retry")
        return self.rows


def expected(request):
    """Return source-derived ordered rows, with sixteen-field state prefixes for valid input."""
    if not _valid(request):
        raise ValueError("Request is outside the finite native fixture domain")
    return _Fixture(request).run()


def validate(request, actual):
    """Compare all events and sixteen state fields; return the independently checked field count.

    Actual state rows must retain all nineteen native fields. Their SMT text,
    hash and level are type-checked here and preserved for regression by the
    verifier, but are not independently derived by this numeric model.
    """
    if isinstance(actual, str):
        actual = json.loads(actual)
    wanted = expected(request)
    if not isinstance(actual, list) or len(actual) != len(wanted):
        raise AssertionError((request, "ordered row count", len(wanted), actual))
    checked = 0
    for index, (left, right) in enumerate(zip(actual, wanted)):
        if not isinstance(left, list):
            raise AssertionError((request, index, "row is not an array", left))
        if right[0] == "state":
            if len(left) != _STATE_FIELDS:
                raise AssertionError((request, index, "state field count", left))
            if not isinstance(left[-3], str) or not isinstance(left[-2], str) or type(left[-1]) is not int:
                raise AssertionError((request, index, "native structural field types", left[-3:]))
            compared = left[:_STATE_PREFIX]
        else:
            compared = left
        # Exact types matter: Python would otherwise equate bool with int.
        if compared != right or any(type(a) is not type(b) for a, b in zip(compared, right)):
            raise AssertionError((request, index, compared, right))
        checked += len(right)
    return checked


def invalid_requests():
    """Yield unique malformed JSON and strict-schema violations, excluding overwritten valid keys."""
    seen = set()

    def unique(text):
        if text not in seen:
            seen.add(text)
            return True
        return False

    for text in ("", "null", "[]", "{}", "false", "0", '"text"', "{", "NaN",
                 "Infinity", "-Infinity", "[{}]", "{} trailing"):
        if unique(text):
            yield text
    base = dict(arch="arm32", shape=0, entry=0, flags=0, address=0, effect=0, symbolic=0)
    for key in ("arch", *_FIELDS):
        request = dict(base)
        del request[key]
        text = canonical(request)
        if unique(text):
            yield text
    for key in ("extra", "", "ARCH", "\x00"):
        text = canonical(base | {key: 0})
        if unique(text):
            yield text
    for arch in (None, True, 0, 1, [], {}, "ARM32", "arm64", "x86", "aarch64\x00", ""):
        text = canonical(base | {"arch": arch})
        if unique(text):
            yield text
    for key in _FIELDS:
        for value in (None, True, False, 0.0, 1.0, -1, -999, 2**64, "0", [], {}):
            text = canonical(base | {key: value})
            if unique(text):
                yield text
        text = canonical(base | {key: float("nan")})
        if unique(text):
            yield text
        text = canonical(base | {key: float("inf")})
        if unique(text):
            yield text
    for key, value in (("shape", 6), ("entry", 6), ("flags", 8), ("address", 3),
                       ("effect", 6), ("symbolic", 2)):
        text = canonical(base | {key: value})
        if unique(text):
            yield text
    for request in (base | {"arch": "aarch64", "shape": 11},
                    base | {"shape": 3, "symbolic": 1},
                    base | {"shape": 10, "symbolic": 1},
                    base | {"shape": 5, "entry": 4},
                    base | {"shape": 5, "entry": 5}):
        text = canonical(request)
        if unique(text):
            yield text
