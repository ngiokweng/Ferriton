"""Assemble SIMD inputs and inventory pinned native decoder and handler coverage."""

import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(ROOT / "target/f4f-tools"), str(ROOT / "rust/reference")]
from keystone import Ks, KS_ARCH_ARM64
from aarch64_dataflow import _native


def main():
    """Write immutable input programs and native inventory, including source limits."""
    assembler = Ks(KS_ARCH_ARM64, 0)
    t, _directory = _native()
    programs, inventory = [], []

    def add(name, *assembly):
        code = [bytes(assembler.asm(text, 0x4000 + index * 4)[0]).hex()
                for index, text in enumerate(assembly)]
        programs.append(dict(name=name, assembly=list(assembly), blocks=[dict(address=0x4000, code=code)]))
        for text, binary in zip(assembly, code):
            ctx = t.TritonContext(t.ARCH.AARCH64)
            ctx.setConcreteRegisterValue(ctx.registers.x11, 0x1000)
            inst = t.Instruction(bytes.fromhex(binary))
            inst.setAddress(0x4000)
            error, fault = None, None
            try:
                fault = ctx.processing(inst)
            except Exception as caught:
                error = str(caught)
            inventory.append(dict(assembly=text, code=binary, type=inst.getType(), text=str(inst), fault=fault, error=error,
                operands=[dict(kind=o.getType(), bits=o.getBitSize(), text=str(o)) for o in inst.getOperands()]))

    for arrangement in ("16b", "8b", "8h", "4h", "4s", "2s", "2d"):
        for count in (3, 4):
            for replicate in (False, True):
                name = f"ld{count}" + ("r" if replicate else "")
                registers = ", ".join(f"v{i}.{arrangement}" for i in range(count))
                total = int(arrangement[:-1]) * {"b": 1, "h": 2, "s": 4, "d": 8}[arrangement[-1]]
                stride = count * ({"b": 1, "h": 2, "s": 4, "d": 8}[arrangement[-1]] if replicate else total)
                for suffix, offset in (("base", ""), ("immediate", f", #{stride}"), ("register", ", x3")):
                    add(f"{name}-{arrangement}-{suffix}", f"{name} {{{registers}}}, [x11]{offset}")
    for count in (3, 4):
        registers = ", ".join(f"v{i}.1d" for i in range(count))
        add(f"ld{count}r-1d", f"ld{count}r {{{registers}}}, [x11], #{count * 8}")
        # Native throws Invalid VAS for single-element structure loads.
        for size in ("b", "h", "s", "d"):
            registers = ", ".join(f"v{i}.{size}" for i in range(count))
            add(f"ld{count}-lane-{size}", f"ld{count} {{{registers}}}[0], [x11]")
    for arrangement in ("16b", "8b", "8h", "4h", "4s", "2s", "2d"):
        if arrangement != "2d":
            add("movi-" + arrangement, f"movi v2.{arrangement}, #0x81")
    add("movi-2d", "movi v2.2d, #0xff00ff00ff00ff00")
    add("movi-1d", "movi d2, #0xff00ff00ff00ff00")
    for arrangement, shifts in (("8h", (8,)), ("4h", (8,)), ("4s", (8, 16, 24)), ("2s", (8, 16, 24))):
        for shift in shifts:
            add(f"movi-{arrangement}-lsl-{shift}", f"movi v2.{arrangement}, #0x81, lsl #{shift}")
    for shift in (8, 16):
        add(f"movi-msl-{shift}", f"movi v2.4s, #0x81, msl #{shift}")
    for op in ("add", "sub", "mul"):
        for arrangement in ("16b", "8b", "8h", "4h", "4s", "2s", "2d"):
            if op == "mul" and arrangement == "2d":
                continue
            add(f"{op}-{arrangement}", f"{op} v2.{arrangement}, v1.{arrangement}, v3.{arrangement}")
    for op in ("and", "bic", "eor", "orr", "orn"):
        for arrangement in ("16b", "8b"):
            add(f"{op}-{arrangement}", f"{op} v2.{arrangement}, v1.{arrangement}, v3.{arrangement}")
    for op in ("neg", "mvn", "rbit", "rev16", "rev32", "rev64", "cls", "clz"):
        for arrangement in ("16b", "8b"):
            add(f"{op}-{arrangement}", f"{op} v2.{arrangement}, v1.{arrangement}")
    for dst, src in (("v2.16b", "v1.16b"), ("v2.8b", "v1.8b"), ("v2.d[1]", "x1"),
                     ("v2.s[2]", "w1"), ("v2.b[3]", "v1.b[7]"), ("w2", "v1.s[0]"), ("x2", "v1.d[1]")):
        add("mov-" + dst + "-" + src, f"mov {dst}, {src}")
    for dst, src in (("w2", "v1.b[0]"), ("w2", "v1.b[15]"), ("w2", "v1.h[3]"), ("w2", "v1.s[3]"), ("x2", "v1.d[0]")):
        add("umov-" + src, f"umov {dst}, {src}")
    for dst, src in (("s2", "s1"), ("d2", "d1"), ("s2", "w1"), ("w2", "s1"), ("d2", "x1"),
                     ("x2", "d1"), ("d2", "#1.5"), ("s2", "#-2.0"), ("v2.d[1]", "x1"), ("x2", "v1.d[1]")):
        add("fmov-" + dst + "-" + src, f"fmov {dst}, {src}")
    for dst, src in (("8b", "8h"), ("4h", "4s"), ("2s", "2d")):
        add("xtn-" + dst, f"xtn v2.{dst}, v1.{src}")
    add("deinterleave-transform-store", "ld3 {v0.16b, v1.16b, v2.16b}, [x11], #48",
        "eor v2.16b, v2.16b, v3.16b", "str q2, [x11]", "umov w2, v2.b[3]")
    add("replicate-pack-store", "ld4r {v0.4s, v1.4s, v2.4s, v3.4s}, [x11], #16",
        "xtn v2.4h, v1.4s", "str d2, [x11]", "fmov x2, d2")
    add("constant-vector-roundtrip", "movi v2.16b, #0x81", "str q2, [x11]", "ldr q1, [x11]", "mov w2, v1.s[0]")
    (HERE / "programs.json").write_text(json.dumps(programs, indent=2) + "\n", encoding="utf-8")
    (HERE / "inventory.json").write_text(json.dumps(inventory, indent=2) + "\n", encoding="utf-8")
    with (HERE / "inputs.jsonl").open("w", encoding="utf-8") as stream:
        for index in range(len(programs)):
            requests = [(s, s % 8, e, 0) for s in range(8) for e in (0, 1)]
            requests += [(7, m, e, 0) for e in (2, 3, 4, 5) for m in (0, 2, 6)]
            requests += [(7, 2, e, h) for h in range(1, 13) for e in (0, 1)]
            for seed, modes, entry, hook in requests:
                arg = dict(program=index, seed=seed, modes=modes, entry=entry, hook=hook)
                stream.write(json.dumps(dict(fn="scenario", args=[json.dumps(arg, separators=(",", ":"))])) + "\n")
    print(dict(programs=len(programs), requests=len(programs) * len(requests),
               native_errors=[r for r in inventory if r["error"] or r["fault"]]))


if __name__ == "__main__":
    main()
