"""Generate workloads; all expected results come from the native classes."""
import argparse
from collections import Counter
import json
import math
from pathlib import Path
import random
import re
import struct
import sys

HERE = Path(__file__).resolve().parent


def op(action, **fields): return {"op": action, **fields}


def build_cases():
    rows, invalid, seen, groups = [], set(), set(), Counter()

    def add(group, kind="range", operations=None, raw=None, malformed=False):
        request = raw if raw is not None else json.dumps({"kind": kind, "ops": operations or []}, separators=(",", ":"))
        if request in seen: return
        seen.add(request)
        if malformed: invalid.add(len(rows))
        rows.append({"fn": "scenario", "args": [request]})
        groups[group] += 1

    for kind in ("range", "register", "immediate"):
        add("defaults-copies", kind, [op("snapshot"), op("save"), op("self_assign"), op("restore"), op("reset")])
    for width in range(1, 513):
        offset = (512 - width) // 2
        add("all-range-widths", operations=[
            op("new", high=width - 1, low=0), op("save"),
            op("bits", high=width - 1 + offset, low=offset), op("self_assign"),
            op("high", value=512), op("restore"), op("low", value=width),
            op("save"), op("bits", high=0, low=511), op("restore"), op("reset"),
        ])
    boundaries = (0, 1, 7, 8, 31, 63, 127, 255, 510, 511, 512, 513, (1 << 32) - 1)
    for high in boundaries:
        for low in boundaries:
            for kind in ("range", "register", "immediate"):
                add("range-error-mutation-order", kind, [op("bits", high=high, low=low), op("save"),
                    op("high", value=low), op("low", value=high), op("restore"), op("self_assign")])
        add("constructor-error-preserves-old", operations=[op("new", high=63, low=0), op("save"),
            op("new", high=high, low=high + 1 if high < (1 << 32)-1 else 0)])

    ids = [0]
    for architecture, cpu in ((64, "aarch64"), (32, "arm32")):
        mapping = (HERE.parent / f"{cpu}-unit/data/mapping.rs").read_text()
        numbers = list(map(int, re.findall(r'^\((\d+), "', mapping, re.M)))
        ids += numbers
        for offset in range(0, len(numbers), 16):
            ops = []
            for number in numbers[offset:offset+16]:
                ops += [op("cpu", arch=architecture, id=number), op("save"), op("vas", value=1),
                        op("self_assign"), op("reset"), op("restore")]
            add("all-arm-cpu-specifications", "register", ops)
        for number in (0, 288, 319, 350, 357, 520, 1285, 1300, 1301, 1305):
            add("cpu-factory-invalid-and-cross-architecture", "register", [op("cpu", arch=architecture, id=number), op("save"), op("restore")])

    def register(number=288, name="x", parent=288, high=63, low=0, mutable=True):
        return op("new", id=number, name=name, parent=parent, high=high, low=low, mutable=mutable)

    for name in ("", "x0", "UPPER", "暫存器🙂", "a\x00b", "e\u0301", "\n\t\\\""):
        add("register-name-and-id-only-equality", "register", [register(name=name), op("save"),
            register(name="different", parent=1285, high=0, mutable=False), op("vas", value=14),
            op("self_assign"), op("restore"), op("shift_immediate", value=0xffffffff)])
    for left in ((7,0), (15,8), (15,0), (63,0), (511,0), (0,0)):
        for right in ((7,0), (15,8), (15,0), (63,32), (511,0), (511,511)):
            for parent in (288,1285):
                add("register-range-overlap", "register", [register(high=left[0],low=left[1]),op("save"),
                    register(319,parent=parent,high=right[0],low=right[1]),op("high",value=0)])
    for kind in ("register", "immediate"):
        for shift in range(16):
            add("inherited-shifts-and-copies",kind,[op("shift",value=shift),op("shift_immediate",value=0xffffffff),
                op("shift_register",value=1288),op("subtracted",value=True),op("save"),op("reset"),op("restore")])
        for vas in range(16):
            add("inherited-vas-and-copies",kind,[op("vas",value=vas),op("vector_index",value=-2147483648),
                op("save"),op("vector_index",value=2147483647),op("self_assign"),op("restore")])
        for extension in range(16):
            add("inherited-extension-errors",kind,[op("extend",value=extension)]+[
                op("extend_size",value=width) for width in (0,1,7,8,16,24,32,64,65,128,0xffffffff)]+[op("save"),op("restore")])
    for value in (0,1,255,256,65535,65536,0xffffffff,1<<32,0x8000000000000000,(1<<64)-1):
        for size in (0,1,2,3,4,8,10,16,32,64,65,0xffffffff):
            add("integer-immediate-sizes-and-truncation","immediate",[op("new",value=value,size=size),op("save"),
                op("shift_immediate",value=31),op("set_value",value=(1<<64)-1,size=size),op("self_assign"),
                op("set_value",value=256,size=1),op("restore")])
    rng=random.Random(0x4152434856414c)
    for _ in range(128):
        add("seeded-immediate-comparisons","immediate",[op("new",value=rng.getrandbits(64),size=rng.choice((1,2,4,8,10,16,32,64))),
            op("save"),op("new",value=rng.getrandbits(64),size=rng.choice((1,2,4,8,10,16,32,64))),op("bits",high=511,low=0)])
        add("seeded-register-id-ordering","register",[register(rng.choice(ids),parent=rng.choice(ids)),op("save"),
            register(rng.choice(ids),parent=rng.choice(ids)),op("low",value=rng.randrange(514))])
    float_bits={0,1,1<<63,0x7ff0000000000000,0xfff0000000000000,0x7ff0000000000001,0x7ff8000000000000,0x7fffffffffffffff,0xffffffffffffffff}
    for exponent in (-1074,-1022,-150,-149,-127,-126,-26,-25,-24,-15,-14,0,14,15,16,127,128,1023):
        center=math.ldexp(1.0,exponent)
        for value in (center,math.nextafter(center,0),math.nextafter(center,math.inf),center*1.5):
            for sign in (1,-1):
                float_bits.add(struct.unpack('<Q',struct.pack('<d',sign*value))[0])
    for exp in range(32):
        for mantissa in (0,1,511,512,1022,1023):
            for sign in (0,0x8000):
                value=struct.unpack('<e',struct.pack('<H',sign|(exp<<10)|mantissa))[0]
                float_bits.add(struct.unpack('<Q',struct.pack('<d',value))[0])
    float_bits.update(rng.getrandbits(64) for _ in range(256))
    operations=[op("float",bits=bits,size=size,endian=endian) for bits in sorted(float_bits)
                for size in (2,4,8) for endian in (0,1)]
    for offset in range(0,len(operations),48):
        add("floating-encodings-endian-half-truncation","immediate",operations[offset:offset+48]+[op("save"),op("self_assign"),op("restore")])
    for size in (0,1,3,5,10,64,0xffffffff):
        add("float-invalid-sizes","immediate",[op("new",value=123,size=8),op("save"),op("float",bits=0,size=size,endian=0)])
    capture=HERE/'original-test-inputs.jsonl'
    for row in map(json.loads,capture.read_text().splitlines()): add("original-test-calls",raw=row['args'][0])
    for raw in ('','null','[]','{}','{"kind":"range","ops":null}','{"kind":[],"ops":[]}',
                '{"kind":"range","ops":[null]}','{"kind":"range","ops":[{}]}'):
        add("invalid-protocol",raw=raw,malformed=True)
    for name in (None,True,0,[],{},"wrong","new\x00","\ud800"):
        add("invalid-names",operations=[op(name)],malformed=True)
    for name in ('high','low'):
        for value in (None,True,-1,1.0,1<<32,'0',[],{}):
            add("strict-integers",operations=[op('high',value=7),op(name,value=value)],malformed=True)
    for extra in ('NaN','Infinity','-Infinity','"\\ud800"','['*200+'0'+']'*200):
        add("ignored-json-fields",raw='{"kind":"range","ops":[{"op":"snapshot","extra":'+extra+'}]}')
    add("duplicate-keys",raw='{"kind":"wrong","kind":"range","ops":[{"op":"high","value":-0}]}')
    add("deep-json",raw='{"kind":"range","ops":[],"extra":'+'['*1500+'0'+']'*1500+'}')
    return rows,invalid,groups


def main():
    parser=argparse.ArgumentParser(description=__doc__); parser.add_argument('--check',action='store_true'); args=parser.parse_args()
    rows,invalid,groups=build_cases()
    if args.check:
        sys.path.insert(0,str(HERE.parent/'reference'))
        from architecture_values import scenario
        errors,actions,kinds=Counter(),Counter(),Counter(); widths=set(); cpu_ids={32:set(),64:set()}
        for index,row in enumerate(rows):
            left=scenario(*row['args']); assert left==scenario(*row['args']),('unstable',index)
            result=json.loads(left)
            if index in invalid: assert result=='invalid request',(index,result); continue
            if result=='invalid request':
                assert groups['deep-json'] and index==len(rows)-1; continue
            request=json.loads(row['args'][0]); kinds[request['kind']]+=1
            for operation,observation in zip(request['ops'],result,strict=True):
                actions[operation['op']]+=1
                if 'error' in observation: errors[observation['error']]+=1
                elif request['kind']=='range': widths.add(observation['state']['bits'])
                if operation['op']=='cpu' and 'error' not in observation: cpu_ids[operation['arch']].add(operation['id'])
        assert set(range(1,513))<=widths
        report={'scenario_count':len(rows),'groups':dict(groups),'kinds':dict(kinds),'operations':dict(actions),
                'native_operations':sum(actions.values()),'range_widths':512,'errors':dict(errors),
                'cpu_register_ids':{key:sorted(value) for key,value in cpu_ids.items()},'oracle_runs_per_case':2}
        (HERE/'input-validation.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    (HERE/'inputs.jsonl').write_text(''.join(json.dumps(row)+'\n' for row in rows),encoding='utf-8')
    print(json.dumps({'scenarios':len(rows),'groups':dict(groups),'checked_twice':args.check},indent=2))


if __name__=='__main__': main()
