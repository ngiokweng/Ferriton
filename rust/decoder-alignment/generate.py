"""Build deterministic decoder inputs without consulting either implementation's output."""

import json
from pathlib import Path
import random

ROOT = Path(__file__).resolve().parents[2]
OUTPUT = Path(__file__).with_name("inputs.jsonl")


def generate():
    """Write exhaustive Thumb16, seeded 32-bit words, truncations and existing real bytecodes."""
    rng = random.Random(0x507)
    cases = []
    counts = {}
    for arch in ("aarch64", "arm32", "thumb"):
        buffers = []
        if arch == "thumb":
            buffers.extend({"code": value.to_bytes(2, "little").hex()} for value in range(65536))
        buffers.extend({"code": rng.getrandbits(32).to_bytes(4, "little").hex(),
                        "address": hex((rng.getrandbits(62) << 2) & 0xffffffffffffffff)}
                       for _ in range(4096))
        buffers.extend({"code": rng.randbytes(size).hex(), "address": hex(address)}
                       for size in range(17) for address in (0, 1, 0x1000, 0xfffffffffffffff0))
        unit = ROOT / ("rust/aarch64-unit" if arch == "aarch64" else "rust/arm32-unit")
        for line in (unit / "cases.jsonl").read_text(encoding="utf-8").splitlines():
            row = json.loads(line)
            try:
                operations = json.loads(row["args"][0])["ops"]
            except (ValueError, KeyError, TypeError, IndexError):
                continue
            for operation in operations:
                if isinstance(operation, dict) and operation.get("op") == "decode":
                    buffers.append({key: operation[key] for key in ("code", "address") if key in operation})
        counts[arch] = len(buffers)
        for offset in range(0, len(buffers), 128):
            request = json.dumps({"arch": arch, "buffers": buffers[offset:offset+128]},
                                 sort_keys=True, separators=(",", ":"))
            cases.append({"fn": "scenario", "args": [request]})
    OUTPUT.write_text("".join(json.dumps(row, separators=(",", ":")) + "\n" for row in cases),
                      encoding="utf-8")
    OUTPUT.with_name("coverage.json").write_text(json.dumps({"seed": 0x507, "buffers": counts,
        "scenarios": len(cases), "thumb16_exhaustive_words": 65536,
        "arbitrary_32bit_words_per_arch": 4096,
        "scope": "finite deterministic witnesses; alignment is source-proven, not all-opcode exhaustion"},
        indent=2) + "\n", encoding="utf-8")
    print(counts, "scenarios", len(cases))


if __name__ == "__main__":
    generate()
