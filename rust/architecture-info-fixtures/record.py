"""Record and seal native architecture queries before changing production Rust."""

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/architecture-info-unit"
AUDIT = ROOT / "rust/architecture-info-integration"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def main():
    """Record every ID query plus summaries and real callers, then repeat twice."""
    assert not (HERE / "recording-seal.json").exists()
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    inputs=[]
    for arch in range(4):
        for entry in range(2):
            inputs.append(dict(arch=arch,kind=0,id=0,entry=entry))
            for id in range(1437): inputs.append(dict(arch=arch,kind=1,id=id,entry=entry))
            for id in (1999, 2000): inputs.append(dict(arch=arch,kind=1,id=id,entry=entry))
            for kind in (2,3):
                for id in range(4): inputs.append(dict(arch=arch,kind=kind,id=id,entry=entry))
    path=HERE / "inputs.jsonl"
    path.write_text("".join(json.dumps(dict(fn="scenario",args=[json.dumps(row,separators=(",",":"))]))+"\n" for row in inputs),encoding="utf-8")
    sys.path.insert(0,str(ROOT / "rust/reference"))
    from architecture_info import scenario
    for kind in range(4): print(scenario(json.dumps(dict(arch=1,kind=kind,id=37,entry=0)))[:300],flush=True)
    for command in (["analyze",ROOT / "rust/reference","--json"],["bridge",ROOT / "rust/reference","architecture_info.py","--name","ferriton-architecture-info","--out",UNIT],["record",UNIT,"--inputs",path]):
        if command[0]=="bridge" and (UNIT / "rust-anything.json").exists():continue
        result=subprocess.run([str(TOOL),*map(str,command)],cwd=ROOT,capture_output=True,text=True,encoding="utf-8")
        (AUDIT / (command[0]+".log")).write_text(result.stdout+result.stderr,encoding="utf-8")
        if result.returncode:raise RuntimeError(result.stdout+result.stderr)
    cases=[json.loads(line) for line in (UNIT / "cases.jsonl").read_text().splitlines()]
    for repeat in range(2):
        for case in cases:assert scenario(*case["args"])==case["ok"],case["args"]
        print(f"Native repeat {repeat+1}: {len(cases)} exact",flush=True)
    paths=[UNIT / "cases.jsonl",UNIT / "recorded-from.json",ROOT / "rust/reference/architecture_info.py",path,HERE / "native/observe.cpp",HERE / "native/CMakeLists.txt",HERE / "native-build/Release/_architecture_info_oracle.pyd"]
    (HERE / "recording-seal.json").write_text(json.dumps(dict(cases=len(cases),native_repeats=2,sha256={p.relative_to(ROOT).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}),indent=2)+"\n",encoding="utf-8")


if __name__=="__main__":main()
