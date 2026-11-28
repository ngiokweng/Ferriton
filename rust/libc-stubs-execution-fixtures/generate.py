"""Build source-signature-aware inputs for all 79 ARM libc guest entry points."""

import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
MASK = 2**64 - 1
A, B, D, P = 0x20000, 0x21000, 0x22000, 0x23000


def call(name, *args, symbolic=False):
    return dict(name=name, args=[value if isinstance(value, str) else str(value & MASK) for value in args], symbolic=symbolic)


def request(calls, a=b"Ferriton\0", b=b"Ferriton\0", d=b"\0", pointer=None, base=0x4000):
    memory = [[A, a.ljust(256, b"\0").hex()], [B, b.ljust(256, b"\0").hex()], [D, d.ljust(256, b"\x55").hex()], [P, (A if pointer is None else pointer).to_bytes(8, "little").hex() + "00" * 24]]
    return dict(base=base, memory=memory, calls=calls, observe=[[A, 256], [B, 256], [D, 256], [P, 32]])


def inputs():
    cases = []
    def add(label, calls, **kwargs):
        cases.append(dict(label=label, request=request(calls, **kwargs)))

    # Compiler-runtime entry points are ordinary ARM64 ABI functions, never data.
    for name in ("__absvdi2", "abs", "labs", "llabs", "ffs", "__ffsdi2"):
        for value in (0, 1, 37, -37): add(f"{name}:{value}", [call(name, value)])
    for name in ("__ashldi3", "__ashrdi3", "__lshrdi3"):
        for shift in (0, 1, 31, 32, 63, 64, 127): add(f"{name}:{shift}", [call(name, 0xfedcba9876543210, shift)])
    for name in ("__clzsi2", "__ctzsi2", "__popcountsi2", "__clzdi2", "__ctzdi2", "__popcountdi2"):
        values = (1, 0x10000, 0x80000000, 0xffffffff) if "si2" in name else (1, 1 << 32, 1 << 63, MASK)
        for value in values: add(f"{name}:{value}", [call(name, value)])
    for name in ("__divdi3", "__moddi3"):
        for a, b in ((100, 7), (-100, 7), (100, -7), (-100, -7), (0, 7), (1 << 60, 31)):
            add(f"{name}:{a}:{b}", [call(name, a, b)])
    for name in ("__udivdi3", "__umoddi3", "__divmoddi4"):
        for a, b in ((0, 7), (3, 7), (100, 1), (100, 7), (MASK, 31), (MASK, (1 << 40) + 3)):
            add(f"{name}:{a}:{b}", [call(name, a, b, P)] if name == "__divmoddi4" else [call(name, a, b)])
        if name == "__divmoddi4": add("__divmoddi4:null-remainder", [call(name, 101, 9, 0)])

    for name in ("isalnum", "isalpha", "isdigit", "islower", "isspace", "isupper", "tolower", "toupper"):
        for value in (0, 9, 32, 48, 65, 97, 127, 255, MASK): add(f"{name}:{value}", [call(name, value)])
    for name in ("atoi", "atol", "atoll"):
        for text in (b"\0", b"42\0", b" -42tail\0", b"+0\0", b"123456\0"):
            add(f"{name}:{text.hex()}", [call(name, A)], a=text)
    for name in ("strtol", "strtoll", "strtoul", "strtoull"):
        for text, radix in ((b"42tail\0", 10), (b" -42!\0", 10), (b"0xff!\0", 0), (b"077x\0", 0), (b"10112\0", 2), (b"xyz\0", 10)):
            add(f"{name}:{text.hex()}:{radix}", [call(name, A, P, radix)], a=text)
        add(f"{name}:null-end", [call(name, A, 0, 10)], a=b"123\0")

    for name in ("strlen", "strnlen"):
        for data in (b"\0", b"Ferriton\0", b"a\0tail\0", b"\xffabc\0"):
            add(f"{name}:{data.hex()}", [call(name, A, 3)] if name == "strnlen" else [call(name, A)], a=data)
    for name in ("strcmp", "strcasecmp", "strncmp", "strncasecmp", "memcmp"):
        for a, b in ((b"\0", b"\0"), (b"Ferriton\0", b"Ferriton\0"), (b"abc\0", b"abd\0"), (b"aBc\0", b"AbC\0"), (b"\xff\0", b"a\0")):
            args = (A, B, 3) if name in ("strncmp", "strncasecmp", "memcmp") else (A, B)
            add(f"{name}:{a.hex()}:{b.hex()}", [call(name, *args)], a=a, b=b)
    for name in ("strchr", "strchrnul", "strrchr", "rawmemchr", "memchr", "memrchr"):
        for char in (ord("r"), ord("z"), 0):
            if name == "rawmemchr" and char == ord("z"): continue  # rawmemchr requires a reachable match.
            args = (A, char, 8) if name in ("memchr", "memrchr") else (A, char)
            add(f"{name}:{char}", [call(name, *args)])
    for name in ("strstr", "strcasestr", "strpbrk", "strspn", "strcspn"):
        for needle in (b"\0", b"rit\0", b"RIT\0", b"xyz\0"):
            add(f"{name}:{needle.hex()}", [call(name, A, B)], b=needle)
    for needle in (b"\0", b"rit", b"xyz"):
        add(f"memmem:{needle.hex()}", [call("memmem", A, 8, B, len(needle))], b=needle)

    for name in ("memcpy", "mempcpy", "memmove", "bcopy", "memset", "bzero", "memccpy"):
        for count in (0, 1, 8, 24):
            if name == "bcopy": args = (A, D, count)
            elif name == "memset": args = (D, 0xab, count)
            elif name == "bzero": args = (D, count)
            elif name == "memccpy": args = (D, A, ord("r"), count)
            else: args = (D, A, count)
            add(f"{name}:{count}", [call(name, *args)])
    add("memmove:overlap-forward", [call("memmove", A + 2, A, 8)])
    add("memmove:overlap-backward", [call("memmove", A, A + 2, 6)])
    for name in ("strcpy", "stpcpy", "strncpy", "stpncpy", "strlcpy", "strcat", "strncat", "strlcat"):
        for data in (b"\0", b"Ferriton\0", b"a\0tail\0"):
            args = (D, A, 5) if name in ("strncpy", "stpncpy", "strlcpy", "strncat", "strlcat") else (D, A)
            add(f"{name}:{data.hex()}", [call(name, *args)], a=data, d=b"pre\0")
        if name in ("strncpy", "stpncpy", "strlcpy", "strncat", "strlcat"):
            add(f"{name}:zero-count", [call(name, D, A, 0)], d=b"pre\0")
    for name in ("basename", "dirname"):
        for data in (b"\0", b"/\0", b"/a/b/\0", b"file\0", b"///a//b\0"):
            add(f"{name}:{data.hex()}", [call(name, A)], a=data)
    add("strsep:caller-owned-pointer", [call("strsep", P, B)] * 4, a=b",a,,b\0", b=b",\0")
    add("strsep:null-string", [call("strsep", P, B)], pointer=0, b=b",\0")
    add("strtok_r:saveptr-continuation", [call("strtok_r", A, B, P)] + [call("strtok_r", 0, B, P)] * 3, a=b",a,,b\0", b=b",\0", pointer=0)
    add("strtok:static-continuation", [call("strtok", A, B)] + [call("strtok", 0, B)] * 3, a=b",a,,b\0", b=b",\0")
    for value in (0, 1, 0x12345678, 0xffffffff): add(f"l64a:{value}", [call("l64a", value)])
    for data in (b"\0", b"./01AB\0", b"zzzzzz\0"): add(f"a64l:{data.hex()}", [call("a64l", A)], a=data)
    for size in (0, 1, 16, 256, 65528, 65536): add(f"malloc:{size}", [call("malloc", size)])
    add("free:live-allocator-pointer-and-reuse", [call("malloc", 16), call("free", "@0"), call("malloc", 8), call("malloc", 24)])
    add("none:real-noop-entry", [call("none", 0x1234)])

    # Relocation and symbolic value callers sample every scalar helper category.
    for name, args in (("abs", (37,)), ("__ashldi3", (0x1234, 33)), ("__popcountdi2", (0x12345678,)), ("tolower", (65,)), ("ffs", (8,))):
        add(f"{name}:symbolic-relocated", [call(name, *args, symbolic=True)], base=0x8000)
    return cases


def main():
    cases = inputs()
    symbols = re.findall(r'\("([^"]+)", 0x[0-9a-f]+\)', (ROOT / "rust/arm-context-core/src/stubs/symbols.rs").read_text())
    covered = {call["name"] for case in cases for call in case["request"]["calls"]}
    assert set(symbols) == covered, sorted(set(symbols) ^ covered)
    HERE.mkdir(exist_ok=True)
    (HERE / "inputs.jsonl").write_text("".join(json.dumps(dict(fn="scenario", args=[json.dumps(case["request"], separators=(",", ":"))])) + "\n" for case in cases))
    (HERE / "inventory.json").write_text(json.dumps(dict(cases=len(cases), symbols=symbols, labels=[case["label"] for case in cases], source="D:/Github/Triton/src/stubs/triton-stubs.c", scope="ARM64 ABI caller state, pointer slots, allocator reuse, compiler helpers, relocation and scalar symbolic paths; finite executions, not exhaustive inputs"), indent=2) + "\n")
    print(f"{len(cases)} scenarios cover {len(covered)} symbols")


if __name__ == "__main__": main()
