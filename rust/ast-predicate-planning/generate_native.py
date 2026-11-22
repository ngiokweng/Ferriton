"""Extend the retained native observation seam without editing its sources."""
import hashlib
import importlib.util
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
SOURCE = HERE.parent / "ast-transform-planning/generate_native.py"
BASELINE = json.loads((HERE / "baseline.json").read_text())["sha256"]
COMPARISONS = ("sge", "sgt", "sle", "slt", "uge", "ugt", "ule", "ult")
BINARY = (*COMPARISONS, "equal", "distinct", "iff")
NARY = ("land", "lor", "lxor")


def generated_source():
    assert hashlib.sha256(SOURCE.read_bytes()).hexdigest() == BASELINE["rust/ast-transform-planning/generate_native.py"]
    spec = importlib.util.spec_from_file_location("_retained_predicate_generator", SOURCE)
    retained = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(retained)
    source = retained.generated_source()
    anchor = "using namespace triton::engines::symbolic;"
    declarations = "\nnamespace triton::ast {\n" + "\n".join(
        f"extern template SharedAbstractNode AstContext::{kind}(const std::{container}<SharedAbstractNode>&);"
        for kind in NARY for container in ("vector", "list")) + "\n}\n"
    source = source.replace(anchor, anchor + declarations)
    anchor = '      else throw TransportError("unsupported node kind");'
    dispatch = []
    for kind in BINARY:
        method = "bv" + kind if kind in COMPARISONS else kind
        dispatch.append(f'      else if(kind=="{kind}") n=ctx->{method}(get(nodes,op,"left"),get(nodes,op,"right"));')
    dispatch.append('      else if(kind=="lnot") n=ctx->lnot(get(nodes,op,"node"));')
    dispatch.append('      else if(kind=="ite") n=ctx->ite(get(nodes,op,"if"),get(nodes,op,"then"),get(nodes,op,"else"));')
    for kind in NARY:
        dispatch.append(f'''      else if(kind=="{kind}") {{
        if(has(op,"children")) {{
          auto labels=field(op,"children");
          if(!PyList_Check(labels)) throw TransportError("invalid children");
          std::vector<SharedAbstractNode> parts;
          for(Py_ssize_t i=0;i<PyList_Size(labels);++i) {{
            Object entry(PyDict_New());
            if(PyDict_SetItemString(entry.get(),"key",PyList_GetItem(labels,i))) throw TransportError("invalid label");
            parts.push_back(get(nodes,entry.get(),"key"));
          }}
          if(has(op,"list")&&flag(op,"list")) n=ctx->{kind}(std::list<SharedAbstractNode>(parts.begin(),parts.end()));
          else n=ctx->{kind}(parts);
        }}
        else n=ctx->{kind}(get(nodes,op,"left"),get(nodes,op,"right"));
      }}''')
    assert source.count(anchor) == 1
    source = source.replace(anchor, "\n".join(dispatch) + "\n" + anchor)
    binary_types = ["BV"+kind.upper()+"_NODE" if kind in COMPARISONS else kind.upper()+"_NODE" for kind in (*BINARY, *NARY)]
    guard = "||".join("n->getType()=="+kind for kind in binary_types)
    anchor = '      if(((n->getType()==BV_NODE'
    index = source.index(anchor)
    source = source[:index] + f'''      if((({guard})&&n->getChildren().size()<2)||
         (n->getType()==LNOT_NODE&&n->getChildren().empty())||
         (n->getType()==ITE_NODE&&n->getChildren().size()<3))
        throw TransportError("malformed predicate printer outside domain");
''' + source[index:]
    return source.replace("_ast_transform_oracle", "_ast_predicate_oracle")


if __name__ == "__main__":
    Path(sys.argv[1]).write_text(generated_source(), encoding="utf-8")
