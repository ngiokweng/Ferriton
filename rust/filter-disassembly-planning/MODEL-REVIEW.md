# Mutable-filter planning model review

Primary-source research and a separate read-only review checked the observer
and Python model before freezing. The native overload and independently
written outer loop agree on complete output strings for all 3,423 scenarios;
ten further native repeats are exact. Both paths use the same actual CPU,
filter fixture and defined-field serializers. This checks orchestration
and regression behavior, not an independently implemented decoder/filter.

The Python model separately derives full defined vector transformations,
append-before-filter ordering, cursor independence from edited labels and
sizes, true-stop polarity, nullable-filter error precedence, filter error
timing, block display/endpoints, sparse memory and live PC/mode transitions.
It models sticky memory/register suppression across calls, caught versus
escaping callback entries and exact escaping diagnostic text. It checks
sixteen enabled or zero suppressed outer-fetch callback rows before each
successful filter invocation, their current CPU state and suppression rules.

The retained checker additionally validates captured-byte timing/address
ordering for filter 3 and routes 0-2. General captured-byte contents/address
ordering, incomplete late fetch/decode failures, nested decoder results,
complete decoded payloads and hidden IT probe outcomes remain exact repeated
native regression observations. The complete native comparisons and future
recording inputs retain every row; the subset passed to the retained checker
does not alter those artifacts.

No copied native Thumb is queried. Edited u32::MAX sizes are metadata only;
the serializer reads exactly sixteen stored bytes and printing uses label/
text. Reverse/erase/copy operations do not consult uninitialized Thumb.
The thread-local trampoline restores its prior fixture on normal and error
paths. Nested filtered decoding uses a distinct callback, avoiding reentry
through the same active mutable filter. The inherited fixture receives zero
callback/entry arguments, so it installs no unintended duplicate callbacks.

Coverage is selected rather than fully Cartesian. Callback modes 7 and 12
both exercise nested count(1). After an escaping route-3/4 error, the next
call is a direct owner retry; it does not test re-entering the same sentinel.
Rust copy(false), safe borrowing, both fallible capacity boundaries and the
production API still require approval and direct implementation tests.
