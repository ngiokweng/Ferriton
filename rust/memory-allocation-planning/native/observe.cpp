// Characterization only; production Rust never loads this observer.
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

template<class Map> std::string ids(const Map& map) {
  std::vector<uint64> keys;
  for (const auto& item : map) keys.push_back(item.first);
  std::sort(keys.begin(), keys.end());
  std::ostringstream out;
  out << '[';
  for (usize i = 0; i < keys.size(); ++i) { if (i) out << ','; out << keys[i]; }
  out << ']';
  return out.str();
}

struct Fixture {
  Context ctx;
  Instruction inst;
  MemoryAccess mem;
  SharedAbstractNode input;
  SharedSymbolicVariable source, address_variable;
  SharedSymbolicExpression result;
  std::vector<SharedSymbolicExpression> kept;
  unsigned mode, size, storage, depth = 0, visits = 0, allocations = 0, remaining = 0, selected = 0;
  bool first = true, fired = false;
  int sym_token = 0, read_token = 0, write_token = 0;
  std::ostringstream out;

  Fixture(unsigned arch, unsigned target, unsigned storage, unsigned mode)
      : ctx(arch ? ARCH_AARCH64 : ARCH_ARM32), mode(mode), storage(storage) {
    const unsigned sizes[] = {1, 4, 64, 4};
    size = sizes[target];
    mem = MemoryAccess(target == 3 ? uint64(-2) : uint64(0x1000), size);
    mem.setSegmentRegister(ctx.getRegister(arch ? "x3" : "r3"));
    mem.setBaseRegister(ctx.getRegister(arch ? "x1" : "r1"));
    mem.setIndexRegister(ctx.getRegister(arch ? "x2" : "r2"));
    for (unsigned i = 0; i < size; ++i)
      ctx.setConcreteMemoryValue(mem.getAddress() + i, uint8(0x70 + i % 16), false);
    ctx.setConcreteRegisterValue(mem.getConstBaseRegister(), 0x1000, false);
    ctx.setConcreteRegisterValue(mem.getConstIndexRegister(), 4, false);
    inst.setAddress(0x400);
    inst.setDisassembly("memory allocation");
    out << '[' << std::boolalpha;
  }

  template<class... T> void row(const char* label, const T&... values) {
    if (!first) out << ',';
    first = false;
    out << '[' << quoted(label);
    ((out << ',' << values), ...);
    out << ']';
  }

  std::string physical() {
    std::ostringstream values;
    values << '[';
    for (unsigned i = 0; i < size; ++i) {
      if (i) values << ',';
      values << ctx.getConcreteMemoryValue(MemoryAccess(mem.getAddress() + i, 1), false);
    }
    values << ']';
    return values.str();
  }

  std::string owners() {
    std::ostringstream values;
    values << '[';
    for (unsigned i = 0; i < size; ++i) {
      if (i) values << ',';
      auto owner = ctx.getSymbolicMemory(mem.getAddress() + i);
      if (owner) values << owner->getId(); else values << -1;
    }
    values << ']';
    return values.str();
  }

  void snapshot(const char* label) {
    row(label, physical(), owners(), ids(ctx.getSymbolicExpressions()),
        inst.getReadRegisters().size(), inst.getStoreAccess().size(), inst.symbolicExpressions.size());
  }

  void expression(const char* label, const SharedSymbolicExpression& expr) {
    if (!expr) { row(label, -1); return; }
    auto root = expr->getAst();
    row(label, expr->getId(), unsigned(expr->getType()), expr->getOriginMemory().getAddress(),
        expr->getOriginMemory().getSize(), quoted(expr->getComment()), expr->getAddress(),
        quoted(expr->getDisassembly()), unsigned(root->getType()), root->getBitvectorSize(), root->evaluate(), root->isSymbolized());
    if (root->getType() == ast::STORE_NODE) {
      auto index = root->getChildren()[1];
      auto value = root->getChildren()[2];
      row("store-index", quoted(label), expr->getId(), index->getBitvectorSize(), index->evaluate(), index->isSymbolized(), value->getBitvectorSize(), value->evaluate());
    }
  }

  void nested(bool memory) {
    ++depth;
    auto ast = ctx.getAstContext();
    auto expr = memory ? ctx.createSymbolicMemoryExpression(inst, ast->bv(9, 8), MemoryAccess(0x3000, 1), "nested memory")
                       : ctx.createSymbolicVolatileExpression(inst, ast->bv(9, 8), "nested volatile");
    kept.push_back(expr);
    expression("nested", expr);
    --depth;
  }

  unsigned callbacks(const SharedAbstractNode& root) {
    // Until the selected root, this fixture returns every node unchanged.
    // Count the native simplifier's nonzero-width child worklist to mark roots.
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

  void install() {
    ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback(
      [this](Context&, const Register& reg) {
        row("read", depth, quoted(reg.getName()));
        snapshot("read-state");
        if (!depth && !fired && (mode == 9 || mode == 10 || mode == 11)) {
          fired = true;
          if (mode != 9) nested(false);
          if (mode != 10) throw std::runtime_error("memory allocation read failure");
        }
      }, &read_token));
    ctx.addCallback(SET_CONCRETE_MEMORY_VALUE, setConcreteMemoryValueCallback(
      [this](Context& owner, const MemoryAccess& memory, const uint512& value) {
        row("write", depth, memory.getAddress(), memory.getSize(), value);
        snapshot("write-state");
        if (depth || fired) return;
        if (mode == 12 || mode == 13 || mode == 14) {
          fired = true;
          if (mode == 12) throw std::runtime_error("memory allocation write failure");
          if (mode == 13) nested(false);
          if (mode == 14) { owner.setConcreteVariableValue(source, 1); row("mutated-source", input->evaluate()); }
        }
      }, &write_token));
    ctx.addCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(
      [this](Context& owner, const SharedAbstractNode& node) {
        bool trigger = false;
        if (!depth) {
          if (!remaining) {
            row("allocation", allocations, unsigned(node->getType()), node->getBitvectorSize(), node->evaluate());
            trigger = allocations++ == selected && !fired;
            remaining = callbacks(node) - 1;
          } else --remaining;
        }
        row("visit", ++visits, depth, unsigned(node->getType()), node->getBitvectorSize(), node->evaluate(), node->isSymbolized());
        snapshot("visit-state");
        if (!trigger || !(mode >= 1 && mode <= 8 || mode == 17 || mode == 19)) return node;
        fired = true;
        row("trigger", selected);
        if (mode == 1) { remaining = 0; return owner.getAstContext()->bv(2, node->getBitvectorSize() ? node->getBitvectorSize() : 8); }
        if (mode == 2) { remaining = 0; return owner.getAstContext()->bv(1, 1); }
        if (mode == 3) return SharedAbstractNode(nullptr);
        if (mode == 19) { remaining = 0; return owner.getAstContext()->array(8); }
        if (mode == 4 || mode == 5 || mode == 6) {
          nested(mode == 6);
          if (mode == 4) throw std::runtime_error("memory allocation symbolic failure");
        }
        if (mode == 7) {
          ++depth;
          auto dropped = owner.newSymbolicExpression(owner.getAstContext()->bv(9, 8), "dropped nested");
          expression("dropped", dropped);
          --depth;
        }
        if (mode == 8) { inst.setAddress(0x500); inst.setDisassembly("callback memory allocation"); }
        if (mode == 17) {
          owner.getSymbolicEngine()->concretizeMemory(mem, false);
          snapshot("removed-state");
        }
        return node;
      }, &sym_token));
  }

  void run(unsigned operation, unsigned optimized, unsigned prepopulate, unsigned stage, unsigned symbolic) {
    auto ast = ctx.getAstContext();
    ctx.setMode(modes::MEMORY_ARRAY, storage >= 2);
    ctx.setMode(modes::ALIGNED_MEMORY, storage == 1 || storage == 3);
    ctx.setMode(modes::SYMBOLIZE_STORE, mode == 16);
    uint512 value = 0;
    for (unsigned i = 0; i < size; ++i) value |= uint512(1 + i % 16) << (i * 8);
    unsigned width = size * 8 - (mode == 21 ? 1 : 0) + (mode == 22 || mode == 23 ? 8 : 0);
    if (mode == 23) value |= uint512(1) << (size * 8);
    if (mode == 21) value &= (uint512(1) << width) - 1;
    if (symbolic || mode == 14) {
      source = ctx.newSymbolicVariable(width, "source");
      input = ast->variable(source);
      ctx.setConcreteVariableValue(source, value);
    } else input = ast->bv(value, width);
    if (mode == 18 && size > 1) input = ast->zx(size * 8 - 8, ast->bv(7, 8));
    if (mode == 16) {
      address_variable = ctx.newSymbolicVariable(ctx.getGprBitSize(), "address");
      auto lea = ast->variable(address_variable);
      ctx.setConcreteVariableValue(address_variable, mem.getAddress());
      mem.setLeaAst(lea);
    }
    if (prepopulate) kept.push_back(ctx.createSymbolicMemoryExpression(inst, ast->bv(0x11, size * 8), mem, "prior"));
    if (mode == 20) mem.setLeaAst(ast->bv(0x1000, 8));
    ctx.setMode(modes::AST_OPTIMIZATIONS, optimized != 0);
    ctx.setMode(modes::ONLY_ON_SYMBOLIZED, mode == 15);
    const unsigned prefix = (storage == 1 || storage >= 2 && !prepopulate) ? 1 : 0;
    selected = stage == 0 ? 0 : stage == 1 ? prefix : stage == 2 ? prefix + size / 2
                       : stage == 3 ? prefix + size - 1 : prefix + size;
    row("request", mem.getAddress(), size, input->evaluate(), input->getBitvectorSize(), input->isSymbolized(), selected);
    install();
    snapshot("before");
    try {
      result = operation ? ctx.createSymbolicExpression(inst, input, OperandWrapper(mem), "outer memory")
                         : ctx.createSymbolicMemoryExpression(inst, input, mem, "outer memory");
      expression("result", result);
    } catch (const std::exception& error) { row("error", quoted(error.what())); }
    snapshot("after");
    for (unsigned i = 0; i < size; ++i) {
      row("cell-address", i, mem.getAddress() + i);
      expression("cell", ctx.getSymbolicMemory(mem.getAddress() + i));
    }
    for (const auto& expr : inst.symbolicExpressions) expression("attached", expr);
    for (const auto& item : inst.getReadRegisters())
      row("read-effect", quoted(item.first.getName()), item.second->evaluate(), item.second->getBitvectorSize());
    auto native_stores = inst.getStoreAccess();
    std::vector<std::pair<MemoryAccess, SharedAbstractNode>> stores(native_stores.begin(), native_stores.end());
    // ADR-029 normalizes only equivalent-key pointer ties by original-node identity.
    std::stable_sort(stores.begin(), stores.end(), [this](const auto& left, const auto& right) {
      if (left.first < right.first) return true;
      if (right.first < left.first) return false;
      return (left.second == input) < (right.second == input);
    });
    for (const auto& item : stores)
      row("store-effect", item.first.getAddress(), item.first.getSize(), item.second == input, item.second->evaluate());
    if (mode == 9 || mode == 11) {
      auto reg = mem.getConstBaseRegister();
      row("retry-read", ctx.getConcreteRegisterValue(reg));
    }
    if (mode == 12) {
      ctx.setConcreteMemoryValue(MemoryAccess(mem.getAddress(), 1), 3);
      row("retry-write", ctx.getConcreteMemoryValue(MemoryAccess(mem.getAddress(), 1), false));
    }
    ctx.removeCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(nullptr, &sym_token));
    auto probe = ctx.newSymbolicExpression(ast->bv(0, 8), "next ID probe");
    row("next-id", probe->getId());
  }
};
}

extern "C" __declspec(dllexport) const char* observe_memory_allocation(
    unsigned arch, unsigned operation, unsigned target, unsigned storage, unsigned mode,
    unsigned optimized, unsigned prepopulate, unsigned stage, unsigned symbolic) {
  static thread_local std::string result;
  try {
    Fixture fixture(arch, target, storage, mode);
    fixture.run(operation, optimized, prepopulate, stage, symbolic);
    fixture.out << ']';
    result = fixture.out.str();
  } catch (const std::exception& error) {
    result = "[[\"fixture-error\"," + quoted(error.what()) + "]]";
  }
  return result.c_str();
}
