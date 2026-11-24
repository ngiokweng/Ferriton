// Characterization transport only; production Rust never loads this helper.
#include <algorithm>
#include <iomanip>
#include <sstream>
#include <string>
#include <vector>
#include <triton/context.hpp>

namespace {
using namespace triton;
using namespace triton::arch;
using namespace triton::callbacks;
using ast::SharedAbstractNode;
using engines::symbolic::SharedSymbolicExpression;
using engines::symbolic::SharedSymbolicVariable;

std::string quoted(const std::string& value) {
  std::ostringstream out;
  out << '"';
  for (unsigned char ch : value) {
    if (ch == '"' || ch == '\\') out << '\\' << ch;
    else if (ch < 32) out << "\\u" << std::hex << std::setw(4) << std::setfill('0') << unsigned(ch) << std::dec;
    else out << ch;
  }
  out << '"';
  return out.str();
}

template<class Map> std::string ids(const Map& values) {
  std::vector<usize> keys;
  for (const auto& item : values) keys.push_back(item.first);
  std::sort(keys.begin(), keys.end());
  std::ostringstream out;
  out << '[';
  for (usize i = 0; i < keys.size(); ++i) {
    if (i) out << ',';
    out << keys[i];
  }
  out << ']';
  return out.str();
}

struct Fixture {
  Context ctx;
  Register reg, parent;
  SharedSymbolicVariable result;
  std::vector<SharedSymbolicVariable> kept_variables;
  std::vector<SharedSymbolicExpression> kept_expressions;
  std::ostringstream out;
  bool first = true, symbolic_fired = false, read_fired = false, write_fired = false;
  unsigned mode, depth = 0, reads = 0, writes = 0;
  int symbolic_token = 0, read_token = 0, write_token = 0;

  Fixture(unsigned arch, unsigned target, unsigned mode, unsigned seed)
      : ctx(arch ? ARCH_AARCH64 : ARCH_ARM32), mode(mode) {
    const char* a64[] = {"x0", "w0", "b0", "c", "xzr"};
    const char* arm[] = {"r0", "r0", "r0", "c", "r0"};
    reg = ctx.getRegister(arch ? a64[target] : arm[target]);
    if (!arch && (target == 1 || target == 2))
      reg = Register(reg.getId(), target == 1 ? "low-word" : "low-byte", reg.getParent(), target == 1 ? 15 : 7, 0, true);
    parent = ctx.getParentRegister(reg);
    const uint512 wide = arch ? uint512(0x123456789abcdef0ULL) : uint512(0x12345678);
    ctx.setConcreteRegisterValue(parent, parent.getBitSize() == 1 ? seed : seed ? wide : uint512(3), false);
    out << '[' << std::boolalpha;
  }

  template<class... T> void row(const char* label, const T&... values) {
    if (!first) out << ',';
    first = false;
    out << '[' << quoted(label);
    ((out << ',' << values), ...);
    out << ']';
  }

  void snapshot(const char* label) {
    auto owner = ctx.getSymbolicRegister(parent);
    row(label, ctx.getConcreteRegisterValue(parent, false), owner ? int(owner->getId()) : -1,
        ids(ctx.getSymbolicExpressions()), ids(ctx.getSymbolicVariables()));
  }

  void variable(const char* label, const SharedSymbolicVariable& var) {
    std::string concrete;
    try {
      std::ostringstream value;
      value << ctx.getConcreteVariableValue(var);
      concrete = value.str();
    } catch (const std::exception& error) {
      // A retained variable can outlive its AST value; observe that public error.
      concrete = quoted(std::string("error: ") + error.what());
    }
    row(label, var->getId(), unsigned(var->getType()), var->getOrigin(), var->getSize(),
        quoted(var->getAlias()), concrete);
  }

  void nested_symbolize(const char* label) {
    ++depth;
    auto var = ctx.symbolizeRegister(parent, "nested");
    kept_variables.push_back(var);
    variable(label, var);
    --depth;
  }

  void install() {
    ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback(
      [this](Context&, const Register& r) {
        row("read", ++reads, quoted(r.getName()));
        snapshot("read-state");
        auto values = ctx.getSymbolicVariables();
        std::vector<usize> ids;
        for (const auto& item : values) ids.push_back(item.first);
        std::sort(ids.begin(), ids.end());
        for (auto id : ids) variable("read-variable", values.at(id));
        values.clear();
        if (mode == 7) throw std::runtime_error("symbolization read failure");
        if (!read_fired && (mode == 8 || mode == 9)) {
          read_fired = true;
          if (parent.isMutable()) nested_symbolize("read-nested");
          if (mode == 9) throw std::runtime_error("symbolization read failure");
        }
        if (!depth && reads == 2 && !read_fired && mode >= 16) {
          read_fired = true;
          if (mode != 16) nested_symbolize("preservation-nested");
          if (mode != 17) throw std::runtime_error("symbolization preservation read failure");
        }
      }, &read_token));
    ctx.addCallback(SET_CONCRETE_REGISTER_VALUE, setConcreteRegisterValueCallback(
      [this](Context& owner, const Register& r, const uint512& value) {
        row("write", ++writes, quoted(r.getName()), value);
        snapshot("write-state");
        auto values = owner.getSymbolicVariables();
        std::vector<usize> ids;
        for (const auto& item : values) ids.push_back(item.first);
        std::sort(ids.begin(), ids.end());
        for (auto id : ids) variable("write-variable", values.at(id));
        values.clear();
        if (!depth && mode == 10) throw std::runtime_error("symbolization variable write failure");
        if (!depth && mode == 11 && writes == 2) throw std::runtime_error("symbolization assignment write failure");
        if (!depth && !write_fired && (mode == 12 || mode == 13)) {
          write_fired = true;
          nested_symbolize("write-nested");
          if (mode == 13) throw std::runtime_error("symbolization nested write failure");
        }
        if (!depth && !write_fired && mode == 14) {
          write_fired = true;
          auto vars = owner.getSymbolicVariables();
          auto id = usize(0);
          for (const auto& item : vars) id = std::max(id, item.first);
          owner.setConcreteVariableValue(vars.at(id), r.getBitSize() == 1 ? 0 : 1);
          row("variable-mutated", id, owner.getConcreteVariableValue(vars.at(id)));
        }
        if (!depth && mode == 15 && writes == 2) {
          auto expr = owner.getSymbolicRegister(parent);
          expr->setAst(owner.getAstContext()->bv(0, parent.getBitSize()));
          row("owner-mutated", expr->getId());
          auto vars = owner.getSymbolicVariables();
          for (const auto& item : vars) variable("mutation-variable", item.second);
        }
      }, &write_token));
    ctx.addCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(
      [this](Context& owner, const SharedAbstractNode& node) {
        row("visit", depth, unsigned(node->getType()), node->getBitvectorSize(), node->evaluate());
        snapshot("visit-state");
        if (depth || symbolic_fired) return node;
        symbolic_fired = true;
        if (mode == 1) return owner.getAstContext()->bv(node->getBitvectorSize() == 1 ? 0 : 2, node->getBitvectorSize());
        if (mode == 5) return owner.getAstContext()->bv(1, node->getBitvectorSize() == 1 ? 8 : 1);
        if (mode == 6) return SharedAbstractNode(nullptr);
        if (mode == 3) nested_symbolize("symbolic-nested");
        if (mode == 2 || mode == 4) {
          ++depth;
          auto expr = owner.newSymbolicExpression(owner.getAstContext()->bv(5, 8), "nested volatile");
          kept_expressions.push_back(expr);
          row("nested-expression", expr->getId());
          --depth;
          if (mode == 4) throw std::runtime_error("symbolization symbolic failure");
        }
        return node;
      }, &symbolic_token));
  }

  void run(unsigned optimized, unsigned prepopulate) {
    if (prepopulate) ctx.symbolizeRegister(parent.isMutable() ? parent : ctx.getRegister("x1"), "prior");
    row("target", quoted(reg.getName()), reg.getId(), reg.getBitSize(), quoted(parent.getName()),
        parent.getId(), parent.getBitSize(), reg.isMutable());
    ctx.setMode(modes::AST_OPTIMIZATIONS, optimized != 0);
    install();
    snapshot("before");
    try {
      result = ctx.symbolizeRegister(reg, "outer \xE9\x9B\xAA");
      variable("result", result);
    } catch (const std::exception& error) {
      row("error", quoted(error.what()));
    }
    snapshot("after");
    auto owner = ctx.getSymbolicRegister(parent);
    if (owner) row("owner", owner->getId(), unsigned(owner->getType()), quoted(owner->getOriginRegister().getName()),
                   owner->getAst()->getBitvectorSize(), owner->getAst()->evaluate(), owner->getAst()->isSymbolized());
    else row("owner", -1);
    auto vars = ctx.getSymbolicVariables();
    std::vector<usize> keys;
    for (const auto& item : vars) keys.push_back(item.first);
    std::sort(keys.begin(), keys.end());
    for (auto id : keys) variable("live-variable", vars.at(id));
    vars.clear();
    result.reset();
    owner.reset();
    snapshot("released");
    ctx.removeCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(nullptr, &symbolic_token));
    if (mode == 7 || mode == 9 || ((mode == 16 || mode == 18) && read_fired))
      row("retry-read", ctx.getConcreteRegisterValue(parent));
    if ((mode == 10 && writes) || (mode == 11 && writes >= 2) || (mode == 13 && write_fired)) {
      ctx.setConcreteRegisterValue(parent, parent.getBitSize() == 1 ? 0 : 3);
      row("retry-write", ctx.getConcreteRegisterValue(parent, false));
    }
    auto probe = ctx.newSymbolicExpression(ctx.getAstContext()->bv(0, 8));
    auto var = ctx.newSymbolicVariable(8, "next variable");
    row("next-ids", probe->getId(), var->getId());
  }
};
}

extern "C" __declspec(dllexport) const char* observe_register_symbolization(
    unsigned arch, unsigned target, unsigned mode, unsigned optimized, unsigned prepopulate, unsigned seed) {
  static thread_local std::string result;
  try {
    Fixture fixture(arch, target, mode, seed);
    fixture.run(optimized, prepopulate);
    fixture.out << ']';
    result = fixture.out.str();
  } catch (const std::exception& error) {
    result = "[[\"fixture-error\"," + quoted(error.what()) + "]]";
  }
  return result.c_str();
}
