//! Observe the public native converters without the Solver/Python facade.
#include <triton/context.hpp>
#include <triton/tritonToZ3.hpp>
#include <triton/z3ToTriton.hpp>
#include <triton/tritonToBitwuzla.hpp>
#include <algorithm>
#include <iomanip>
#include <sstream>
#include <string>
#include <vector>

using Node = triton::ast::SharedAbstractNode;
static std::string quote(const std::string& value) {
  std::ostringstream out; out << '"';
  for (unsigned char c : value) {
    switch(c) { case '"': out << "\\\""; break; case '\\': out << "\\\\"; break;
      case '\n': out << "\\n"; break; case '\r': out << "\\r"; break; case '\t': out << "\\t"; break;
      default: if(c < 32) out << "\\u" << std::hex << std::setw(4) << std::setfill('0') << unsigned(c); else out << c; }
  }
  return out.str() + '"';
}
static std::string strings(const std::vector<std::string>& entries) {
  std::string out="["; for(const auto& e:entries) { if(out.size()>1) out+=','; out+=quote(e); } return out+"]";
}
static std::vector<Node> fixtures(triton::Context& ctx, unsigned width, const char* value, const std::string& group) {
  auto a=ctx.getAstContext(); auto v=ctx.newSymbolicVariable(width,"first"), w=ctx.newSymbolicVariable(width,"second");
  auto x=a->variable(v), y=a->variable(w); ctx.setConcreteVariableValue(v,triton::uint512(value)); ctx.setConcreteVariableValue(w,1);
  auto c=a->bv(3,width); auto eq=a->equal(x,y), ne=a->distinct(x,y);
  if(group=="arith") {
    std::vector<Node> out={x,y,a->bv(0,width),c,a->bvadd(x,y),a->bvsub(x,y),a->bvmul(x,y),a->bvand(x,y),a->bvor(x,y),a->bvxor(x,y),a->bvnand(x,y),a->bvnor(x,y),a->bvxnor(x,y),a->bvnot(x),a->bvneg(x),a->bvsdiv(x,y),a->bvudiv(x,y),a->bvsrem(x,y),a->bvurem(x,y),a->bvsmod(x,y),a->bvshl(x,y),a->bvlshr(x,y),a->bvashr(x,y),a->bvrol(x,3),a->bvror(x,3),a->extract(width-1,0,x),a->ite(eq,x,y)};
    if(width<512) { out.push_back(a->zx(1,x)); out.push_back(a->sx(1,x)); }
    if(width<=256) out.push_back(a->concat(x,y));
    if(width%8==0) out.push_back(a->bswap(x));
    return out;
  }
  if(group=="predicate") return {eq,ne,a->bvule(x,y),a->bvult(x,y),a->bvuge(x,y),a->bvugt(x,y),a->bvsle(x,y),a->bvslt(x,y),a->bvsge(x,y),a->bvsgt(x,y),a->iff(eq,ne),a->land(eq,ne),a->lor(eq,ne),a->lxor(eq,ne),a->lnot(eq),a->forall(std::vector<Node>{x},eq)};
  if(group=="array") { auto array=a->array(width); auto stored=a->store(array,x,a->bv(42,8)); return {array,stored,a->select(stored,x)}; }
  if(group=="errors") return {a->integer(123),a->string("unbound"),a->assert_(eq),a->declare(x),a->compound(std::vector<Node>{x,y}),a->let("bound",x,y)};
  return {x,x,y,a->bvadd(x,y),a->reference(ctx.newSymbolicExpression(x,"reference")),a->bv(1,8),a->bv(1,128)};
}

//! Return one JSON observation; static storage stays valid until the next call on this thread.
extern "C" __declspec(dllexport) const char* smt_observe(const char* backend, unsigned eval, unsigned width, const char* value, const char* op) {
  static thread_local std::string result;
  try {
    triton::Context ctx(triton::arch::ARCH_AARCH64); auto nodes=fixtures(ctx,width,value,op);
    std::vector<std::string> outputs,reversed,variables; std::vector<size_t> sorts;
    if(std::string(backend)=="z3") {
      triton::ast::TritonToZ3 converter(eval!=0); triton::ast::Z3ToTriton reverse(ctx.getAstContext());
      for(const auto& node:nodes) {
        try { auto term=converter.convert(node); outputs.push_back(term.to_string());
          try { std::ostringstream text; text << reverse.convert(term); reversed.push_back(text.str()); }
          catch(const std::exception& e) { reversed.push_back(std::string("error:")+e.what()); }
        } catch(const std::exception& e) { outputs.push_back(std::string("error:")+e.what()); reversed.push_back("skipped"); }
      }
      for(const auto& entry:converter.variables) { std::ostringstream text; text << entry.second; variables.push_back(entry.first+":"+std::to_string(entry.second->getId())+":"+text.str()); }
    } else {
      auto tm=bitwuzla_term_manager_new(); auto options=bitwuzla_options_new(); auto solver=bitwuzla_new(tm,options);
      { triton::ast::TritonToBitwuzla converter(eval!=0);
        for(const auto& node:nodes) {
          try { auto term=converter.convert(node,solver); outputs.push_back(term ? bitwuzla_term_to_string(term) : "null"); }
          catch(const std::exception& e) { outputs.push_back(std::string("error:")+e.what()); }
        }
        for(const auto& entry:converter.getVariables()) { std::ostringstream text; text << entry.second; variables.push_back(std::string(bitwuzla_term_get_symbol(entry.first))+":"+std::to_string(entry.second->getId())+":"+text.str()); }
        for(const auto& entry:converter.getBitvectorSorts()) sorts.push_back(entry.first);
      }
      bitwuzla_delete(solver); bitwuzla_options_delete(options); bitwuzla_term_manager_delete(tm);
    }
    std::sort(variables.begin(),variables.end());
    result="{\"outputs\":"+strings(outputs)+",\"reverse\":"+strings(reversed)+",\"sorts\":[";
    for(auto width:sorts) { if(result.back()!='[')result+=','; result+=std::to_string(width); }
    result+="],\"variables\":"+strings(variables)+"}";
  } catch(const std::exception& e) { result=quote(std::string("error:")+e.what()); }
  return result.c_str();
}
