"""Reproduce native planning evidence while preserving every prior artifact."""
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ORIGINAL = REPO.parent / "Triton"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
TOOL = REPO.parent / "rust-anything/target/debug/rust-anything.exe"
sys.path.insert(0,str(REPO / "rust/reference"))
from ast_transform import scenario
from corpus import KINDS, workloads
from generate_native import generated_source
from original_tests import collect


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(name,value):
    (HERE/name).write_text(json.dumps(value,indent=2,ensure_ascii=False)+"\n",encoding="utf-8")


def run(args):
    result = subprocess.run(list(map(str,args)),cwd=REPO,capture_output=True,text=True,encoding="utf-8",timeout=60)
    assert result.returncode == 0, (args,result.stdout,result.stderr)
    return result.stdout


def audit():
    assert run(["git","-C",ORIGINAL,"rev-parse","HEAD"]).strip() == PIN
    assert not run(["git","-C",ORIGINAL,"status","--porcelain"]).strip()
    sources=json.loads((REPO/"rust/source-lock.json").read_text())
    for name,expected in sources.items():
        assert digest(ORIGINAL/name) == expected,name
    baseline=json.loads((HERE/"baseline.json").read_text())["sha256"]
    for name,expected in baseline.items():
        assert digest(REPO/name)==expected,name
    build=HERE/"native-build"
    assert (build/"transform.cpp").read_text(encoding="utf-8")==generated_source()
    dll="1be976a3ebda552e0afdf56a2e632f75303bc0ca430ba0dd1cf1e49f062a2044"
    assert digest(build/"Release/triton.dll")==digest(REPO/"rust/oracle-native/triton.pyd")==dll
    import _ast_transform_oracle as native
    inventory={}
    for row in native.source_fingerprints.strip("|").split("|"):
        name,expected=row.split("=")
        assert digest(ORIGINAL/"src/libtriton"/name)==expected,name
        inventory[name]=expected
    save("source-inventory.json",{"commit":PIN,"sha256":inventory})
    return {"commit":PIN,"original_clean":True,"prior_source_hashes":len(sources),"retained_artifacts":len(baseline),
            "native_source_hashes":len(inventory),"dll_sha256":dll,
            "oracle_module_sha256":digest(build/"Release/_ast_transform_oracle.pyd"),"transport_sha256":digest(build/"transform.cpp")}


def errors_in(value):
    if isinstance(value,dict):
        if "error" in value:
            yield value["error"]
        for child in value.values():
            yield from errors_in(child)
    elif isinstance(value,list):
        for child in value:
            yield from errors_in(child)


def error_inventory(errors):
    prefixes=("BswapNode::","BvrolNode::","BvrorNode::","ConcatNode::","ExtractNode::","SxNode::","ZxNode::",
              "AstContext::bswap","AstContext::bvrol","AstContext::bvror","AstContext::concat","AstContext::extract","AstContext::sx","AstContext::zx")
    rows=[]
    for filename in ("ast/ast.cpp","ast/astContext.cpp"):
        for line,text in enumerate((ORIGINAL/"src/libtriton"/filename).read_text().splitlines(),1):
            match=re.search(r'throw .*?\("([^"]+)"\)',text)
            if not match or not match[1].startswith(prefixes):
                continue
            message=match[1]
            if "Not enough memory" in message:
                disposition="allocation failure excluded"
            elif "array as argument" in message:
                disposition="arrays deferred"
            else:
                assert errors[message]>0,(filename,line,message)
                disposition="observed"
            rows.append({"source":f"src/libtriton/{filename}:{line}","message":message,"disposition":disposition,"observations":errors[message]})
    assert errors["triton::ast::getInteger(): You must provide an INTEGER_NODE."]>0,errors
    assert sum(row["disposition"]=="observed" for row in rows)==13
    return rows


def support_errors(errors):
    selected=(("includes/triton/ast.hpp","triton::ast::getInteger(): You must provide an INTEGER_NODE.","observed"),
              ("includes/triton/astContext.hpp","Node builders - Not enough memory","allocation failure excluded"))
    rows=[]
    for name,message,disposition in selected:
        lines=(ORIGINAL/"src/libtriton"/name).read_text().splitlines()
        locations=[i for i,line in enumerate(lines,1) if 'throw ' in line and f'"{message}"' in line]
        assert locations,(name,message)
        # The shared container allocation message occurs in several templates;
        # preserve all locations without pretending each is a selected factory.
        rows.append({"source_file":f"src/libtriton/{name}","lines":locations,"message":message,
                     "disposition":disposition,"observations":errors[message]})
    return rows


def characterize():
    captured=collect()
    save("original-tests.json",captured["report"])
    cases=list(workloads())+captured["inputs"]
    assert len({c["name"] for c in cases})==len(cases)
    errors,areas,actions,kinds=Counter(),Counter(),Counter(),Counter()
    widths=defaultdict(set)
    with (HERE/"inputs.jsonl").open("w",encoding="utf-8") as inputs, (HERE/"observations.jsonl").open("w",encoding="utf-8") as output:
        for index,case in enumerate(cases):
            request=json.dumps(case["request"],ensure_ascii=False,separators=(",",":"))
            first,second=scenario(request),scenario(request)
            assert first==second,(case["name"],"native runs differ; no normalization")
            value=json.loads(first)
            assert isinstance(value,list) and len(value)==len(case["request"]["ops"]),(case["name"],value)
            if case["area"]=="hash-depth-boundaries":
                target=int(case["name"].rsplit("-",1)[1])
                depths=[row["result"]["depth"] for op,row in zip(case["request"]["ops"],value) if op["op"]=="node_state"]
                assert depths==[target,target],(case["name"],depths)
            found=list(errors_in(value))
            assert not found or case["area"] in ("all-widths-and-printers","constructor-errors","mutation-errors-extra-children-and-recovery","integer-payload-narrowing-and-printers"),(case["name"],found)
            errors.update(found)
            areas[case["area"]]+=1
            for op,row in zip(case["request"]["ops"],value):
                actions[op["op"]]+=1
                if op["op"]=="node" and op["kind"] in KINDS:
                    kinds[op["kind"]]+=1
                if op["op"]=="node_state" and "result" in row:
                    state=row["result"]
                    widths[str(state["type"])].add(state["width"])
            inputs.write(json.dumps({"fn":"scenario","args":[request]},ensure_ascii=False)+"\n")
            output.write(json.dumps(dict(case,result=value),ensure_ascii=False,separators=(",",":"))+"\n")
            if index%300==0:
                print(f"native scenarios {index+1}/{len(cases)} twice exact",flush=True)
    invalid=("","null","[]","{}",'{"ops":[null]}','{"ops":[{"op":"unknown"}]}')
    assert all(scenario(request)=='"invalid request"' for request in invalid)
    result={"scenarios":len(cases),"runs_per_scenario":2,"identical":True,"operations_per_run":sum(actions.values()),
            "areas":dict(areas),"actions":dict(sorted(actions.items())),"construction_calls":dict(kinds),
            "new_node_kinds":7,"observed_widths_by_node_type":{k:sorted(v) for k,v in widths.items()},
            "distinct_native_errors":len(errors),"errors":dict(sorted(errors.items())),"source_error_inventory":error_inventory(errors),
            "shared_header_error_inventory":support_errors(errors),
            "noise_normalization":"none","known_differences":"none","float_tolerance":"none",
            "status":"native-only characterization; Rust implementation not started"}
    save("coverage.json",result)
    return result


def retained():
    from ast_bitvector import scenario as bitvector
    from ast_foundation import scenario as foundation
    counts={}
    for name,previous in (("ast-foundation-unit",foundation),("ast-bitvector-unit",bitvector)):
        count=0
        for line in (REPO/"rust"/name/"cases.jsonl").read_text(encoding="utf-8").splitlines():
            case=json.loads(line)
            outcomes=[]
            for function in (scenario,previous):
                try:
                    outcomes.append(("ok",function(*case["args"])))
                except Exception as e:
                    outcomes.append((type(e).__name__,str(e)))
            assert outcomes[0]==outcomes[1],(name,count,outcomes)
            if "ok" in case:
                assert outcomes[0]==("ok",case["ok"]),(name,count)
            count+=1
        counts[name]=count
    assert counts=={"ast-foundation-unit":879,"ast-bitvector-unit":3227}
    return counts


def main():
    before=audit()
    coverage=characterize()
    prior=retained()
    analysis=json.loads(run([TOOL,"analyze",REPO/"rust/reference","--lang","python","--json"]))
    save("analysis.json",analysis)
    mapped=json.loads(run([TOOL,"map",REPO/"rust/reference","--crates",REPO/"rust","--check","--json"]))
    save("port-map.json",mapped)
    assert len(mapped["ports"])==10 and not any(p.get("changed_upstream") for p in mapped["ports"])
    assert len(mapped["not_ported"])==1 and mapped["not_ported"][0]["unit"]=="ast_transform.py"
    (REPO/"rust/PORT_MAP.md").write_text(run([TOOL,"map",REPO/"rust/reference","--crates",REPO/"rust","--check"]),encoding="utf-8")
    assert before==audit()
    report={"passed":True,"checkpoint":"ADR-019","kind":"bitvector transforms native planning; implementation pending approval",
            "audit":before,"scenarios":coverage["scenarios"],"operations_per_run":coverage["operations_per_run"],
            "distinct_native_errors":coverage["distinct_native_errors"],
            "reachable_selected_errors":sum(r["disposition"]=="observed" for r in coverage["source_error_inventory"]),
            "prior_native_cases_revalidated":prior,"existing_ports":10,"changed_upstream":0,
            "next_adapter_without_port":"ast_transform.py","tool_sha256":digest(TOOL),
            "rust_gate_diff_bench":"not run: no Rust implementation/configuration change in this planning checkpoint"}
    artifacts=[p for p in sorted(HERE.rglob("*")) if p.is_file() and not any(t in p.parts for t in ("native-build","__pycache__")) and p.name!="validation.json"]
    artifacts += [REPO/n for n in ("rust/reference/ast_transform.py","rust/ast-transform-plan.md","rust/research/ast-transform-operators.md")]
    report["artifacts_sha256"]={p.relative_to(REPO).as_posix():digest(p) for p in artifacts}
    save("validation.json",report)
    print(json.dumps({k:v for k,v in report.items() if k!="artifacts_sha256"},indent=2))


if __name__=="__main__":
    main()
