// Native characterization only; this DLL is never a production dependency.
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
  std::vector<uint64> keys;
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
  uint64 address;
  usize size, selected;
  unsigned mode, current = 0, depth = 0, reads = 0, writes = 0, visits = 0;
  bool first = true, fired = false;
  int read_token = 0, write_token = 0, symbolic_token = 0;
  std::vector<SharedSymbolicVariable> kept;
  std::ostringstream out;

  Fixture(unsigned arch, unsigned length, unsigned action, unsigned position, unsigned wrapping)
      : ctx(arch ? ARCH_AARCH64 : ARCH_ARM32), mode(action) {
    const usize sizes[] = {0, 1, 3, 8, 65};
    size = sizes[length];
    selected = position == 0 ? 0 : position == 1 ? size / 2 : size ? size - 1 : 0;
    address = wrapping ? uint64(-2) : uint64(0x1000);
    for (usize i = 0; i < 66; ++i) {
      ctx.setConcreteMemoryValue(address + i, uint8(0x30 + i % 16), false);
      ctx.setConcreteMemoryValue(0x4000 + i, uint8(0x70 + i % 16), false);
    }
    out << '[' << std::boolalpha;
  }

  template<class... T> void row(const char* label, const T&... values) {
    if (!first) out << ',';
    first = false;
    out << '[' << quoted(label);
    ((out << ',' << values), ...);
    out << ']';
  }

  std::string concrete() {
    std::ostringstream values;
    values << '[';
    for (usize i = 0; i < size; ++i) {
      if (i) values << ',';
      values << ctx.getConcreteMemoryValue(MemoryAccess(address + i, 1), false);
    }
    values << ']';
    return values.str();
  }

  void snapshot(const char* label) {
    row(label, concrete(), ids(ctx.getSymbolicExpressions()), ids(ctx.getSymbolicVariables()),
        ids(ctx.getSymbolicMemory()));
  }

  void variables(const char* label) {
    auto values = ctx.getSymbolicVariables();
    std::vector<usize> keys;
    for (const auto& item : values) keys.push_back(item.first);
    std::sort(keys.begin(), keys.end());
    for (auto key : keys) {
      auto var = values.at(key);
      std::string value;
      try {
        std::ostringstream number;
        number << ctx.getConcreteVariableValue(var);
        value = number.str();
      } catch (const std::exception& error) {
        value = quoted(std::string("error: ") + error.what());
      }
      row(label, key, unsigned(var->getType()), var->getOrigin(), var->getSize(), quoted(var->getAlias()), value);
    }
  }

  bool trigger() {
    if (depth || fired || current != selected) return false;
    fired = true;
    return true;
  }

  void nested() {
    ++depth;
    ctx.symbolizeMemory(uint64(0x8000), usize(2));
    --depth;
  }

  void install() {
    ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback(
      [this](Context&, const MemoryAccess& mem) {
        if (!depth) current = unsigned(mem.getAddress() - address);
        row("read", ++reads, depth, mem.getAddress(), mem.getSize());
        snapshot("read-state");
        if ((mode == 1 || mode == 7 || mode == 10 || mode == 11) && trigger()) {
          if (mode == 1) throw std::runtime_error("area read failure");
          if (mode == 7) nested();
          if (mode == 10 || mode == 11) {
            // Native passes a const reference to a mutable temporary; changes are observable.
            auto& changed = const_cast<MemoryAccess&>(mem);
            changed = MemoryAccess(0x4000, mode == 11 ? 2 : 1);
            row("retarget", changed.getAddress(), changed.getSize());
          }
        }
      }, &read_token));
    ctx.addCallback(SET_CONCRETE_MEMORY_VALUE, setConcreteMemoryValueCallback(
      [this](Context& owner, const MemoryAccess& mem, const uint512& value) {
        row("write", ++writes, depth, mem.getAddress(), mem.getSize(), value);
        snapshot("write-state");
        variables("write-variable");
        if ((mode == 2 || mode == 8 || mode == 12) && trigger()) {
          if (mode == 2) throw std::runtime_error("area write failure");
          if (mode == 8) nested();
          if (mode == 12) {
            auto vars = owner.getSymbolicVariables();
            usize id = 0;
            for (const auto& item : vars) id = std::max(id, item.first);
            kept.push_back(vars.at(id));
            owner.setConcreteVariableValue(kept.back(), 1);
            row("mutated", id);
          }
        }
      }, &write_token));
    ctx.addCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(
      [this](Context& owner, const SharedAbstractNode& node) {
        row("visit", ++visits, depth, current, unsigned(node->getType()), node->getBitvectorSize(), node->evaluate());
        if ((mode >= 3 && mode <= 6 || mode == 9) && trigger()) {
          if (mode == 3) throw std::runtime_error("area symbolic failure");
          if (mode == 4) return owner.getAstContext()->bv(2, node->isArray() ? 8 : node->getBitvectorSize());
          if (mode == 5) return owner.getAstContext()->bv(1, 1);
          if (mode == 6) return SharedAbstractNode(nullptr);
          if (mode == 9) nested();
        }
        return node;
      }, &symbolic_token));
  }

  void run(unsigned storage, unsigned optimized, unsigned prepopulate) {
    ctx.setMode(modes::ALIGNED_MEMORY, storage == 1 || storage == 3);
    ctx.setMode(modes::MEMORY_ARRAY, storage >= 2);
    ctx.setMode(modes::AST_OPTIMIZATIONS, optimized != 0);
    for (usize i = 0; prepopulate && i < size; ++i)
      ctx.symbolizeMemory(MemoryAccess(address + i, 1), "prior");
    install();
    row("target", address, size, selected);
    snapshot("before");
    try {
      ctx.symbolizeMemory(address, size);
      row("success");
    } catch (const std::exception& error) {
      row("error", quoted(error.what()));
    }
    row("counts", reads, writes, visits);
    snapshot("after");
    variables("live-variable");
    auto owners = ctx.getSymbolicMemory();
    std::vector<uint64> addresses;
    for (const auto& item : owners) addresses.push_back(item.first);
    std::sort(addresses.begin(), addresses.end());
    for (auto at : addresses) {
      auto expr = owners.at(at);
      auto root = expr->getAst();
      row("owner", at, expr->getId(), unsigned(expr->getType()), unsigned(root->getType()),
          root->getBitvectorSize(), root->evaluate(), root->isSymbolized(),
          expr->getOriginMemory().getAddress(), expr->getOriginMemory().getSize(), quoted(expr->getComment()));
    }
    owners.clear();
    ctx.removeCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(nullptr, &symbolic_token));
    // Probe the range's counters before high-level retries can allocate array state.
    auto expr = ctx.newSymbolicExpression(ctx.getAstContext()->bv(0, 8));
    auto var = ctx.newSymbolicVariable(8);
    row("next-ids", expr->getId(), var->getId());
    expr.reset();
    var.reset();
    if (mode == 1 && fired) {
      unsigned before = reads;
      auto value = ctx.getConcreteMemoryValue(MemoryAccess(address, 1));
      row("retry-read", reads - before, value);
    }
    if (mode == 2 && fired) {
      unsigned before = writes;
      ctx.setConcreteMemoryValue(MemoryAccess(address, 1), 3);
      row("retry-write", writes - before, ctx.getConcreteMemoryValue(MemoryAccess(address, 1), false));
    }
    ctx.removeCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback(nullptr, &read_token));
    ctx.removeCallback(SET_CONCRETE_MEMORY_VALUE, setConcreteMemoryValueCallback(nullptr, &write_token));
    kept.clear();
    variables("released-variable");
  }
};
}

extern "C" __declspec(dllexport) const char* observe_memory_area_symbolization(
    unsigned arch, unsigned length, unsigned mode, unsigned storage, unsigned optimized,
    unsigned prepopulate, unsigned position, unsigned wrapping) {
  static thread_local std::string result;
  try {
    if (arch == 2) {
      Context ctx;
      try {
        ctx.symbolizeMemory(uint64(0x1000), usize(length ? 1 : 0));
        result = "[[\"success\"]]";
      } catch (const std::exception& error) {
        result = "[[\"error\"," + quoted(error.what()) + "]]";
      }
    } else {
      Fixture fixture(arch, length, mode, position, wrapping);
      fixture.run(storage, optimized, prepopulate);
      fixture.out << ']';
      result = fixture.out.str();
    }
  } catch (const std::exception& error) {
    result = "[[\"fixture-error\"," + quoted(error.what()) + "]]";
  }
  return result.c_str();
}
