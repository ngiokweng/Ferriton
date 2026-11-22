"""Characterize ARM32 CPU state plus original ARM/Thumb test instruction encodings."""
import ast
import json
import random
from pathlib import Path

HERE = Path(__file__).resolve().parent
SOURCE = HERE.parents[2] / "Triton/src/testers/arm32"


def case(ops):
    return {"fn": "scenario", "args": [json.dumps({"ops": ops}, separators=(",", ":"))]}


def decode(code, address="0x100002"):
    return dict(op="decode", code=code, address=address)


def literal_bytes(node):
    if isinstance(node, ast.Constant) and isinstance(node.value, bytes):
        return node.value
    if isinstance(node, ast.Tuple):
        for child in node.elts:
            if isinstance(child, ast.Constant) and isinstance(child.value, bytes):
                return child.value


def main():
    cases = [case([dict(op="info")])]
    regs = json.loads((HERE / "data/spec.json").read_text())["registers"]
    for reg in regs:
        n, bits = reg["name"], reg["bits"]
        cases.append(case([dict(op="reg", name=n), dict(op="write", name=n, value=hex((1 << bits)-1)), dict(op="read", name=n), dict(op="read", name="apsr"), dict(op="write", name=n, value=hex(1 << bits))]))
    cases.append(case([dict(op="overlap", a=a["name"], b=b["name"]) for a in regs for b in regs]))
    cases.append(case([dict(op="write", name="apsr", value="0xffffffff"), *[dict(op="read", name=n) for n in ("n", "z", "c", "v")], *[dict(op="write", name=n, value="0") for n in ("n", "z", "c", "v")], dict(op="read", name="apsr")]))
    cases.append(case([dict(op="write", name="pc", value="0x1001"), dict(op="read", name="pc"), dict(op="info"), dict(op="write", name="pc", value="0x2000"), dict(op="info"), decode("0020", "0"), dict(op="reset"), dict(op="info"), dict(op="thumb", value=False), decode("010080e2", "0")]))
    for callback in (False, True):
        cases.append(case(([dict(op="callbacks"), dict(op="callbacks")] if callback else []) + [dict(op="write", name="r0", value="0x12345678"), dict(op="read", name="r0"), dict(op="mem_write", address="0xfffffffffffffffe", data="aabbccdd"), dict(op="mem_read", address="0xfffffffffffffffe", size=5), dict(op="mem_defined", address="0xfffffffffffffffe", size=4), dict(op="mem_clear", address="0xffffffffffffffff", size=1), dict(op="mem_defined", address="0xfffffffffffffffe", size=4), dict(op="events"), dict(op="reset"), dict(op="read", name="r0"), dict(op="events")]))
    for size in range(66):
        cases.append(case([dict(op="mem_value_write", address="0x1000", size=size, value=hex((1 << (size*8))-1)), dict(op="mem_value", address="0x1000", size=size), dict(op="mem_value_write", address="0x1000", size=size, value=hex(1 << (size*8)))]))
    cases.append(case([dict(op="exclusive", address="0x1000", size=4), dict(op="is_exclusive", address="0x1003", size=2), dict(op="exclusive", address="0x1001", size=2, tag=False), dict(op="is_exclusive", address="0x1001", size=2), dict(op="reset"), dict(op="is_exclusive", address="0x1000", size=4)]))
    cases.append(case([*[dict(op="reg", name=n) for n in ("R0", "LR", "lr", "r13", "r15", "cpsr", "unknown", "İ")], *[decode(code) for code in ("", "0", "gg", "0 0", "00 0", "\t00\n", "ffffffff", "0000", "00")]]))
    counts = {False: 0, True: 0}
    # Read byte literals only; no emulation or imports from the original tests are needed.
    for path in sorted(SOURCE.glob("unicorn_test_*.py")):
        thumb = "thumb" in path.stem
        codes = []
        for node in ast.walk(ast.parse(path.read_text(encoding="utf-8"))):
            if isinstance(node, ast.Assign):
                try:
                    value = ast.literal_eval(node.value)
                except (ValueError, TypeError, SyntaxError):
                    continue
                if isinstance(value, (list, dict)):
                    for child in ast.walk(node.value):
                        if isinstance(child, ast.Tuple):
                            code = literal_bytes(child)
                            if code and len(code) in (2, 4):
                                codes.append(code.hex())
        codes = list(dict.fromkeys(codes))
        counts[thumb] += len(codes)
        for start in range(0, len(codes), 64):
            # Reset IT state between unrelated fixture encodings by using a fresh scenario
            # for IT instructions; other fixture batches deliberately retain decoder state.
            ops = [dict(op="thumb", value=thumb)]
            for code in codes[start:start+64]:
                if thumb and len(code) == 4 and int(code[2:4], 16) == 0xbf and int(code[:2], 16) & 15:
                    continue
                ops.append(decode(code))
            cases.append(case(ops))
    # Every valid IT condition/mask, mixed 16/32-bit instructions, reset, nested IT error.
    for cond in range(14):
        for mask in range(1, 16):
            code = bytes([(cond << 4) | mask, 0xbf]).hex()
            cases.append(case([dict(op="thumb", value=True), decode(code), decode("0020"), decode("0128"), decode("00f10100"), decode("0120"), decode("0020")]))
    cases.append(case([dict(op="thumb", value=True), decode("04bf"), decode("08bf"), dict(op="reset"), decode("0020"), decode("0120")]))
    rng = random.Random(0xA32_1599)
    for thumb in (False, True):
        for _ in range(80):
            codes = [rng.getrandbits(32).to_bytes(4, "little").hex() for _ in range(64)]
            cases.append(case([dict(op="thumb", value=thumb), *[decode(code) for code in codes]]))
    path = HERE / "inputs.jsonl"
    path.write_text("".join(json.dumps(c, separators=(",", ":")) + "\n" for c in cases), encoding="utf-8")
    print(f"wrote {len(cases)} scenarios; fixture encodings ARM={counts[False]}, Thumb={counts[True]}; 10240 random words; 210 IT blocks")


if __name__ == "__main__":
    main()
