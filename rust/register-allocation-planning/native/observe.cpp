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

struct Fixture {
  Context ctx;
  Instruction inst;
  Register reg;
  Register parent;
  SharedAbstractNode input;
  SharedSymbolicExpression result;
  std::vector<SharedSymbolicExpression> retained;
  std::ostringstream out;
  bool first = true;
  bool fired = false;
  unsigned depth = 0;
  unsigned mode;
  int symbolic_token = 0, read_token = 0, write_token = 0;

  Fixture(unsigned arch, unsigned target, unsigned mode)
      : ctx(arch ? ARCH_AARCH64 : ARCH_ARM32), mode(mode) {
    const char* a64[] = {"x0", "w0", "b0", "c", "xzr"};
    const char* arm[] = {"r0", "r0", "r0", "c", "r0"};
    reg = ctx.getRegister(arch ? a64[target] : arm[target]);
    if (!arch && (target == 1 || target == 2))
      reg = Register(reg.getId(), target == 1 ? "low-word" : "low-byte", reg.getParent(), target == 1 ? 15 : 7, 0, true);
    parent = ctx.getParentRegister(reg);
    inst.setAddress(0x400);
    inst.setDisassembly("register allocation");
    ctx.setConcreteRegisterValue(parent, parent.getBitSize() == 1 ? 0 : 0x12345678, false);
    out << '[' << std::boolalpha;
  }

  template<class... T> void row(const char* label, const T&... values) {
    if (!first) out << ',';
    first = false;
    out << '[' << quoted(label);
    ((out << ',' << values), ...);
    out << ']';
  }

  void expression(const char* label, const SharedSymbolicExpression& expr) {
    if (!expr) { row(label, -1); return; }
    row(label, expr->getId(), unsigned(expr->getType()), quoted(expr->getOriginRegister().getName()),
        quoted(expr->getComment()), expr->getAddress(), quoted(expr->getDisassembly()),
        expr->getAst()->getBitvectorSize(), expr->getAst()->evaluate());
  }

  void snapshot(const char* label) {
    auto owner = ctx.getSymbolicRegister(parent);
    row(label, owner ? int(owner->getId()) : -1, ctx.getConcreteRegisterValue(parent, false),
        inst.getWrittenRegisters().size(), inst.symbolicExpressions.size());
    row("visible", ctx.isSymbolicExpressionExists(0), ctx.isSymbolicExpressionExists(1),
        ctx.isSymbolicExpressionExists(2), ctx.isSymbolicExpressionExists(3),
        ctx.isSymbolicExpressionExists(4), ctx.isSymbolicExpressionExists(5));
  }

  void install() {
    ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback(
      [this](Context& owner, const Register& r) {
        row("read", quoted(r.getName()));
        if (mode == 13 || mode == 14) {
          auto nested = owner.createSymbolicVolatileExpression(inst, owner.getAstContext()->bv(13, 8), "read nested");
          expression("read-nested", nested);
        }
        if (mode == 14) throw std::runtime_error("register read failure");
        if (mode == 8) throw std::runtime_error("register read failure");
      }, &read_token));
    ctx.addCallback(SET_CONCRETE_REGISTER_VALUE, setConcreteRegisterValueCallback(
      [this](Context& owner, const Register& r, const uint512& value) {
        row("write", quoted(r.getName()), value);
        snapshot("write-state");
        if (mode == 9) throw std::runtime_error("register write failure");
        if (mode == 12) {
          auto current = owner.getSymbolicRegister(parent);
          current->setAst(owner.getAstContext()->bv(0, parent.getBitSize()));
        }
        if (mode == 11) {
          auto nested = owner.createSymbolicVolatileExpression(inst, owner.getAstContext()->bv(11, 8), "write nested");
          retained.push_back(nested);
          expression("write-nested", nested);
        }
      }, &write_token));
    ctx.addCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(
      [this](Context& owner, const SharedAbstractNode& node) {
        row("visit", depth, unsigned(node->getType()), node->getBitvectorSize(), node->evaluate());
        snapshot("visit-state");
        if (depth || fired) return node;
        fired = true;
        if (mode == 1) return owner.getAstContext()->bv(node->getBitvectorSize() == 1 ? 0 : 2, node->getBitvectorSize());
        if (mode == 5) return owner.getAstContext()->bv(1, node->getBitvectorSize() == 1 ? 8 : 1);
        if (mode == 6) {
          inst.setAddress(0x500);
          inst.setDisassembly("callback register allocation");
        }
        if (mode == 2 || mode == 3 || mode == 4 || mode == 10) {
          ++depth;
          auto nested_node = owner.getAstContext()->bv(1, parent.getBitSize());
          if (mode == 3) {
            auto nested = owner.createSymbolicRegisterExpression(inst, nested_node, parent, "nested register");
            expression("nested", nested);
          } else if (mode == 10) {
            auto nested = owner.newSymbolicExpression(nested_node, "dropped nested");
            expression("nested", nested);
          } else {
            auto nested = owner.createSymbolicVolatileExpression(inst, nested_node, "nested volatile");
            expression("nested", nested);
          }
          --depth;
          if (mode == 4) throw std::runtime_error("register symbolic failure");
        }
        if (mode == 7) return SharedAbstractNode(nullptr);
        return node;
      }, &symbolic_token));
  }

  void run(unsigned operation, unsigned optimized, unsigned prepopulate) {
    auto ast = ctx.getAstContext();
    if (prepopulate) retained.push_back(ctx.createSymbolicVolatileExpression(inst, ast->bv(3, 8), "prior"));
    row("target", quoted(reg.getName()), reg.getBitSize(), quoted(parent.getName()), parent.getBitSize(), parent.isMutable());
    ctx.setMode(modes::AST_OPTIMIZATIONS, optimized != 0);
    input = ast->bv(1, reg.getBitSize());
    install();
    snapshot("before");
    try {
      result = operation ? ctx.createSymbolicExpression(inst, input, OperandWrapper(reg), "outer register")
                         : ctx.createSymbolicRegisterExpression(inst, input, reg, "outer register");
      expression("result", result);
    } catch (const std::exception& error) {
      row("error", quoted(error.what()));
    }
    snapshot("after");
    expression("owner", ctx.getSymbolicRegister(parent));
    for (const auto& expr : inst.symbolicExpressions) expression("attached", expr);
    auto written = std::vector<std::pair<Register, SharedAbstractNode>>(inst.getWrittenRegisters().begin(), inst.getWrittenRegisters().end());
    // ADR-029 excludes allocator pointer order only for equivalent register keys.
    std::stable_sort(written.begin(), written.end(), [this](const auto& a, const auto& b) {
      if (a.first < b.first) return true;
      if (b.first < a.first) return false;
      return (a.second == input) < (b.second == input);
    });
    for (const auto& item : written)
      row("written", quoted(item.first.getName()), item.second == input, item.second->getBitvectorSize(), item.second->evaluate());
    auto live = ctx.getSymbolicExpressions();
    std::vector<usize> ids;
    for (const auto& item : live) ids.push_back(item.first);
    std::sort(ids.begin(), ids.end());
    for (auto id : ids) row("live", id);
    if (mode == 8 && (reg.getSize() == 1 || reg.getSize() == 2))
      row("retry-read", ctx.getConcreteRegisterValue(parent));
    if (mode == 9 && parent.isMutable()) {
      auto value = parent.getBitSize() == 1 ? 0 : 3;
      ctx.setConcreteRegisterValue(parent, value);
      row("retry-write", ctx.getConcreteRegisterValue(parent, false));
    }
    ctx.removeCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(nullptr, &symbolic_token));
    auto probe = ctx.newSymbolicExpression(ast->bv(0, 8), "next ID probe");
    row("next-id", probe->getId());
  }
};
}

extern "C" __declspec(dllexport) const char* observe_register_allocation(
    unsigned arch, unsigned operation, unsigned target, unsigned mode, unsigned optimized, unsigned prepopulate) {
  static thread_local std::string result;
  try {
    Fixture fixture(arch, target, mode);
    fixture.run(operation, optimized, prepopulate);
    fixture.out << ']';
    result = fixture.out.str();
  } catch (const std::exception& error) {
    result = "[[\"fixture-error\"," + quoted(error.what()) + "]]";
  }
  return result.c_str();
}
