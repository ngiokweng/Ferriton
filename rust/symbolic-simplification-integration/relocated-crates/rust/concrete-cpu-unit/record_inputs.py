"""Record native state sequences and the existing ARM decoder workloads, twice."""
import collections
import hashlib
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(ROOT / "reference"))
import concrete_cpu


def main():
    workloads, stats, errors = [], collections.Counter(), collections.Counter()
    specs = {arch: json.loads((ROOT / f'{unit}-unit/data/spec.json').read_text())["registers"] for arch, unit in ((64, "aarch64"), (32, "arm32"))}
    for arch, unit in ((64, "aarch64"), (32, "arm32")):
        names = {r["name"]: r["id"] for r in specs[arch]}
        workloads.append(dict(arch=arch, ops=[dict(op="info")]))
        for r in specs[arch]:
            workloads.append(dict(arch=arch, ops=[dict(op="reg", id=r["id"]), dict(op="id", name=r["name"].upper()),
                dict(op="write", id=r["id"], value=hex((1 << r["bits"])-1)), dict(op="read", id=r["id"]),
                dict(op="write", id=r["id"], value=hex(1 << r["bits"])), dict(op="read", id=r["id"])]))
        workloads.append(dict(arch=arch, ops=[dict(op="reg", id=0), dict(op="read", id=0), dict(op="write", id=0, value="0x0"),
            dict(op="reg", id=1285 if arch == 64 else 288), dict(op="read", id=1285 if arch == 64 else 288),
            *[dict(op="id", name=n) for n in ("", "unknown", "r13", "lr", "cpsr", "x0\0", "寄存器", "İ", "K")]]))
        for line in (ROOT / f"{unit}-unit/inputs.jsonl").read_text(encoding="utf-8").split("\n"):
            if not line:
                continue
            original = json.loads(json.loads(line)["args"][0])
            if not isinstance(original, dict) or not isinstance(original.get("ops"), list):
                continue
            ops = []
            for old in original["ops"]:
                if not isinstance(old, dict):
                    continue
                op = old.copy()
                name = op.get("op")
                if name in ("callbacks", "events", "overlap"):
                    continue
                if name == "reset":
                    op["op"] = "clear"
                if name in ("reg", "read", "write"):
                    if op.get("name", "").lower() not in names:
                        op = dict(op="id", name=op.get("name", ""))
                    else:
                        op["id"] = names[op.pop("name").lower()]
                if name == "exclusive":
                    op.setdefault("tag", True)
                if name == "decode":
                    op.setdefault("address", "0x0")
                if "address" in op:
                    try:
                        op["address"] = int(op["address"], 0)
                    except (TypeError, ValueError):
                        continue
                if "value" in op and op["op"] in ("write", "mem_value_write"):
                    try:
                        v = int(op["value"], 0)
                        if v < 0 or v.bit_length() > 512:
                            continue
                        op["value"] = hex(v)
                    except (ValueError, TypeError):
                        continue
                for field in ("code", "data"):
                    if field in op:
                        try:
                            op[field] = bytes.fromhex(op[field]).hex()
                        except (TypeError, ValueError):
                            break
                else:
                    # The adapter validates the complete request before executing anything.
                    if concrete_cpu.scenario(json.dumps(dict(arch=arch, ops=[op]))) != '"invalid request"':
                        ops.append(op)
            if ops:
                workloads.append(dict(arch=arch, ops=ops))
        for size in range(66):
            ops = [dict(op="mem_value_write", address=(1 << 64)-2, size=size, value="0xff"),
                   dict(op="mem_value", address=(1 << 64)-2, size=size),
                   dict(op="exclusive", address=(1 << 64)-2, size=size, tag=True),
                   dict(op="is_exclusive", address=0, size=1), dict(op="clear"),
                   dict(op="is_exclusive", address=0, size=1)]
            workloads.append(dict(arch=arch, ops=ops))
        for size in (1, 2, 4, 8, 10, 16, 32, 64):
            value = (1 << (size*8))-1
            ops = [dict(op="mem_value_write", address=(1 << 64)-1, size=size, value=hex(value)),
                   dict(op="mem_read", address=(1 << 64)-1, size=size), dict(op="mem_value", address=(1 << 64)-1, size=size)]
            if size < 64:
                ops += [dict(op="mem_value_write", address=0, size=size, value=hex(value+1)), dict(op="mem_read", address=0, size=size)]
            workloads.append(dict(arch=arch, ops=ops))
    unique = {json.dumps(w, separators=(",", ":")): w for w in workloads}
    inputs = []
    for request, w in unique.items():
        first = concrete_cpu.scenario(request)
        assert first == concrete_cpu.scenario(request), "unstable oracle"
        assert first != '"invalid request"', w
        for op, result in zip(w["ops"], json.loads(first), strict=True):
            stats[op["op"]] += 1
            if isinstance(result, dict) and "error" in result:
                errors[result["error"]] += 1
        inputs.append(json.dumps(dict(fn="scenario", args=[request]), ensure_ascii=True))
    (HERE / "inputs.jsonl").write_text("\n".join(inputs)+"\n", encoding="utf-8")
    fingerprints = {}
    for row in concrete_cpu._oracle.source_fingerprints.strip("|").split("|"):
        name, sha = row.split("=")
        fingerprints[name] = sha
    report = dict(scenarios=len(inputs), runs_per_case=2, operations=dict(stats), errors=dict(errors),
                  native_source_fingerprints=fingerprints, helper_sha256=hashlib.sha256(Path(concrete_cpu._oracle.__file__).read_bytes()).hexdigest())
    (HERE / "input-validation.json").write_text(json.dumps(report, indent=2)+"\n", encoding="utf-8")
    print(json.dumps(dict(scenarios=len(inputs), operations=sum(stats.values()), decodes=stats["decode"], errors=sum(errors.values())), indent=2))


if __name__ == "__main__":
    main()
