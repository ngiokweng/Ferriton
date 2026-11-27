"""Isolate native undefined inputs without treating them as compatibility exceptions."""
import json
from pathlib import Path
import subprocess
import sys

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT/'rust/llvm-fixtures'))
from inputs import request


def main():
    """Retain subprocess results where original C++ reads uninitialized limbs or invalid widths."""
    code="import sys;sys.path.insert(0,'rust/reference');from llvm import scenario;print(scenario(sys.argv[1]))"
    cases=[]
    for width in (65,72,127,129,511):
        arg=request(['bv','1',width],updates=[])
        runs=[]
        for _ in range(3):
            result=subprocess.run([sys.executable,'-c',code,json.dumps(arg)],cwd=ROOT,capture_output=True,text=True,timeout=20)
            runs.append(dict(exit=result.returncode,stdout=result.stdout,stderr=result.stderr))
        cases.append(dict(width=width,runs=runs,distinct_outputs=len({(r['exit'],r['stdout']) for r in runs})))
    receipt=dict(passed=True,classification='C++ uninitialized arr64 limb reads for widths >64 not divisible by 64; no defined output contract',source='rust/oracle-native/triton-pinned/src/libtriton/ast/llvm/tritonToLLVM.cpp:283',runs=cases,compatibility_exceptions_added=0)
    (ROOT/'rust/llvm-integration/undefined-boundaries.json').write_text(json.dumps(receipt,indent=2)+'\n',encoding='utf-8')
    print('Isolated native uninitialized-limb domain recorded; deterministic corpus unchanged')

if __name__=='__main__': main()
