"""Extend the retained native seam; never compile replacement AST algorithms."""
import hashlib
import importlib.util
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
SOURCE = HERE.parent / "ast-predicate-planning/generate_native.py"
BASELINE = json.loads((HERE / "baseline.json").read_text())["sha256"]


def generated_source():
    assert hashlib.sha256(SOURCE.read_bytes()).hexdigest() == BASELINE["rust/ast-predicate-planning/generate_native.py"]
    spec = importlib.util.spec_from_file_location("_statement_retained_generator", SOURCE)
    retained = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(retained)
    source = retained.generated_source()
    anchor = "using namespace triton::engines::symbolic;"
    declarations = "\nnamespace triton::ast {\n" + "\n".join(
        f"extern template SharedAbstractNode AstContext::{kind}(const std::{container}<SharedAbstractNode>&{body});"
        for kind, body in (("compound", ""), ("forall", ", const SharedAbstractNode&"))
        for container in ("vector", "list")) + "\n}\n"
    source = source.replace(anchor, anchor + declarations)
    anchor = '      else throw TransportError("unsupported node kind");'
    dispatch = r'''
      else if(kind=="assert") n=ctx->assert_(get(nodes,op,"node"));
      else if(kind=="declare") n=ctx->declare(get(nodes,op,"node"));
      else if(kind=="string") n=ctx->string(text(op,"value"));
      else if(kind=="let") n=ctx->let(text(op,"alias"),get(nodes,op,"bound"),get(nodes,op,"body"));
      else if(kind=="compound"||kind=="forall") {
        auto labels=field(op,"children");
        if(!PyList_Check(labels)) throw TransportError("invalid children");
        std::vector<SharedAbstractNode> parts;
        for(Py_ssize_t i=0;i<PyList_Size(labels);++i) {
          Object entry(PyDict_New());
          if(PyDict_SetItemString(entry.get(),"key",PyList_GetItem(labels,i))) throw TransportError("invalid label");
          parts.push_back(get(nodes,entry.get(),"key"));
        }
        bool as_list=has(op,"list")&&flag(op,"list");
        if(kind=="compound") n=as_list ? ctx->compound(std::list<SharedAbstractNode>(parts.begin(),parts.end())) : ctx->compound(parts);
        else n=as_list ? ctx->forall(std::list<SharedAbstractNode>(parts.begin(),parts.end()),get(nodes,op,"body")) : ctx->forall(parts,get(nodes,op,"body"));
      }
'''
    assert source.count(anchor) == 1
    source = source.replace(anchor, dispatch + anchor)
    anchor = '      if(((n->getType()==BV_NODE'
    index = source.index(anchor)
    guard = r'''      if(((n->getType()==ASSERT_NODE||n->getType()==DECLARE_NODE||n->getType()==COMPOUND_NODE)&&n->getChildren().empty())||
         (n->getType()==FORALL_NODE&&n->getChildren().size()<2)||
         (n->getType()==LET_NODE&&n->getChildren().size()<3))
        throw TransportError("malformed statement printer outside domain");
      if(n->getType()==FORALL_NODE) {
        for(size_t i=0;i+1<n->getChildren().size();++i)
          if(n->getChildren()[i]->getType()!=VARIABLE_NODE)
            throw TransportError("nonvariable forall binder printing outside domain");
      }
'''
    source = source[:index] + guard + source[index:]
    # Stream rendering, not AbstractNode::str(), retains empty/NUL strings.
    source = source.replace('    if(n->getType()==INTEGER_NODE)',
                            '    if(n->getType()==STRING_NODE) put(d.get(),"string",string(static_cast<StringNode*>(n.get())->getString()));\n    if(n->getType()==INTEGER_NODE)')
    anchor = '    else if(action=="integer_value")'
    source = source.replace(anchor, '''    else if(action=="string_value") {
      auto n=get(nodes,op,"node");
      if(n->getType()!=STRING_NODE) throw TransportError("not a string node");
      return string(static_cast<StringNode*>(n.get())->getString());
    }
''' + anchor)
    # Extend only the transport's enum whitelist, using the pinned public enum.
    anchor = 'kind!=REFERENCE_NODE) throw TransportError("unsupported search enum");'
    source = source.replace(anchor, 'kind!=REFERENCE_NODE&&kind!=ASSERT_NODE&&kind!=COMPOUND_NODE&&kind!=DECLARE_NODE&&kind!=FORALL_NODE&&kind!=LET_NODE&&kind!=STRING_NODE) throw TransportError("unsupported search enum");')
    return source.replace("_ast_predicate_oracle", "_ast_statement_oracle")


if __name__ == "__main__":
    Path(sys.argv[1]).write_text(generated_source(), encoding="utf-8")
