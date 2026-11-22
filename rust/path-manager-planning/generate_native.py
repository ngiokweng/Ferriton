"""Extend the frozen Instruction/Path native seam with PathManager calls."""
import hashlib
import importlib.util
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
SOURCE = HERE.parent / "instruction-planning/generate_native.py"
BASELINE = json.loads((HERE / "baseline.json").read_text(encoding="utf-8"))


def generated_source():
    expected = BASELINE["sha256"]["rust/path-constraint-planning/generate_native.py"]
    retained_source = HERE.parent / "path-constraint-planning/generate_native.py"
    assert hashlib.sha256(retained_source.read_bytes()).hexdigest() == expected
    spec = importlib.util.spec_from_file_location("_manager_instruction_generator", SOURCE)
    retained = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(retained)
    source = retained.generated_source()

    # The manager corpus supplies the instruction thread on construction. The
    # historical Instruction seam deliberately set it through a later setter;
    # keep that seam unchanged and accept the manager fixture's compact form.
    anchor = "      instructions[text(op,\"key\")]=value;"
    assert source.count(anchor) == 1
    source = source.replace(anchor,
        "      if(has(op,\"thread\")) value->setThreadId(small(op,\"thread\"));\n" + anchor)

    anchor = "#include <triton/instruction.hpp>"
    assert source.count(anchor) == 1
    source = source.replace(anchor, anchor + "\n#include <triton/pathManager.hpp>")

    anchor = "  std::map<std::string,std::shared_ptr<arch::Instruction>> instructions;"
    assert source.count(anchor) == 1
    source = source.replace(anchor, anchor +
        "\n  std::map<std::string,PathManager> managers;")

    anchor = "  PyObject* execute(PyObject* op) {"
    observer = r'''  PyObject* manager_state(PathManager& manager,bool render) {
    Object result(PyDict_New()), paths(PyList_New(0));
    put(result.get(),"size",PyLong_FromSize_t(manager.getSizeOfPathConstraints()));
    for(const auto& path:manager.getPathConstraints())
      append(paths.get(),path_state(path,render));
    put(result.get(),"paths",paths.release());
    attempt(result.get(),"predicate",[&] { return node(manager.getPathPredicate(),render); });
    return result.release();
  }
  PyObject* path_vector(const std::vector<PathConstraint>& values,bool render) {
    Object result(PyList_New(0));
    for(const auto& value:values) append(result.get(),path_state(value,render));
    return result.release();
  }
  PyObject* reachable_vector(const std::vector<SharedAbstractNode>& values,bool render) {
    Object result(PyList_New(0));
    for(const auto& value:values) append(result.get(),node(value,render));
    return result.release();
  }
'''
    assert source.count(anchor) == 1
    source = source.replace(anchor, observer + anchor)

    anchor = '    else if(action=="path_constraint") paths[text(op,"key")]=PathConstraint();'
    actions = r'''    else if(action=="path_manager") {
      auto key=text(op,"key");
      managers.insert_or_assign(key,PathManager(get(settings,op,"ctx"),get(contexts,op,"ctx")));
    }
    else if(action=="path_manager_copy") {
      auto key=text(op,"key");
      managers.insert_or_assign(key,PathManager(get(managers,op,"manager")));
    }
    else if(action=="path_manager_assign") {
      get(managers,op,"manager")=get(managers,op,"source");
    }
    else if(action=="path_manager_state")
      return manager_state(get(managers,op,"manager"),!has(op,"render")||flag(op,"render"));
    else if(action=="path_manager_range") {
      Object result(PyDict_New());
      attempt(result.get(),"result",[&] {
        auto values=get(managers,op,"manager").getPathConstraints(number(op,"start"),number(op,"end"));
        return path_vector(values,!has(op,"render")||flag(op,"render"));
      });
      return result.release();
    }
    else if(action=="path_manager_thread")
      return path_vector(get(managers,op,"manager").getPathConstraintsOfThread(small(op,"thread")),!has(op,"render")||flag(op,"render"));
    else if(action=="path_manager_reachable") {
      Object result(PyDict_New());
      attempt(result.get(),"result",[&] {
        return reachable_vector(get(managers,op,"manager").getPredicatesToReachAddress(number(op,"address")),!has(op,"render")||flag(op,"render"));
      });
      return result.release();
    }
    else if(action=="path_manager_push_path")
      get(managers,op,"manager").pushPathConstraint(get(paths,op,"path"));
    else if(action=="path_manager_push_node")
      get(managers,op,"manager").pushPathConstraint(get(nodes,op,"node"),text(op,"comment"));
    else if(action=="path_manager_push_expr")
      get(managers,op,"manager").pushPathConstraint(*get(instructions,op,"instruction"),get(expressions,op,"expr"));
    else if(action=="path_manager_pop") get(managers,op,"manager").popPathConstraint();
    else if(action=="path_manager_clear") get(managers,op,"manager").clearPathConstraints();
    else if(action=="path_manager_drop") managers.erase(text(op,"key"));
    else if(action=="expression_taint"||action=="expression_tainted")
      get(expressions,op,"expr")->isTainted=flag(op,"value");
'''
    assert source.count(anchor) == 1
    source = source.replace(anchor, actions + anchor)
    return source.replace("_instruction_oracle", "_path_manager_oracle")


if __name__ == "__main__":
    Path(sys.argv[1]).write_text(generated_source(), encoding="utf-8")
