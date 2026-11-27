"""Prove caught Python raise sites were executed by unchanged recorded inputs/results."""

import importlib.util
import json
from pathlib import Path
import sys


def coverage(root, cases, sites):
    """Return exports whose exact raise line executed and whose result matches its recording."""
    covered=set()
    modules={}
    for site in sites:
        name, file, line=site
        path=(Path(root) / file).resolve()
        if file not in modules:
            spec=importlib.util.spec_from_file_location("_rust_anything_error_probe_"+str(len(modules)),path)
            module=importlib.util.module_from_spec(spec)
            sys.path.insert(0,str(path.parent))
            spec.loader.exec_module(module)
            modules[file]=module
        for case in cases:
            if case.get("fn")!=name or "ok" not in case: continue
            hit=False
            def trace(frame,event,arg):
                nonlocal hit
                if event=="exception" and frame.f_lineno==line and Path(frame.f_code.co_filename).resolve()==path: hit=True
                return trace
            old_trace=sys.gettrace()
            try:
                sys.settrace(trace)
                result=getattr(modules[file],name)(*case.get("args",[]),**case.get("kwargs",{}))
            except Exception:
                continue
            finally:
                sys.settrace(old_trace)
            if hit and result==case["ok"]:
                covered.add(name)
                break
    return sorted(covered)


def main():
    """Run as a read-only gate subprocess; print only the verified export names."""
    root,case_path,site_json=sys.argv[1:]
    cases=[json.loads(line) for line in Path(case_path).read_text(encoding="utf-8-sig").split("\n") if line]
    print(json.dumps(coverage(root,cases,json.loads(site_json))))


if __name__=="__main__": main()
