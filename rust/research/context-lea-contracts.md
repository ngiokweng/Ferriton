# Context LEA adapter and native compatibility research

The ADR-054 planning adapter has two analyzer high risks. Both concern
validation operations, rather than observable string positions or unordered
output. The production extension can reuse the existing Rust types and
dependencies; it needs no Unicode, ordered-map or additional bridge crate.

| Analyzer finding | Verified operation | Implementation consequence |
| --- | --- | --- |
| `string-offsets`, `context_lea.py:48` | `ARCHES.index(...)` and `FAMILIES.index(...)` search tuples of fixed names. Python's sequence `index` returns the first matching element's position. | Match the decoded names to explicit Rust variants. There are no byte, code-point or UTF-16 offsets to convert. Unknown names, including non-ASCII names, return the adapter's invalid-request string. |
| `unordered-iteration`, `context_lea.py:44` | `obj.keys()` is compared with a set of five required names. Dictionary key views are set-like; their equality ignores insertion order. | Validate exactly those five keys, independently of JSON field order. Native observations are ordered lists and must keep their order. A Rust map used only for lookup does not determine the output order. |

Sources: [planning adapter](../context-lea-planning/adapter/context_lea.py),
[Python 3.12 sequence operations](https://docs.python.org/3.12/library/stdtypes.html#common-sequence-operations),
[dictionary views](https://docs.python.org/3.12/library/stdtypes.html#dictionary-view-objects).

JSON numeric tokens need separate attention. The adapter requires
`type(value) is int`, then checks its small allowed range before converting it
to `ctypes.c_uint`. Python's JSON decoder selects `int` for integer tokens and
`float` when a fractional or exponent part is present. Consequently `-0`
is accepted as integer zero, while `-0.0`, `0.0`, `0e0`, booleans and numeric
strings are rejected. Python accepts integers beyond u64, but these values
fail the adapter's domain check. Rust should retain the existing
`BTreeMap<String, &RawValue>` and strict integer-token pattern from the
[Context callback observer](../context-callback-unit/src/port.rs), including
the explicit `-0` case. Parsing all numbers through f64 loses this distinction.
No arbitrary-precision transport is needed for the bounded request fields.

Python's default JSON object decoding retains the last value for duplicate
keys. Key order and escaped ASCII spellings such as `"\u0061rch"` must behave
like their decoded forms. Malformed JSON, deep invalid structures and wrong
field types return the same fixed invalid-request string. The native
observer emits fixed ASCII labels, register names and error text; the
adapter's UTF-8 decoding does not expose source-language string offsets.

Sources: [Python 3.12 json conversion and decoder](https://docs.python.org/3.12/library/json.html#json.JSONDecoder),
[duplicate object names](https://docs.python.org/3.12/library/json.html#repeated-names-within-an-object),
local Python 3.12 `Lib/json/scanner.py:py_make_scanner` and
`Lib/json/decoder.py:JSONObject`, inspected on this machine;
[serde_json RawValue](https://docs.rs/serde_json/1.0.154/serde_json/value/struct.RawValue.html).
A direct local decoder check produced `int(0)` for `-0`, `float(-0.0)` for
`-0.0`, `float(0.0)` for `0e0`, and last-value-wins for repeated `a` keys.

The native C++ default arguments are part of this contract. At pinned commit
`0ff0315021c416995e169334b25eb84f818caaeb`,
`symbolicEngine.hpp:305` and `context.hpp:517` both declare
`initLeaAst(..., bool force=true)`. `context.cpp:1057` accepts a force argument
but calls the symbolic engine without forwarding it. Context therefore uses
true for either explicit argument. The memory-read callback dispatcher calls
the engine the same way after each successful callback when a LEA is already
present (`callbacks.cpp:211`). The engine replaces the LEA only after its
register reads and AST construction succeed, then updates the concrete
address when it is zero or force is true (`symbolicEngine.cpp:1262`). Preserve
this order, including suppression left active if the callback or its LEA
refresh throws. Build each register AST immediately after its callback-enabled
concrete read; pre-reading both registers can change the earlier constant
when the index callback mutates the base register.

Primary source: pinned Triton
[engine declaration](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/includes/triton/symbolicEngine.hpp#L305),
[Context declaration](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/includes/triton/context.hpp#L517),
[Context forwarding](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/context/context.cpp#L1057),
[callback refresh](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L211),
[LEA construction](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/engines/symbolic/symbolicEngine.cpp#L1262).
