// Source-pinned characterization only; production Rust never loads this DLL.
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

// Count the unchanged simplifier worklist to identify outer allocation roots.
unsigned callback_count(const SharedAbstractNode& root) {
  unsigned count = 0;
  std::vector<SharedAbstractNode> pending{root};
  while (!pending.empty()) {
    auto node = pending.back();
    pending.pop_back();
    ++count;
    for (const auto& child : node->getChildren())
      if (child->getBitvectorSize()) pending.push_back(child);
  }
  return count;
}

// Isolate variable-node or array-cell ownership while keeping observations free of strong handles.
struct Fixture {
  Context ctx;
  Instruction inst;
  MemoryAccess memory{0x1000, 2};
  SharedAbstractNode input;
  SharedAbstractNode replacement;
  std::weak_ptr<engines::symbolic::SymbolicVariable> variable;
  std::weak_ptr<engines::symbolic::SymbolicExpression> old_array;
  SharedSymbolicExpression replacement_array;
  unsigned mode, allocations = 0, remaining = 0;
  bool first = true;
  int symbolic_token = 0, read_token = 0, write_token = 0;
  std::ostringstream out;

  Fixture(unsigned arch, unsigned mode, unsigned optimized)
      : ctx(arch ? ARCH_AARCH64 : ARCH_ARM32), mode(mode) {
    auto ast = ctx.getAstContext();
    memory.setBaseRegister(ctx.getRegister(arch ? "x1" : "r1"));
    inst.setAddress(0x400);
    inst.setDisassembly("memory lifetime");
    if (mode == 0) {
      auto source = ctx.newSymbolicVariable(8, "temporary source");
      variable = source;
      input = ast->concat(ast->bv(7, 8), ast->variable(source));
      ctx.setConcreteVariableValue(source, 2);
    } else {
      ctx.setMode(modes::MEMORY_ARRAY, true);
      ctx.symbolizeMemory(MemoryAccess(0x2000, 1), "old array source");
      old_array = ctx.getSymbolicMemory(0x2000);
      variable = ctx.getSymbolicVariables().begin()->second;
      replacement_array = ctx.newSymbolicExpression(ast->array(ctx.getGprBitSize()), "replacement array");
      replacement = ast->store(ast->reference(replacement_array), ast->bv(9, ctx.getGprBitSize()), ast->bv(3, 8));
      input = ast->bv(0x702, 16);
    }
    ctx.setMode(modes::AST_OPTIMIZATIONS, optimized != 0);
    out << '[' << std::boolalpha;
  }

  // Store scalars only, so observation cannot prolong a weak owner's lifetime.
  template<class... T> void row(const char* label, const T&... values) {
    if (!first) out << ',';
    first = false;
    out << "[\"" << label << '\"';
    ((out << ',' << values), ...);
    out << ']';
  }

  void state(const char* label) {
    row(label, !variable.expired(), !old_array.expired(), input->evaluate());
  }

  void install() {
    ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback(
      [this](Context&, const Register&) { state("read"); }, &read_token));
    ctx.addCallback(SET_CONCRETE_MEMORY_VALUE, setConcreteMemoryValueCallback(
      [this](Context&, const MemoryAccess&, const uint512& value) {
        row("write", !variable.expired(), !old_array.expired(), input->evaluate(), value);
      }, &write_token));
    ctx.addCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(
      [this](Context& owner, const SharedAbstractNode& node) {
        bool root = remaining == 0;
        if (root) {
          ++allocations;
          remaining = callback_count(node) - 1;
          row("root", allocations, unsigned(node->getType()), node->getBitvectorSize(),
              node->evaluate(), !variable.expired(), !old_array.expired());
        } else {
          --remaining;
          row("child", allocations, unsigned(node->getType()), node->getBitvectorSize(),
              node->evaluate(), !variable.expired(), !old_array.expired());
        }
        if (root && mode == 0 && allocations == 2) {
          input->setChild(1, owner.getAstContext()->bv(5, 8));
          state("mutated");
          remaining = 0;
          return owner.getAstContext()->bv(2, 8);
        }
        if (root && mode == 1 && allocations == 1) {
          owner.getSymbolicEngine()->concretizeAllMemory();
          state("cleared");
          remaining = callback_count(replacement) - 1;
          return replacement;
        }
        return node;
      }, &symbolic_token));
  }

  std::string run(unsigned wrapper) {
    state("start");
    install();
    auto result = wrapper ? ctx.createSymbolicExpression(inst, input, OperandWrapper(memory), "lifetime")
                          : ctx.createSymbolicMemoryExpression(inst, input, memory, "lifetime");
    row("done", result->getId(), !variable.expired(), !old_array.expired(), input->evaluate(),
        ctx.getConcreteMemoryValue(memory, false), inst.symbolicExpressions.size());
    for (const auto& expression : inst.symbolicExpressions)
      row("attached", expression->getId(), unsigned(expression->getType()),
          expression->getOriginMemory().getAddress(), expression->getOriginMemory().getSize(),
          unsigned(expression->getAst()->getType()), expression->getAst()->getBitvectorSize(),
          expression->getAst()->evaluate());
    out << ']';
    return out.str();
  }
};
}

/** Observe one finite lifetime scenario; selectors are architecture, mode, optimization and wrapper flags. */
extern "C" __declspec(dllexport) const char* observe_memory_lifetime(
    unsigned arch, unsigned mode, unsigned optimized, unsigned wrapper) {
  static thread_local std::string result;
  try {
    Fixture fixture(arch, mode, optimized);
    result = fixture.run(wrapper);
  } catch (const std::exception& error) {
    result = std::string("[[\"error\",\"") + error.what() + "\"]]";
  }
  return result.c_str();
}
