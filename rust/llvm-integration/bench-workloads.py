"""Measure warmed successful module paths without changing recording weights or comparison rules."""
import hashlib
import importlib
import json
from pathlib import Path
import statistics
import sys
import time

ROOT=Path(__file__).resolve().parents[2]


def main():
    """Time exact recorded export/O3/reverse requests through both public bridge functions."""
    sys.path[:0]=[str(ROOT/'rust/reference'),str(ROOT/'rust/llvm-unit/python')]
    original=importlib.import_module('llvm').scenario
    port=importlib.import_module('ferriton_llvm').scenario
    corpus=[json.loads(line) for line in (ROOT/'rust/llvm-unit/cases.jsonl').read_text(encoding='utf-8').split('\n') if line]
    groups={'raw-export':[],'O3-export':[],'O3-reverse':[]}
    for case in corpus:
        try: arg=json.loads(case['args'][0]); result=json.loads(case['ok'])
        except (ValueError,TypeError): continue
        if not isinstance(arg,dict) or not isinstance(result,dict) or 'error' in result: continue
        if arg['op']=='lift': name='O3-export' if arg['optimize'] else 'raw-export'
        elif arg['op']=='simplify' and result['output'] is not None: name='O3-reverse'
        else: continue
        groups[name].append(case)
    results={}
    for name,cases in groups.items():
        # Fixed stride limits wall time while keeping the original case order and width mix.
        selected=cases[::max(1,len(cases)//60)]
        for function in (original,port):
            for case in selected: assert function(*case['args'])==case['ok']
        values=[[],[]]
        for round_index in range(9):
            for implementation in ([0,1] if round_index%2==0 else [1,0]):
                function=(original,port)[implementation]
                start=time.perf_counter_ns()
                outputs=[function(*case['args']) for case in selected]
                elapsed=time.perf_counter_ns()-start
                assert outputs==[case['ok'] for case in selected]
                values[implementation].append(elapsed/len(selected))
        old,new=map(statistics.median,values)
        results[name]=dict(cases=len(selected),rounds=9,native_ns_per_call=old,rust_ns_per_call=new,speedup=old/new,native_samples=values[0],rust_samples=values[1])
    paths=[Path(__file__),ROOT/'rust/llvm-unit/cases.jsonl',ROOT/'rust/llvm-unit/python/ferriton_llvm/_native.pyd',ROOT/'target/debug/ferriton_llvm.dll']
    receipt=dict(passed=True,workloads=results,sha256={p.relative_to(ROOT).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in paths})
    (Path(__file__).parent/'bench-workloads.json').write_text(json.dumps(receipt,indent=2)+'\n')
    print(json.dumps(results,indent=2))

if __name__=='__main__': main()
