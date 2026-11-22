// Observation transport only: every graph/value operation calls pinned Triton.
#define PY_SSIZE_T_CLEAN
#include <Python.h>
#include <triton/ast.hpp>
#include <triton/astContext.hpp>
#include <triton/modes.hpp>
#include <triton/symbolicExpression.hpp>
#include <triton/symbolicVariable.hpp>
#include <triton/memoryAccess.hpp>
#include <algorithm>
#include <functional>
#include <map>
#include <memory>
#include <sstream>
#include <stdexcept>
#include <string>
#include <unordered_set>

using namespace triton;
using namespace triton::ast;
using namespace triton::engines::symbolic;
struct Decref { void operator()(PyObject* p) const { Py_XDECREF(p); } };
using Object = std::unique_ptr<PyObject, Decref>;
struct TransportError : std::runtime_error { using std::runtime_error::runtime_error; };
static PyObject* field(PyObject* d, const char* k) {
  auto p = PyDict_Check(d) ? PyDict_GetItemString(d,k) : nullptr;
  if (!p) throw TransportError(std::string("missing field: ")+k);
  return p;
}
static bool has(PyObject* d, const char* k) { return PyDict_GetItemString(d,k)!=nullptr; }
static std::string text(PyObject* d, const char* k) {
  Py_ssize_t size=0; auto p=PyUnicode_AsUTF8AndSize(field(d,k),&size);
  if (!p) { PyErr_Clear(); throw TransportError("invalid text"); }
  return std::string(p,size);
}
static uint64_t number(PyObject* d, const char* k) {
  auto p=field(d,k);
  if(!PyLong_Check(p)||PyBool_Check(p)) throw TransportError("invalid integer");
  auto n=PyLong_AsUnsignedLongLong(p);
  if(PyErr_Occurred()) { PyErr_Clear(); throw TransportError("invalid integer"); }
  return n;
}
static uint32_t small(PyObject* d, const char* k) {
  auto n=number(d,k); if(n>0xffffffffULL) throw TransportError("invalid u32"); return static_cast<uint32_t>(n);
}
static bool flag(PyObject* d,const char* k) {
  auto p=field(d,k); if(!PyBool_Check(p)) throw TransportError("invalid bool"); return p==Py_True;
}
static uint512 big(PyObject* d,const char* k) {
  auto s=text(d,k);
  if(s.size()<3||s.size()>130||s.substr(0,2)!="0x"||s.find_first_not_of("0123456789abcdef",2)!=std::string::npos)
    throw TransportError("invalid u512");
  uint512 n=0; for(std::size_t i=2;i<s.size();++i) n=(n<<4)|uint512(std::stoul(s.substr(i,1),nullptr,16)); return n;
}
static void put(PyObject* d,const std::string& k,PyObject* p) {
  Object v(p); if(!v||PyDict_SetItemString(d,k.c_str(),v.get())) throw TransportError("allocation failed");
}
static PyObject* string(const std::string& s) { return PyUnicode_FromStringAndSize(s.data(),s.size()); }
static PyObject* hex(uint512 n) { std::ostringstream s; s<<"0x"<<std::hex<<n; return string(s.str()); }
static void append(PyObject* l,PyObject* p) { Object v(p); if(!v||PyList_Append(l,v.get())) throw TransportError("allocation failed"); }
static void attempt(PyObject* d,const std::string& k,const std::function<PyObject*()>& f) {
  try { put(d,k,f()); }
  catch(const TransportError&) { throw; }
  catch(const std::exception& e) { Object err(PyDict_New()); put(err.get(),"error",string(e.what())); put(d,k,err.release()); }
}
template<class T> static PyObject* printed(const T& value) { std::ostringstream s; s<<value; return string(s.str()); }
static PyObject* properties(const arch::arm::ArmOperandProperties& p) {
  Object d(PyDict_New());
  put(d.get(),"shift",PyLong_FromUnsignedLong(p.getShiftType()));
  put(d.get(),"shift_value",PyLong_FromUnsignedLong(p.getShiftImmediate()));
  put(d.get(),"shift_register",PyLong_FromUnsignedLong(p.getShiftRegister()));
  put(d.get(),"extend",PyLong_FromUnsignedLong(p.getExtendType()));
  put(d.get(),"extend_size",PyLong_FromUnsignedLong(p.getExtendSize()));
  put(d.get(),"vas",PyLong_FromUnsignedLong(p.getVASType()));
  put(d.get(),"vector_index",PyLong_FromLong(p.getVectorIndex()));
  put(d.get(),"subtracted",PyBool_FromLong(p.isSubtracted())); return d.release();
}
static void set_properties(arch::arm::ArmOperandProperties& p,PyObject* d) {
  if(has(d,"shift")) { auto n=small(d,"shift"); if(n>10) throw TransportError("invalid shift enum"); p.setShiftType(static_cast<arch::arm::shift_e>(n)); }
  if(has(d,"shift_value")) p.setShiftValue(small(d,"shift_value"));
  if(has(d,"shift_register")) { auto n=small(d,"shift_register"); if(n!=0&&(n<288||n>1305)) throw TransportError("invalid shift register enum"); p.setShiftValue(static_cast<arch::register_e>(n)); }
  if(has(d,"extend")) { auto n=small(d,"extend"); if(n>8) throw TransportError("invalid extend enum"); p.setExtendType(static_cast<arch::arm::extend_e>(n)); }
  if(has(d,"extend_size")) p.setExtendedSize(small(d,"extend_size"));
  if(has(d,"vas")) { auto n=small(d,"vas"); if(n>14) throw TransportError("invalid vas enum"); p.setVASType(static_cast<arch::arm::vas_e>(n)); }
  if(has(d,"vector_index")) { auto n=PyLong_AsLong(field(d,"vector_index")); if(PyErr_Occurred()||n<INT32_MIN||n>INT32_MAX) { PyErr_Clear(); throw TransportError("invalid index"); } p.setVectorIndex(static_cast<int32_t>(n)); }
  if(has(d,"subtracted")) p.setSubtracted(flag(d,"subtracted"));
}
static arch::Register make_reg(PyObject* d) {
  auto id=small(d,"id"), parent=small(d,"parent");
  if((id!=0&&(id<288||id>1305))||(parent!=0&&(parent<288||parent>1305))) throw TransportError("invalid ARM register enum");
  arch::Register r(static_cast<arch::register_e>(id),text(d,"name"),static_cast<arch::register_e>(parent),small(d,"high"),small(d,"low"),flag(d,"mutable"));
  set_properties(r,d); return r;
}
static arch::Immediate make_imm(PyObject* d) { arch::Immediate v(number(d,"value"),small(d,"size")); set_properties(v,d); return v; }
template<class T> static PyObject* range(const T& v) {
  Object d(PyDict_New()); put(d.get(),"high",PyLong_FromUnsignedLong(v.getHigh())); put(d.get(),"low",PyLong_FromUnsignedLong(v.getLow()));
  put(d.get(),"bits",PyLong_FromUnsignedLong(v.getVectorSize())); put(d.get(),"max",hex(v.getMaxValue())); put(d.get(),"text",printed(v)); return d.release();
}
static PyObject* reg(const arch::Register& v) {
  Object d(range(v)); put(d.get(),"id",PyLong_FromUnsignedLong(v.getId())); put(d.get(),"parent",PyLong_FromUnsignedLong(v.getParent()));
  put(d.get(),"name",string(v.getName())); put(d.get(),"mutable",PyBool_FromLong(v.isMutable())); put(d.get(),"properties",properties(v)); return d.release();
}
static PyObject* imm(const arch::Immediate& v) { Object d(range(v)); put(d.get(),"value",hex(v.getValue())); put(d.get(),"properties",properties(v)); return d.release(); }

struct Session {
  std::map<std::string,SharedAstContext> contexts;
  std::map<std::string,modes::SharedModes> settings;
  std::map<std::string,SharedAbstractNode> nodes;
  std::map<std::string,SharedSymbolicVariable> vars;
  std::map<std::string,SharedSymbolicExpression> expressions;
  std::map<std::string,arch::MemoryAccess> memories;
  std::map<std::string,std::weak_ptr<AbstractNode>> weak_nodes;
  std::map<std::string,std::weak_ptr<AstContext>> weak_contexts;
  template<class T> T& get(std::map<std::string,T>& values,PyObject* d,const char* key) {
    auto it=values.find(text(d,key)); if(it==values.end()) throw TransportError(std::string("unknown handle: ")+key); return it->second;
  }
  SharedAbstractNode optional_node(PyObject* d,const char* key) { return field(d,key)==Py_None ? nullptr : get(nodes,d,key); }
  PyObject* label(const SharedAbstractNode& n) {
    if(!n) Py_RETURN_NONE;
    Object l(PyList_New(0)); for(const auto& kv:nodes) if(kv.second==n) append(l.get(),string(kv.first)); return l.release();
  }
  void renderable(const SharedAbstractNode& root) {
    std::vector<SharedAbstractNode> pending{root}; std::unordered_set<const AbstractNode*> seen;
    while(!pending.empty()) {
      auto n=pending.back(); pending.pop_back(); if(!n||!seen.insert(n.get()).second) continue;
      if((n->getType()==BV_NODE||n->getType()==BVADD_NODE||n->getType()==BVXOR_NODE)&&n->getChildren().size()<2)
        throw TransportError("rendering malformed child counts outside native-defined domain");
      for(auto c:n->getChildren()) pending.push_back(c);
      if(n->getType()==REFERENCE_NODE) pending.push_back(static_cast<ReferenceNode*>(n.get())->getSymbolicExpression()->getAst());
    }
  }
  // A relation query on labelled nodes. Native unordered parent-vector order is
  // deliberately not an observation of this adapter and remains an open API contract.
  PyObject* node(const SharedAbstractNode& n,bool render) {
    if(!n) Py_RETURN_NONE;
    Object d(PyDict_New()), children(PyList_New(0)), parent_labels(PyDict_New());
    put(d.get(),"type",PyLong_FromUnsignedLong(n->getType())); put(d.get(),"width",PyLong_FromUnsignedLong(n->getBitvectorSize()));
    put(d.get(),"value",hex(n->evaluate())); put(d.get(),"hash",hex(n->getHash())); put(d.get(),"depth",PyLong_FromUnsignedLong(n->getLevel()));
    put(d.get(),"symbolized",PyBool_FromLong(n->isSymbolized())); put(d.get(),"logical",PyBool_FromLong(n->isLogical())); put(d.get(),"array",PyBool_FromLong(n->isArray()));
    if(n->getBitvectorSize()) { put(d.get(),"signed",PyBool_FromLong(n->isSigned())); put(d.get(),"mask",hex(n->getBitvectorMask())); }
    if(n->getType()==INTEGER_NODE) put(d.get(),"integer",hex(getInteger<uint512>(n)));
    for(const auto& kv:contexts) if(kv.second==n->getContext()) { put(d.get(),"context",string(kv.first)); break; }
    for(const auto& child:n->getChildren()) {
      Object row(PyDict_New()); put(row.get(),"labels",label(child));
      if(child) { put(row.get(),"type",PyLong_FromUnsignedLong(child->getType())); put(row.get(),"hash",hex(child->getHash())); }
      append(children.get(),row.release());
    }
    auto parents=n->getParents();
    for(const auto& kv:nodes) if(std::find(parents.begin(),parents.end(),kv.second)!=parents.end()) put(parent_labels.get(),kv.first,PyBool_FromLong(true));
    put(d.get(),"children",children.release()); put(d.get(),"parent_membership",parent_labels.release()); put(d.get(),"parent_count",PyLong_FromSize_t(parents.size()));
    if(render) { renderable(n); attempt(d.get(),"text",[&] { return printed(n); }); }
    return d.release();
  }
  PyObject* memory(const arch::MemoryAccess& m) {
    Object d(range(m)); put(d.get(),"address",hex(m.getAddress())); put(d.get(),"pc_relative",hex(m.getPcRelative())); put(d.get(),"size",PyLong_FromUnsignedLong(m.getSize()));
    put(d.get(),"segment",reg(m.getConstSegmentRegister())); put(d.get(),"base",reg(m.getConstBaseRegister())); put(d.get(),"index",reg(m.getConstIndexRegister()));
    put(d.get(),"displacement",imm(m.getConstDisplacement())); put(d.get(),"scale",imm(m.getConstScale())); put(d.get(),"lea",label(m.getLeaAst()));
    if(m.getLeaAst()) put(d.get(),"lea_value",hex(m.getLeaAst()->evaluate())); return d.release();
  }
  PyObject* expression(const SharedSymbolicExpression& e) {
    try { renderable(e->getAst()); }
    catch(const TransportError&) { throw; }
    catch(const std::exception&) { /* Guarded getters below observe absent roots. */ }
    Object d(PyDict_New()); put(d.get(),"id",PyLong_FromSize_t(e->getId())); put(d.get(),"type",PyLong_FromUnsignedLong(e->getType()));
    put(d.get(),"comment",string(e->getComment())); put(d.get(),"address",hex(e->getAddress())); put(d.get(),"disassembly",string(e->getDisassembly()));
    put(d.get(),"tainted",PyBool_FromLong(e->isTainted)); put(d.get(),"symbolized",PyBool_FromLong(e->isSymbolized()));
    put(d.get(),"is_memory",PyBool_FromLong(e->isMemory())); put(d.get(),"is_register",PyBool_FromLong(e->isRegister()));
    put(d.get(),"origin_memory",memory(e->getOriginMemory())); put(d.get(),"origin_register",reg(e->getOriginRegister()));
    attempt(d.get(),"root",[&] { return label(e->getAst()); });
    attempt(d.get(),"formatted_id",[&] { return string(e->getFormattedId()); });
    attempt(d.get(),"formatted_comment",[&] { return string(e->getFormattedComment()); });
    attempt(d.get(),"text",[&] { return string(e->getFormattedExpression()); }); return d.release();
  }
  // Keep undefined cyclic ownership outside the adapter's declared domain.
  bool reaches(const SharedAbstractNode& from,const AbstractNode* target,const SymbolicExpression* expression_target) {
    std::vector<SharedAbstractNode> pending{from}; std::unordered_set<const AbstractNode*> seen;
    while(!pending.empty()) {
      auto n=pending.back(); pending.pop_back(); if(!n||!seen.insert(n.get()).second) continue;
      if(n.get()==target) return true;
      for(auto c:n->getChildren()) pending.push_back(c);
      if(n->getType()==REFERENCE_NODE) {
        auto e=static_cast<ReferenceNode*>(n.get())->getSymbolicExpression();
        if(e.get()==expression_target) return true;
        pending.push_back(e->getAst()); pending.push_back(e->getOriginMemory().getLeaAst());
      }
    } return false;
  }
  void acyclic(const SharedAbstractNode& from,const AbstractNode* target,const SymbolicExpression* e=nullptr) {
    if(reaches(from,target,e)) throw TransportError("cyclic graph outside adapter domain");
  }
  PyObject* execute(PyObject* op) {
    auto action=text(op,"op");
    if(action=="context") {
      auto k=text(op,"key"); auto m=has(op,"share_modes") ? get(settings,op,"share_modes") : std::make_shared<modes::Modes>();
      settings[k]=m; contexts[k]=std::make_shared<AstContext>(m);
    }
    else if(action=="context_assign") { *get(contexts,op,"ctx")=*get(contexts,op,"source"); settings[text(op,"ctx")]=get(settings,op,"source"); }
    else if(action=="mode") { auto id=small(op,"id"); if(id>11) throw TransportError("invalid mode enum"); get(settings,op,"ctx")->setMode(static_cast<modes::mode_e>(id),flag(op,"enabled")); }
    else if(action=="representation") { auto id=small(op,"id"); if(id>3) throw TransportError("invalid representation enum"); get(contexts,op,"ctx")->setRepresentationMode(static_cast<representations::mode_e>(id)); }
    else if(action=="variable") {
      auto type=small(op,"type"); if(type>2) throw TransportError("invalid variable enum");
      auto v=std::make_shared<SymbolicVariable>(static_cast<variable_e>(type),number(op,"origin"),number(op,"id"),small(op,"size"),text(op,"alias"));
      v->setComment(text(op,"comment")); vars[text(op,"key")]=v;
    }
    else if(action=="variable_alias") get(vars,op,"var")->setAlias(text(op,"value"));
    else if(action=="node") {
      auto ctx=get(contexts,op,"ctx"); auto kind=text(op,"kind"); SharedAbstractNode n;
      if(kind=="integer") n=ctx->integer(big(op,"value"));
      else if(kind=="bv") n=ctx->bv(big(op,"value"),small(op,"size"));
      else if(kind=="variable") n=ctx->variable(get(vars,op,"var"));
      else if(kind=="reference") n=ctx->reference(get(expressions,op,"expr"));
      else if(kind=="add") n=ctx->bvadd(get(nodes,op,"left"),get(nodes,op,"right"));
      else if(kind=="xor") n=ctx->bvxor(get(nodes,op,"left"),get(nodes,op,"right"));
      else throw TransportError("unsupported node kind");
      nodes[text(op,"key")]=n;
    }
    else if(action=="node_state") return node(get(nodes,op,"node"),has(op,"render")&&flag(op,"render"));
    else if(action=="alias") nodes[text(op,"key")]=get(nodes,op,"node");
    else if(action=="child") {
      auto n=get(nodes,op,"node"); auto index=small(op,"index"); if(index>=n->getChildren().size()) throw TransportError("invalid child lookup"); nodes[text(op,"key")]=n->getChildren()[index];
    }
    else if(action=="set_child"||action=="add_child") {
      auto n=get(nodes,op,"node"), c=optional_node(op,"child"); acyclic(c,n.get());
      if(action=="set_child") n->setChild(small(op,"index"),c);
      else { if(!c) throw TransportError("null addChild outside domain"); n->addChild(c); }
    }
    else if(action=="resize_children") { auto n=get(nodes,op,"node"); auto count=small(op,"count"); if(count>n->getChildren().size()) throw TransportError("resize cannot add null slots"); n->getChildren().resize(count); }
    else if(action=="init") get(nodes,op,"node")->init(flag(op,"parents"));
    else if(action=="parent_add") get(nodes,op,"node")->setParent(get(nodes,op,"parent").get());
    else if(action=="parent_remove") get(nodes,op,"node")->removeParent(get(nodes,op,"parent").get());
    else if(action=="compare") {
      auto a=get(nodes,op,"left"),b=get(nodes,op,"right"); Object d(PyDict_New());
      put(d.get(),"identity",PyBool_FromLong(a==b)); put(d.get(),"equal",PyBool_FromLong(a->equalTo(b)));
      put(d.get(),"concrete_type",PyBool_FromLong(a->hasSameConcreteValueAndTypeAs(b))); put(d.get(),"replace_without_update",PyBool_FromLong(a->canReplaceNodeWithoutUpdate(b))); return d.release();
    }
    else if(action=="duplicate"||action=="unroll"||action=="dereference") {
      auto n=get(nodes,op,"node"); nodes[text(op,"key")]=action=="duplicate" ? newInstance(n.get()) : action=="unroll" ? unroll(n) : dereference(n);
    }
    else if(action=="variable_update") get(contexts,op,"ctx")->updateVariable(text(op,"name"),big(op,"value"));
    else if(action=="variable_init") get(contexts,op,"ctx")->initVariable(text(op,"name"),big(op,"value"),optional_node(op,"node"));
    else if(action=="variable_value") return hex(get(contexts,op,"ctx")->getVariableValue(text(op,"name")));
    else if(action=="variable_node") return label(get(contexts,op,"ctx")->getVariableNode(text(op,"name")));
    else if(action=="integer_value") return hex(getInteger<uint512>(get(nodes,op,"node")));
    else if(action=="extract"||action=="search") {
      auto n=get(nodes,op,"node"); Object rows(PyList_New(0));
      if(action=="extract") {
        for(auto c:childrenExtraction(n,flag(op,"unroll"),flag(op,"reverse"))) append(rows.get(),node(c,false));
      } else {
        auto kind=small(op,"type");
        if(kind!=ANY_NODE&&kind!=INTEGER_NODE&&kind!=BV_NODE&&kind!=VARIABLE_NODE&&kind!=BVADD_NODE&&kind!=BVXOR_NODE&&kind!=REFERENCE_NODE) throw TransportError("unsupported search enum");
        for(auto c:search(n,static_cast<ast_e>(kind))) append(rows.get(),node(c,false));
      }
      return rows.release();
    }
    else if(action=="expression") { auto t=small(op,"type"); if(t>2) throw TransportError("invalid expression enum"); expressions[text(op,"key")]=std::make_shared<SymbolicExpression>(optional_node(op,"node"),number(op,"id"),static_cast<expression_e>(t),text(op,"comment")); }
    else if(action=="expression_state") return expression(get(expressions,op,"expr"));
    else if(action=="expression_copy") expressions[text(op,"key")]=std::make_shared<SymbolicExpression>(*get(expressions,op,"expr"));
    else if(action=="expression_assign") {
      auto e=get(expressions,op,"expr"), source=get(expressions,op,"source");
      if(e!=source) {
        try { acyclic(source->getAst(),nullptr,e.get()); }
        catch(const TransportError&) { throw; }
        catch(const std::exception&) { /* Assignment of absent-root expressions is defined. */ }
        acyclic(source->getOriginMemory().getLeaAst(),nullptr,e.get());
      }
      *e=*source;
    }
    else if(action=="expression_ast") {
      auto e=get(expressions,op,"expr"); auto n=optional_node(op,"node"); if(!n) throw TransportError("null setAst outside native-defined domain"); acyclic(n,nullptr,e.get()); e->setAst(n);
    }
    else if(action=="expression_new_ast") nodes[text(op,"key")]=get(expressions,op,"expr")->getNewAst();
    else if(action=="expression_comment") get(expressions,op,"expr")->setComment(text(op,"value"));
    else if(action=="expression_address") get(expressions,op,"expr")->setAddress(number(op,"value"));
    else if(action=="expression_tainted") get(expressions,op,"expr")->isTainted=flag(op,"value");
    else if(action=="expression_disassembly") get(expressions,op,"expr")->writeBackDisassembly(text(op,"value"));
    else if(action=="expression_type") { auto t=small(op,"value"); if(t>2) throw TransportError("invalid expression enum"); get(expressions,op,"expr")->setType(static_cast<expression_e>(t)); }
    else if(action=="expression_memory") { auto e=get(expressions,op,"expr"); auto& m=get(memories,op,"memory"); acyclic(m.getLeaAst(),nullptr,e.get()); e->setOriginMemory(m); }
    else if(action=="expression_register") get(expressions,op,"expr")->setOriginRegister(make_reg(field(op,"value")));
    else if(action=="memory") { auto k=text(op,"key"); memories[k]=has(op,"address") ? arch::MemoryAccess(number(op,"address"),small(op,"size")) : arch::MemoryAccess(); }
    else if(action=="memory_copy") { const arch::MemoryAccess copy(get(memories,op,"memory")); memories[text(op,"key")]=copy; }
    else if(action=="memory_assign") get(memories,op,"memory")=get(memories,op,"source");
    else if(action=="memory_state") return memory(get(memories,op,"memory"));
    else if(action=="memory_compare") {
      auto& a=get(memories,op,"left"); auto& b=get(memories,op,"right"); Object d(PyDict_New());
      put(d.get(),"equal",PyBool_FromLong(a==b)); put(d.get(),"less",PyBool_FromLong(a<b)); put(d.get(),"reverse_less",PyBool_FromLong(b<a)); put(d.get(),"overlap",PyBool_FromLong(a.isOverlapWith(b))); put(d.get(),"reverse_overlap",PyBool_FromLong(b.isOverlapWith(a))); return d.release();
    }
    else if(action=="memory_address") get(memories,op,"memory").setAddress(number(op,"value"));
    else if(action=="memory_pc") get(memories,op,"memory").setPcRelative(number(op,"value"));
    else if(action=="memory_lea") get(memories,op,"memory").setLeaAst(optional_node(op,"node"));
    else if(action=="memory_bits") get(memories,op,"memory").setBits(small(op,"high"),small(op,"low"));
    else if(action=="memory_high") get(memories,op,"memory").setHigh(small(op,"value"));
    else if(action=="memory_low") get(memories,op,"memory").setLow(small(op,"value"));
    else if(action=="memory_register") {
      auto& m=get(memories,op,"memory"); auto r=make_reg(field(op,"value")); auto slot=text(op,"slot");
      if(slot=="base") m.setBaseRegister(r); else if(slot=="index") m.setIndexRegister(r); else if(slot=="segment") m.setSegmentRegister(r); else throw TransportError("invalid register slot");
    }
    else if(action=="memory_immediate") { auto& m=get(memories,op,"memory"); auto v=make_imm(field(op,"value")); auto slot=text(op,"slot"); if(slot=="scale") m.setScale(v); else if(slot=="displacement") m.setDisplacement(v); else throw TransportError("invalid immediate slot"); }
    else if(action=="memory_nested") {
      auto& m=get(memories,op,"memory"); auto slot=text(op,"slot"), mutation=text(op,"mutation");
      arch::BitsVector* v=nullptr; arch::arm::ArmOperandProperties* p=nullptr; arch::Immediate* immediate=nullptr;
      if(slot=="base") { v=&m.getBaseRegister(); p=&m.getBaseRegister(); }
      else if(slot=="index") { v=&m.getIndexRegister(); p=&m.getIndexRegister(); }
      else if(slot=="segment") { v=&m.getSegmentRegister(); p=&m.getSegmentRegister(); }
      else if(slot=="scale") { immediate=&m.getScale(); v=immediate; p=immediate; }
      else if(slot=="displacement") { immediate=&m.getDisplacement(); v=immediate; p=immediate; }
      else throw TransportError("invalid nested slot");
      if(mutation=="bits") v->setBits(small(op,"high"),small(op,"low"));
      else if(mutation=="high") v->setHigh(small(op,"value"));
      else if(mutation=="low") v->setLow(small(op,"value"));
      else if(mutation=="properties") set_properties(*p,field(op,"value"));
      else if(mutation=="value"&&immediate) immediate->setValue(number(op,"value"),small(op,"size"));
      else throw TransportError("invalid nested mutation");
    }
    else if(action=="watch_node") weak_nodes[text(op,"key")]=get(nodes,op,"node");
    else if(action=="watch_context") weak_contexts[text(op,"key")]=get(contexts,op,"ctx");
    else if(action=="alive_node") return PyBool_FromLong(!get(weak_nodes,op,"key").expired());
    else if(action=="alive_context") return PyBool_FromLong(!get(weak_contexts,op,"key").expired());
    else if(action=="garbage") get(contexts,op,"ctx")->garbage();
    else if(action=="drop_node") nodes.erase(text(op,"key"));
    else if(action=="drop_expression") expressions.erase(text(op,"key"));
    else if(action=="drop_context") { auto k=text(op,"key"); contexts.erase(k); settings.erase(k); }
    else if(action=="drop_variable") vars.erase(text(op,"key"));
    else if(action=="drop_memory") memories.erase(text(op,"key"));
    else throw TransportError("unknown operation");
    Py_RETURN_NONE;
  }
};
static PyObject* scenario(PyObject*,PyObject* args) {
  PyObject* ops; if(!PyArg_ParseTuple(args,"O!",&PyList_Type,&ops)) return nullptr;
  try {
    if(PyList_Size(ops)>1000) throw TransportError("too many operations");
    Session state; Object output(PyList_New(0));
    for(Py_ssize_t i=0;i<PyList_Size(ops);++i) {
      auto op=PyList_GetItem(ops,i); Object row(PyDict_New());
      try { put(row.get(),"result",state.execute(op)); }
      catch(const TransportError&) { throw; }
      catch(const std::exception& e) { put(row.get(),"error",string(e.what())); }
      append(output.get(),row.release());
    }
    return output.release();
  } catch(const std::exception& e) { PyErr_Clear(); PyErr_SetString(PyExc_ValueError,e.what()); return nullptr; }
}
static PyMethodDef methods[]={{"scenario",scenario,METH_VARARGS,"Observe an acyclic native graph scenario."},{nullptr,nullptr,0,nullptr}};
static PyModuleDef module={PyModuleDef_HEAD_INIT,"_ast_foundation_oracle",nullptr,-1,methods};
PyMODINIT_FUNC PyInit__ast_foundation_oracle() {
  Object m(PyModule_Create(&module)); if(!m) return nullptr;
  if(PyModule_AddStringConstant(m.get(),"source_fingerprints",SOURCE_FINGERPRINTS)<0) return nullptr;
  return m.release();
}
