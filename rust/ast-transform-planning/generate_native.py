"""Add native dispatch to the retained, fingerprinted observation transport."""
import hashlib
import importlib.util
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
SOURCE = HERE.parent / "ast-bitvector-planning/generate_native.py"
BASELINE = json.loads((HERE / "baseline.json").read_text())["sha256"]


def generated_source():
    assert hashlib.sha256(SOURCE.read_bytes()).hexdigest() == BASELINE["rust/ast-bitvector-planning/generate_native.py"]
    spec = importlib.util.spec_from_file_location("_retained_bitvector_generator", SOURCE)
    retained = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(retained)
    source = retained.generated_source()
    # These template instances are exported by the original DLL. Avoid local
    # instantiation, which would require its unexported private simplifier.
    anchor = "using namespace triton::engines::symbolic;"
    source = source.replace(anchor, anchor + '''
namespace triton::ast {
extern template SharedAbstractNode AstContext::concat(const std::vector<SharedAbstractNode>&);
extern template SharedAbstractNode AstContext::concat(const std::list<SharedAbstractNode>&);
}
''')
    anchor = '      else throw TransportError("unsupported node kind");'
    additions = r'''
      else if(kind=="bswap") {
        auto value=get(nodes,op,"node");
        if(value->getBitvectorSize()==0) throw TransportError("width-zero bswap outside domain");
        n=ctx->bswap(value);
      }
      else if(kind=="rol"||kind=="ror") {
        auto value=get(nodes,op,"node");
        if(value->getBitvectorSize()==0) throw TransportError("width-zero rotation outside domain");
        if(has(op,"rot")) n=kind=="rol" ? ctx->bvrol(value,small(op,"rot")) : ctx->bvror(value,small(op,"rot"));
        else n=kind=="rol" ? ctx->bvrol(value,get(nodes,op,"rotation")) : ctx->bvror(value,get(nodes,op,"rotation"));
      }
      else if(kind=="extract") n=ctx->extract(small(op,"high"),small(op,"low"),get(nodes,op,"node"));
      else if(kind=="sx") n=ctx->sx(small(op,"size_ext"),get(nodes,op,"node"));
      else if(kind=="zx") n=ctx->zx(small(op,"size_ext"),get(nodes,op,"node"));
      else if(kind=="concat") {
        if(has(op,"children")) {
          auto labels=field(op,"children");
          if(!PyList_Check(labels)) throw TransportError("invalid children");
          std::vector<SharedAbstractNode> parts;
          for(Py_ssize_t i=0;i<PyList_Size(labels);++i) {
            Object entry(PyDict_New());
            if(PyDict_SetItemString(entry.get(),"key",PyList_GetItem(labels,i))) throw TransportError("invalid label");
            parts.push_back(get(nodes,entry.get(),"key"));
          }
          if(has(op,"list")&&flag(op,"list")) n=ctx->concat(std::list<SharedAbstractNode>(parts.begin(),parts.end()));
          else n=ctx->concat(parts);
        }
        else n=ctx->concat(get(nodes,op,"left"),get(nodes,op,"right"));
      }
'''
    assert source.count(anchor) == 1
    source = source.replace(anchor, additions + anchor)
    # Prevent native printers from indexing missing required children.
    anchor = '      if(((n->getType()==BV_NODE'
    index = source.index(anchor)
    guard = '''      if((n->getType()==BSWAP_NODE&&n->getChildren().empty())||
         ((n->getType()==BVROL_NODE||n->getType()==BVROR_NODE||n->getType()==CONCAT_NODE||n->getType()==SX_NODE||n->getType()==ZX_NODE)&&n->getChildren().size()<2)||
         (n->getType()==EXTRACT_NODE&&n->getChildren().size()<3))
        throw TransportError("malformed transform printer outside domain");
'''
    source = source[:index] + guard + source[index:]
    return source.replace("_ast_bitvector_oracle", "_ast_transform_oracle")


if __name__ == "__main__":
    Path(sys.argv[1]).write_text(generated_source(), encoding="utf-8")
