# Native architecture value types

ADR-010, pinned Triton `0ff0315021c416995e169334b25eb84f818caaeb`.
This is an application-code port of three small coupled value classes; it does
not replace AST nodes or merge the existing CPU Register wrappers.

Primary sources, relative to `../Triton/src/libtriton/`:

| Contract / risk | Source |
| --- | --- |
| Range defaults 0..0; u32 size subtraction; uint512 max shift | `arch/bitsVector.cpp:18-54` |
| Range setters mutate before checking; setHigh does not check low | `arch/bitsVector.cpp:58-85` |
| Register explicit/default/CpuInterface constructors and base copies | `arch/register.cpp:17-48` |
| Name includes VAS suffix; range overlap uses parent and endpoint containment | `arch/register.cpp:80-102` |
| Equality and ordering use only ID; assignment copies both bases | `arch/register.cpp:110-158` |
| Immediate default has value zero but a one-bit default range | `arch/immediate.cpp:35-37` |
| Double conversion uses host endian and f64->f32 before half conversion | `arch/immediate.cpp:46-82` |
| Size inference 1/2/4/8; valid explicit sizes also 10/16/32/64 | `arch/immediate.cpp:97-141` |
| Only 1/2/4 truncate integer values; setValue retains operand properties | `arch/immediate.cpp:118-141` |
| Immediate equality compares value and byte size; less-than uses wrapped u64 hash | `arch/immediate.cpp:196-230` |
| Half conversion truncates mantissa/subnormals; NaN handling examines truncated mantissa | `utils/softfloat.cpp:15-50` |
| Native method surface and public inheritance | `includes/triton/{bitsVector,register,immediate}.hpp` |

Characterize every valid range width and setters' invalid retained states;
register custom ranges, same-ID/different-metadata, overlap asymmetry in invalid
ranges, Unicode/NUL names, all ARM CPU specifications and invalid foreign-ID
lookups; integer boundaries and every declared immediate size; raw floating bit
patterns including ties, subnormals, infinities and NaNs in both endiannesses.
Copy construction, assignment and self-assignment must preserve inherited state.
Record native exceptions and the surviving current/saved objects after each op.

Existing num-bigint supplies max-value masks (partial primitive fit); std types
supply metadata and exact bit conversions. The original softfloat routine is
ported as accepted application logic rather than silently selecting a helper
with different rounding. Existing `ArmOperandProperties` supplies composition.
No additional crate or unsafe operation is needed.
