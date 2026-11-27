"""Measure recorded Solver caller workloads, including their Python/native bridge."""

import hashlib
import importlib
import json
from pathlib import Path
import re
import statistics
import subprocess
import sys
import time

ROOT=Path(__file__).resolve().parents[2]
UNIT=ROOT / "rust/solver-unit"
AUDIT=Path(__file__).resolve().parent


def implementation(mode):
    """Load the original observer or generated Rust wrapper under the same interpreter."""
    sys.path[:0]=[str(ROOT / "rust/reference"),str(UNIT / "python")]
    return importlib.import_module("solver" if mode=="native" else "ferriton_solver").scenario


def cases():
    """Choose recorded successful inputs deterministically for each operation and backend."""
    candidates={}
    for index,line in enumerate((UNIT / "cases.jsonl").read_text(encoding="utf-8").split("\n")):
        if not line: continue
        case=json.loads(line)
        try:
            arg=json.loads(case["args"][0])
            value=json.loads(case["ok"])
            if not isinstance(arg,dict) or isinstance(value,dict) and "error" in value: continue
            if arg["op"] not in ("sat","model","models","evaluate","simplify"): continue
            if arg["arch"]!=1 or arg["width"] not in (8,65,512): continue
            key=(arg["backend"],arg["op"])
            candidates.setdefault(key,[]).append((index,case,arg))
        except (ValueError,KeyError,TypeError): continue
    def enumeration_priority(item):
        _,_,arg=item
        text=json.dumps(arg["expr"])
        variables={int(match) for match in re.findall(r'"var", (\d)',text)}
        root=arg["expr"][0]
        if root=="land" and '"bvult"' in text and len(variables)>1:
            priority=3-len(variables)
        else: priority=2 if root=="bvult" else 4
        return priority,-arg["limit"],item[0]
    groups={}
    for key,items in candidates.items():
        if key[1]=="models": items.sort(key=enumeration_priority)
        selected,seen=[],set()
        for item in items:
            arg=item[2]
            fingerprint=(arg["width"],json.dumps(arg["expr"]))
            if fingerprint in seen or sum(g[2]["width"]==arg["width"] for g in selected)>=3: continue
            seen.add(fingerprint)
            selected.append(item)
        groups[key]=selected
    return groups


def main():
    """Retain cold initialization separately from warmed per-query distributions."""
    groups=cases()
    if len(sys.argv)>1:
        start=time.perf_counter_ns()
        function=implementation(sys.argv[1])
        case=next(iter(groups.values()))[0][1]
        assert function(*case["args"])==case["ok"]
        print(json.dumps(dict(initialization_and_first_query_ns=time.perf_counter_ns()-start)))
        return
    results=[]
    functions={mode:implementation(mode) for mode in ("native","rust")}
    for (backend,op),group in sorted(groups.items()):
        for function in functions.values():
            for _,case,_ in group: assert function(*case["args"])==case["ok"]
        samples={mode:[] for mode in functions}
        for repeat in range(9):
            for mode in (("native","rust") if repeat%2==0 else ("rust","native")):
                start=time.perf_counter_ns()
                for _,case,_ in group: result=functions[mode](*case["args"])
                samples[mode].append((time.perf_counter_ns()-start)/len(group))
        medians={mode:statistics.median(values) for mode,values in samples.items()}
        results.append(dict(backend=backend,operation=op,recorded_case_indices=[i for i,_,_ in group],
                            samples_per_query_ns=samples,median_per_query_ns=medians,speedup=medians["native"]/medians["rust"]))
    cold={}
    for mode in functions:
        cold[mode]=[]
        for _ in range(3):
            start=time.perf_counter_ns()
            output=subprocess.check_output([sys.executable,__file__,mode],text=True)
            cold[mode].append(dict(**json.loads(output),process_wall_ns=time.perf_counter_ns()-start))
    digest=lambda path:hashlib.sha256(path.read_bytes()).hexdigest()
    receipt=dict(passed=True,python=sys.version,bridge_included=True,repeats=9,groups=results,cold=cold,
                 recording_sha256=digest(UNIT / "cases.jsonl"),script_sha256=digest(Path(__file__)),
                 artifact_sha256=digest(ROOT / "target/debug/ferriton_solver.dll"),
                 bridge_library_sha256=digest(UNIT / "python/ferriton_solver/_native.pyd"))
    (AUDIT / "bench-workloads.json").write_text(json.dumps(receipt,indent=2)+"\n",encoding="utf-8")
    for result in results:
        print(f"{result['backend']} {result['operation']}: {result['speedup']:.2f}x",flush=True)


if __name__=="__main__": main()
