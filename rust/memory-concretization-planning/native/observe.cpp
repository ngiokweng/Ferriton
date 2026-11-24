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

// Copying a public engine snapshot exposes protected observation data without
// modifying the Context engine. Every snapshot dies before callback execution resumes.
struct Probe : engines::symbolic::SymbolicEngine {
  Probe(const engines::symbolic::SymbolicEngine& other) : SymbolicEngine(other) {}
  SharedSymbolicExpression array() const { return memoryArray; }
  usize next() const { return uniqueSymExprId; }
  std::string aligned() const {
    std::ostringstream out;
    out << '[';
    bool first = true;
    for (const auto& item : alignedBitvectorMemory) {
      if (!first) out << ',';
      first = false;
      out << '[' << item.first.first << ',' << item.first.second << ',' << item.second->getId() << ']';
    }
    out << ']';
    return out.str();
  }
};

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
  MemoryAccess memory;
  unsigned mode, size, storage, selected = 0, allocations = 0, remaining = 0, depth = 0, reads = 0, writes = 0;
  bool first = true, fired = false;
  int sym_token = 0, read_token = 0, write_token = 0, register_token = 0;
  std::vector<SharedSymbolicExpression> kept;
  std::ostringstream out;

  Fixture(unsigned arch, unsigned target, unsigned storage, unsigned mode)
      : ctx(arch ? ARCH_AARCH64 : ARCH_ARM32), mode(mode), storage(storage) {
    const unsigned sizes[] = {1, 4, 64, 4, 0};
    size = sizes[target];
    memory = MemoryAccess(target == 3 ? uint64(-2) : 0x1000, size ? size : 1);
    for (unsigned i = 0; i < size; ++i)
      ctx.setConcreteMemoryValue(memory.getAddress() + i, uint8(0x20 + i % 16), false);
    ctx.setConcreteMemoryValue(uint64(0x3000), uint8(0xe1), false);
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
      values << unsigned(ctx.getConcreteMemoryValue(memory.getAddress() + i, false));
    }
    values << ']';
    return values.str();
  }

  std::string owners() {
    std::ostringstream values;
    values << '[';
    for (unsigned i = 0; i < size; ++i) {
      if (i) values << ',';
      auto expression = ctx.getSymbolicMemory(memory.getAddress() + i);
      if (expression) values << expression->getId(); else values << -1;
    }
    values << ']';
    return values.str();
  }

  void snapshot(const char* label) {
    std::vector<uint64> keys;
    for (const auto& item : ctx.getSymbolicExpressions()) keys.push_back(item.first);
    std::sort(keys.begin(), keys.end());
    std::ostringstream ids;
    ids << '[';
    for (unsigned i = 0; i < keys.size(); ++i) { if (i) ids << ','; ids << keys[i]; }
    ids << ']';
    Probe probe(*ctx.getSymbolicEngine());
    auto array = probe.array();
    row(label, physical(), owners(), ids.str(), probe.next(), array ? static_cast<long long>(array->getId()) : -1LL, probe.aligned());
  }

  unsigned callbacks(const SharedAbstractNode& root) {
    unsigned count = 0;
    std::vector<SharedAbstractNode> pending{root};
    while (!pending.empty()) {
      auto node = pending.back(); pending.pop_back(); ++count;
      for (const auto& child : node->getChildren())
        if (child->getBitvectorSize()) pending.push_back(child);
    }
    return count;
  }

  void nested(bool concretize, bool retain) {
    ++depth;
    if (concretize) {
      ctx.concretizeMemory(uint64(0x3000));
      row("nested-concretized");
    } else {
      auto expression = ctx.newSymbolicExpression(ctx.getAstContext()->bv(9, 8), "nested");
      row("nested", expression->getId(), retain);
      if (retain) kept.push_back(expression);
    }
    --depth;
  }

  void install() {
    ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback(
      [this](Context&, const Register& reg) {
        row("register-read", quoted(reg.getName()));
        if (mode == 18) throw std::runtime_error("concretization LEA failure");
      }, &register_token));
    ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback(
      [this](Context& owner, const MemoryAccess& mem) {
        row("read", depth, mem.getAddress(), mem.getSize(), reads++);
        snapshot("read-state");
        if (depth || fired || reads - 1 != selected) return;
        if (mode >= 9 && mode <= 11 || mode == 15 || mode == 17 || mode == 18) {
          fired = true;
          if (mode == 9) throw std::runtime_error("concretization read failure");
          if (mode == 10) {
            // The native address overload ignores edits to this temporary operand.
            auto& mutable_mem = const_cast<MemoryAccess&>(mem);
            mutable_mem.setAddress(0x3000);
            mutable_mem.setBits(15, 0);
            row("mutated-read", mem.getAddress(), mem.getSize());
          }
          if (mode == 11) nested(true, false);
          if (mode == 15) owner.getCpuInstance()->setConcreteMemoryValue(memory.getAddress() + size - 1, uint8(0xd2), false);
          if (mode == 17 || mode == 18) {
            auto& mutable_mem = const_cast<MemoryAccess&>(mem);
            mutable_mem.setLeaAst(owner.getAstContext()->bv(0, owner.getGprBitSize()));
            mutable_mem.setBaseRegister(owner.getRegister(owner.getArchitecture() == ARCH_ARM32 ? "r1" : "x1"));
            mutable_mem.setDisplacement(Immediate(0x3000, owner.getGprSize()));
          }
        }
      }, &read_token));
    ctx.addCallback(SET_CONCRETE_MEMORY_VALUE, setConcreteMemoryValueCallback(
      [this](Context& owner, const MemoryAccess& mem, const uint512& value) {
        row("write", depth, mem.getAddress(), mem.getSize(), value, writes++);
        snapshot("write-state");
        if (depth || fired || writes - 1 != selected) return;
        if (mode == 12 || mode == 13) {
          fired = true;
          if (mode == 12) throw std::runtime_error("concretization write failure");
          nested(false, true);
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
        row("visit", depth, unsigned(node->getType()), node->getBitvectorSize(), node->evaluate());
        snapshot("visit-state");
        if (!trigger || mode == 0 || mode >= 9 && mode != 14 && mode != 19) return node;
        fired = true;
        if (mode == 1) { remaining = 0; return owner.getAstContext()->bv(2, 8); }
        if (mode == 2) { remaining = 0; return owner.getAstContext()->array(8); }
        if (mode == 3) return SharedAbstractNode(nullptr);
        if (mode == 4) throw std::runtime_error("concretization symbolic failure");
        if (mode == 5 || mode == 6) nested(false, mode == 5);
        if (mode == 7) nested(true, false);
        if (mode == 19) { nested(true, false); throw std::runtime_error("concretization nested failure"); }
        if (mode == 8) { owner.concretizeAllMemory(); row("cleared"); snapshot("cleared-state"); }
        if (mode == 14) {
          remaining = 0;
          return owner.getAstContext()->zx(8, owner.getAstContext()->bv(3, 8));
        }
        return node;
      }, &sym_token));
  }

  void run(unsigned operation, unsigned optimized, unsigned prepopulate, unsigned stage, unsigned enabled) {
    auto ast = ctx.getAstContext();
    ctx.setMode(modes::MEMORY_ARRAY, storage >= 2);
    ctx.setMode(modes::ALIGNED_MEMORY, storage == 1 || storage == 3);
    if (prepopulate && size) {
      uint512 value = 0;
      for (unsigned i = 0; i < size; ++i) value |= uint512(0x20 + i % 16) << (8 * i);
      auto seed = ctx.newSymbolicExpression(ast->bv(value, size * 8), "seed");
      kept.push_back(seed);
      ctx.assignSymbolicExpressionToMemory(seed, memory);
    }
    ctx.setMode(modes::AST_OPTIMIZATIONS, optimized != 0);
    ctx.setMode(modes::ONLY_ON_SYMBOLIZED, mode == 16);
    selected = stage == 0 ? 0 : stage == 1 ? (storage >= 2 && !prepopulate ? 1 : 0) : size / 2;
    row("request", memory.getAddress(), size, selected, enabled);
    snapshot("before");
    install();
    try {
      if (operation == 0) ctx.concretizeMemory(memory.getAddress());
      if (operation == 1) ctx.concretizeMemory(memory);
      if (operation == 2) ctx.setConcreteMemoryValue(memory.getAddress(), uint8(0x41), enabled != 0);
      if (operation == 3) {
        uint512 value = 0;
        for (unsigned i = 0; i < size; ++i) value |= uint512(0x41 + i % 16) << (8 * i);
        ctx.setConcreteMemoryValue(memory, value, enabled != 0);
      }
      if (operation == 4 || operation == 5) {
        std::vector<uint8> bytes;
        for (unsigned i = 0; i < size; ++i) bytes.push_back(uint8(0x41 + i % 16));
        if (operation == 4) ctx.setConcreteMemoryAreaValue(memory.getAddress(), bytes, enabled != 0);
        else ctx.setConcreteMemoryAreaValue(memory.getAddress(), bytes.data(), bytes.size(), enabled != 0);
      }
      row("ok");
    } catch (const std::exception& error) { row("error", quoted(error.what())); }
    snapshot("after");
    if (mode == 9 || mode == 12 || mode == 18) {
      try {
        if (mode == 9 || mode == 18) row("retry-read", unsigned(ctx.getConcreteMemoryValue(memory.getAddress())));
        else { ctx.setConcreteMemoryValue(memory.getAddress(), uint8(7)); row("retry-write"); }
      } catch (const std::exception& error) { row("retry-error", quoted(error.what())); }
      snapshot("retry-state");
    }
    ctx.removeCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(nullptr, &sym_token));
    Probe probe(*ctx.getSymbolicEngine());
    row("next-id", probe.next());
    auto array = probe.array();
    if (array) {
      auto node = array->getAst();
      row("array", array->getId(), unsigned(node->getType()), node->getBitvectorSize(),
          quoted(array->getComment()), array->getOriginMemory().getAddress(), array->getOriginMemory().getSize());
      if (node->isArray()) {
        for (unsigned i = 0; i < size; ++i) {
          try { row("select", i, ast->select(ast->reference(array), memory.getAddress() + i)->evaluate()); }
          catch (const std::exception& error) { row("select-error", i, quoted(error.what())); }
        }
      }
    }
  }
};
}

extern "C" __declspec(dllexport) const char* observe_memory_concretization(
    unsigned arch, unsigned operation, unsigned target, unsigned storage, unsigned mode,
    unsigned optimized, unsigned prepopulate, unsigned stage, unsigned enabled) {
  static thread_local std::string result;
  try {
    Fixture fixture(arch, target, storage, mode);
    fixture.run(operation, optimized, prepopulate, stage, enabled);
    fixture.out << ']';
    result = fixture.out.str();
  } catch (const std::exception& error) {
    result = "[[\"fixture-error\"," + quoted(error.what()) + "]]";
  }
  return result.c_str();
}
