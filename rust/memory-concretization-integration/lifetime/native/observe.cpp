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

// Count the unchanged/replacement simplifier worklist without retaining a queried owner.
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

struct Probe : engines::symbolic::SymbolicEngine {
  Probe(const engines::symbolic::SymbolicEngine& other) : SymbolicEngine(other) {}
  SharedSymbolicExpression array() const { return memoryArray; }
  usize next() const { return uniqueSymExprId; }
};

// Only weak old owners survive fixture setup. A disjoint replacement owns none of them.
struct Fixture {
  Context ctx;
  unsigned mode, size, allocations = 0, remaining = 0;
  uint64 seed_address;
  MemoryAccess memory;
  SharedAbstractNode replacement;
  SharedSymbolicExpression replacement_array;
  std::weak_ptr<engines::symbolic::SymbolicVariable> old_variable;
  std::weak_ptr<engines::symbolic::SymbolicExpression> old_array;
  bool first = true;
  int symbolic_token = 0, read_token = 0;
  std::ostringstream out;

  Fixture(unsigned arch, unsigned mode, unsigned optimized, unsigned count)
      : ctx(arch ? ARCH_AARCH64 : ARCH_ARM32), mode(mode), size(count ? 2 : 1),
        seed_address(mode == 0 ? 0x2000 : 0x1000), memory(0x1000, size) {
    ctx.setConcreteMemoryValue(uint64(0x1000), uint8(2), false);
    ctx.setConcreteMemoryValue(uint64(0x1001), uint8(7), false);
    ctx.setConcreteMemoryValue(seed_address, uint8(2), false);
    ctx.setMode(modes::MEMORY_ARRAY, true);
    ctx.symbolizeMemory(MemoryAccess(seed_address, 1), "old source");
    old_array = ctx.getSymbolicMemory(seed_address);
    old_variable = ctx.getSymbolicVariables().begin()->second;
    auto ast = ctx.getAstContext();
    replacement_array = ctx.newSymbolicExpression(ast->array(ctx.getGprBitSize()), "replacement array");
    replacement = ast->store(ast->reference(replacement_array), ast->bv(9, ctx.getGprBitSize()), ast->bv(3, 8));
    ctx.setMode(modes::AST_OPTIMIZATIONS, optimized != 0);
    out << '[' << std::boolalpha;
  }

  // Persist only scalar observations so the observer cannot extend tested lifetimes.
  template<class... T> void row(const char* label, const T&... values) {
    if (!first) out << ',';
    first = false;
    out << "[\"" << label << '"';
    ((out << ',' << values), ...);
    out << ']';
  }

  bool seed_owner() const { return ctx.getSymbolicMemory(seed_address) != nullptr; }
  bool first_owner() const { return ctx.getSymbolicMemory(uint64(0x1000)) != nullptr; }

  void state(const char* label) {
    row(label, !old_variable.expired(), !old_array.expired(), seed_owner(), first_owner());
  }

  void install() {
    ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback(
      [this](Context&, const MemoryAccess& mem) {
        row("read", mem.getAddress(), !old_variable.expired(), !old_array.expired(), seed_owner(), first_owner());
      }, &read_token));
    ctx.addCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(
      [this](Context& owner, const SharedAbstractNode& node) {
        const bool root = remaining == 0;
        if (root) {
          ++allocations;
          remaining = callback_count(node) - 1;
        } else --remaining;
        row(root ? "root" : "child", allocations, unsigned(node->getType()), node->getBitvectorSize(),
            node->evaluate(), !old_variable.expired(), !old_array.expired(), seed_owner(), first_owner());
        if (root && allocations == 1 && mode < 2) {
          if (mode == 0) { owner.concretizeAllMemory(); state("cleared"); }
          remaining = callback_count(replacement) - 1;
          return replacement;
        }
        return node;
      }, &symbolic_token));
  }

  std::string run(unsigned operation) {
    state("start");
    install();
    if (operation) {
      const std::vector<uint8> bytes = size == 1 ? std::vector<uint8>{5} : std::vector<uint8>{5, 9};
      ctx.setConcreteMemoryAreaValue(memory.getAddress(), bytes, false);
    } else ctx.concretizeMemory(memory);
    state("returned");
    Probe probe(*ctx.getSymbolicEngine());
    auto array = probe.array();
    row("array", array->getId(), probe.next(), unsigned(array->getAst()->getType()),
        array->getOriginMemory().getAddress(), array->getOriginMemory().getSize());
    for (unsigned i = 0; i < size; ++i) {
      const uint64 at = memory.getAddress() + i;
      row("byte", i, unsigned(ctx.getConcreteMemoryValue(at, false)),
          ctx.getAstContext()->select(ctx.getAstContext()->reference(array), at)->evaluate(),
          ctx.getSymbolicMemory(at) != nullptr);
    }
    out << ']';
    return out.str();
  }
};
}

/** Return one trace for architecture, owner mode, optimization, byte-count and operation selectors. */
extern "C" __declspec(dllexport) const char* observe_concretization_lifetime(
    unsigned arch, unsigned mode, unsigned optimized, unsigned count, unsigned operation) {
  static thread_local std::string result;
  try {
    Fixture fixture(arch, mode, optimized, count);
    result = fixture.run(operation);
  } catch (const std::exception& error) {
    result = std::string("[[\"error\",\"") + error.what() + "\"]]";
  }
  return result.c_str();
}
