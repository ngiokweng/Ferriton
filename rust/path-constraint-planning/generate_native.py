"""Add only native PathConstraint observations to the retained AST seam."""
import hashlib
import importlib.util
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
SOURCE = HERE.parent / "ast-array-planning/generate_native.py"
BASELINE = json.loads((HERE / "baseline.json").read_text(encoding="utf-8"))["sha256"]


def generated_source():
    assert hashlib.sha256(SOURCE.read_bytes()).hexdigest() == BASELINE["rust/ast-array-planning/generate_native.py"]
    spec = importlib.util.spec_from_file_location("_path_retained_generator", SOURCE)
    retained = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(retained)
    source = retained.generated_source()
    anchor = "#include <triton/memoryAccess.hpp>"
    assert source.count(anchor) == 1
    source = source.replace(anchor, anchor + "\n#include <triton/pathConstraint.hpp>")
    anchor = "  std::map<std::string,arch::MemoryAccess> memories;"
    assert source.count(anchor) == 1
    source = source.replace(anchor, anchor + "\n  std::map<std::string,PathConstraint> paths;")

    anchor = "  PyObject* execute(PyObject* op) {"
    observer = r'''  PyObject* path_state(const PathConstraint& pc,bool render) {
    Object result(PyDict_New()), branches(PyList_New(0));
    put(result.get(),"thread_id",PyLong_FromUnsignedLong(pc.getThreadId()));
    put(result.get(),"comment",string(pc.getComment()));
    for(const auto& branch:pc.getBranchConstraints()) {
      Object row(PyDict_New());
      const auto& predicate=std::get<3>(branch);
      put(row.get(),"taken",PyBool_FromLong(std::get<0>(branch)));
      put(row.get(),"source",hex(uint512(std::get<1>(branch))));
      put(row.get(),"destination",hex(uint512(std::get<2>(branch))));
      put(row.get(),"predicate_labels",label(predicate));
      put(row.get(),"predicate",node(predicate,render));
      append(branches.get(),row.release());
    }
    put(result.get(),"branches",branches.release());
    attempt(result.get(),"source",[&] { return hex(uint512(pc.getSourceAddress())); });
    attempt(result.get(),"taken_address",[&] { return hex(uint512(pc.getTakenAddress())); });
    attempt(result.get(),"taken_predicate",[&] { return label(pc.getTakenPredicate()); });
    attempt(result.get(),"multiple",[&] { return PyBool_FromLong(pc.isMultipleBranches()); });
    return result.release();
  }
'''
    assert source.count(anchor) == 1
    source = source.replace(anchor, observer + anchor)

    anchor = '    else if(action=="node_index_size") {'
    actions = r'''    else if(action=="path_constraint") paths[text(op,"key")]=PathConstraint();
    else if(action=="path_copy") {
      const PathConstraint copy(get(paths,op,"path"));
      paths[text(op,"key")]=copy;
    }
    else if(action=="path_assign") get(paths,op,"path")=get(paths,op,"source");
    else if(action=="path_add") {
      get(paths,op,"path").addBranchConstraint(flag(op,"taken"),number(op,"source"),number(op,"destination"),optional_node(op,"node"));
    }
    else if(action=="path_thread") get(paths,op,"path").setThreadId(small(op,"value"));
    else if(action=="path_comment") get(paths,op,"path").setComment(text(op,"value"));
    else if(action=="path_state") return path_state(get(paths,op,"path"),has(op,"render")&&flag(op,"render"));
    else if(action=="path_taken_node") nodes[text(op,"key")]=get(paths,op,"path").getTakenPredicate();
    else if(action=="path_branch_node") {
      const auto& branches=get(paths,op,"path").getBranchConstraints();
      const auto index=small(op,"index");
      if(index>=branches.size()) throw TransportError("invalid branch lookup");
      nodes[text(op,"key")]=std::get<3>(branches[index]);
    }
    else if(action=="drop_path_constraint") paths.erase(text(op,"key"));
'''
    assert source.count(anchor) == 1
    source = source.replace(anchor, actions + anchor)
    return source.replace("_ast_array_oracle", "_path_constraint_oracle")


if __name__ == "__main__":
    Path(sys.argv[1]).write_text(generated_source(), encoding="utf-8")
