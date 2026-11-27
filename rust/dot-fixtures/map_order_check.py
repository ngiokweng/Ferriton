"""Validate the DOT metadata ordering model against this host's MSVC unordered_map."""

import hashlib
import json
from pathlib import Path
import subprocess

ROOT=Path(__file__).resolve().parents[2]
SOURCE=ROOT/'rust/dot-fixtures/native/map-order.cpp'
TARGET=ROOT/'target/dot-map-order-check'
MASK=(1<<64)-1


def digest(path):
    """Fingerprint one exact native compiler input or output."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def hashed(key):
    """Compute MSVC std::hash<size_t> on the retained x64 little-endian host."""
    value=14695981039346656037
    for byte in key.to_bytes(8,'little'):
        value=((value^byte)*1099511628211)&MASK
    return value


def ordered(ids):
    """Model default map insertion and rehash while duplicate assignments keep their slot."""
    order=[]
    buckets=8
    seen=set()
    def insert(items,key):
        bucket=hashed(key)&(buckets-1)
        index=next((i for i,x in enumerate(items) if hashed(x)&(buckets-1)==bucket),len(items))
        items.insert(index,key)
    for key in ids:
        if key in seen:continue
        if len(order)+1>buckets:
            buckets=buckets*8 if buckets<512 else buckets*2
            previous=order
            order=[]
            for existing in previous:insert(order,existing)
        insert(order,key)
        seen.add(key)
    return order,buckets


def main():
    """Build a standalone map observer, then compare full iteration order across39 workloads."""
    TARGET.mkdir(parents=True,exist_ok=True)
    compiled=subprocess.run(['cl.exe','/nologo','/EHsc','/O2',str(SOURCE),'/Fo'+str(TARGET/'probe.obj'),'/Fe'+str(TARGET/'probe.exe')],cwd=ROOT,capture_output=True,text=True,encoding='utf-8',errors='replace')
    if compiled.returncode:raise RuntimeError(compiled.stdout+compiled.stderr)
    rows=[]
    for count in [1,2,8,9,63,64,65,511,512,513,1024,1025,2049]:
        for seed in [1,0x6a09e667f3bcc909,0xffffffffffffffff]:
            native=json.loads(subprocess.check_output([str(TARGET/'probe.exe'),str(count),str(seed)],text=True))
            order,buckets=ordered(native['ids'])
            assert order==native['order'] and buckets==native['buckets'],(count,seed)
            rows.append(dict(count=count,seed=str(seed),buckets=buckets,unique_ids=len(order),native_order_sha256=hashlib.sha256(json.dumps(native['order']).encode()).hexdigest(),passed=True))
    compiler=Path(subprocess.check_output(['where.exe','cl.exe'],text=True).splitlines()[0])
    include=compiler.parents[3]/'include'
    paths=[SOURCE,Path(__file__),TARGET/'probe.exe',compiler,include/'xhash',include/'type_traits']
    value=dict(passed=True,host='Windows x64 MSVC19.51, STL14.51.36231',cases=len(rows),rows=rows,
        files={p.relative_to(ROOT).as_posix() if p.is_relative_to(ROOT) else str(p):digest(p) for p in paths},
        scope='Full native iteration and bucket count for sparse u64 keys, duplicate assignments, collisions and growth through4096 buckets; operator/native DOT observations recorded separately')
    (ROOT/'rust/dot-fixtures/native/map-order-validation.json').write_text(json.dumps(value,indent=2)+'\n',encoding='utf-8')
    print('39/39 native MSVC full map orders and bucket counts match')


if __name__=='__main__':main()
