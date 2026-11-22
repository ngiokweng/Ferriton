"""Extend the pinned native seam with ARRAY/SELECT/STORE observations."""
import hashlib
import importlib.util
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
SOURCE = HERE.parent / "ast-statement-planning/generate_native.py"
STATEMENT_VALIDATION = json.loads((HERE.parent / "ast-statement-planning/validation.json").read_text())
EXPECTED = STATEMENT_VALIDATION["artifacts_sha256"]["rust/ast-statement-planning/generate_native.py"]


def generated_source():
    assert hashlib.sha256(SOURCE.read_bytes()).hexdigest() == EXPECTED
    spec = importlib.util.spec_from_file_location("_array_retained_generator", SOURCE)
    retained = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(retained)
    source = retained.generated_source()

    anchor = '      else if(kind=="bv") n=ctx->bv(big(op,"value"),small(op,"size"));'
    dispatch = r'''      else if(kind=="array") n=ctx->array(small(op,"index_size"));
      else if(kind=="select") {
        auto array=get(nodes,op,"array");
        n=has(op,"index_node") ? ctx->select(array,get(nodes,op,"index_node")) : ctx->select(array,number(op,"index"));
      }
      else if(kind=="store") {
        auto array=get(nodes,op,"array"), value=get(nodes,op,"expr");
        n=has(op,"index_node") ? ctx->store(array,get(nodes,op,"index_node"),value) : ctx->store(array,number(op,"index"),value);
      }
'''
    assert source.count(anchor) == 1
    source = source.replace(anchor, dispatch + anchor)

    anchor = '    else if(action=="string_value") {'
    actions = r'''    else if(action=="node_index_size") {
      Object result(PyDict_New());
      attempt(result.get(),"result",[&] {
        auto n=triton::ast::dereference(get(nodes,op,"node"));
        if(n->getType()==ARRAY_NODE) return static_cast<PyObject*>(PyLong_FromUnsignedLong(static_cast<ArrayNode*>(n.get())->getIndexSize()));
        if(n->getType()==STORE_NODE) return static_cast<PyObject*>(PyLong_FromUnsignedLong(static_cast<StoreNode*>(n.get())->getIndexSize()));
        throw std::runtime_error("triton::ast::getIndexSize(): The given node is not an array.");
      });
      return result.release();
    }
    else if(action=="array_select_direct") {
      auto n=triton::ast::dereference(get(nodes,op,"node"));
      if(n->getType()==ARRAY_NODE) return PyLong_FromUnsignedLong(static_cast<ArrayNode*>(n.get())->select(big(op,"value")));
      if(n->getType()==STORE_NODE) return PyLong_FromUnsignedLong(static_cast<StoreNode*>(n.get())->select(big(op,"value")));
      throw TransportError("direct select requires ARRAY or STORE");
    }
    else if(action=="array_store_direct") {
      auto n=triton::ast::dereference(get(nodes,op,"node"));
      if(n->getType()!=ARRAY_NODE) throw TransportError("direct store requires ARRAY");
      static_cast<ArrayNode*>(n.get())->store(number(op,"address"),static_cast<uint8_t>(number(op,"value")));
    }
'''
    assert source.count(anchor) == 1
    source = source.replace(anchor, actions + anchor)

    anchor = '    if(n->getType()==INTEGER_NODE) put(d.get(),"integer",hex(getInteger<uint512>(n)));'
    memory = r'''    if(n->getType()==ARRAY_NODE||n->getType()==STORE_NODE) {
      const auto& raw=n->getType()==ARRAY_NODE ? static_cast<ArrayNode*>(n.get())->getMemory() : static_cast<StoreNode*>(n.get())->getMemory();
      const uint32_t bits=n->getType()==ARRAY_NODE ? static_cast<ArrayNode*>(n.get())->getIndexSize() : static_cast<StoreNode*>(n.get())->getIndexSize();
      put(d.get(),"index_size",PyLong_FromUnsignedLong(bits));
      std::map<uint64_t,uint8_t> ordered(raw.begin(),raw.end());
      Object entries(PyList_New(0));
      for(const auto& [address,value]:ordered) {
        Object row(PyDict_New());
        put(row.get(),"address",hex(uint512(address)));
        put(row.get(),"value",PyLong_FromUnsignedLong(value));
        append(entries.get(),row.release());
      }
      put(d.get(),"memory",entries.release());
    }
'''
    assert source.count(anchor) == 1
    source = source.replace(anchor, memory + anchor)

    anchor = '      for(auto c:n->getChildren()) pending.push_back(c);'
    guard = r'''      if((n->getType()==SELECT_NODE&&n->getChildren().size()<2)||
         (n->getType()==STORE_NODE&&n->getChildren().size()<3))
        throw TransportError("malformed array node printing outside native-defined domain");
'''
    assert source.count(anchor) == 2
    source = source.replace(anchor, guard + anchor, 1)

    anchor = 'kind!=STRING_NODE) throw TransportError("unsupported search enum");'
    extension = 'kind!=STRING_NODE&&kind!=ARRAY_NODE&&kind!=SELECT_NODE&&kind!=STORE_NODE) throw TransportError("unsupported search enum");'
    assert source.count(anchor) == 1
    source = source.replace(anchor, extension)

    return source.replace("_ast_statement_oracle", "_ast_array_oracle")


if __name__ == "__main__":
    Path(sys.argv[1]).write_text(generated_source(), encoding="utf-8")
