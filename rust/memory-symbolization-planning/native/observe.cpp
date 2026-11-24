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
  MemoryAccess memory;
  uint64 original;
  uint32 size;
  unsigned mode, depth = 0, reads = 0, writes = 0, visits = 0;
  bool first = true, read_fired = false, write_fired = false, symbolic_fired = false;
  int read_token = 0, write_token = 0, symbolic_token = 0;
  SharedSymbolicVariable result;
  std::vector<SharedSymbolicVariable> kept_variables;
  std::vector<SharedSymbolicExpression> kept_expressions;
  std::ostringstream out;

  Fixture(unsigned arch, unsigned target, unsigned mode, unsigned address)
      : ctx(arch ? ARCH_AARCH64 : ARCH_ARM32), mode(mode) {
    const uint32 sizes[] = {1, 2, 4, 64};
    size = sizes[target];
    original = address ? uint64(-2) : uint64(0x1000);
    memory = MemoryAccess(original, size);
    // Distinct source bytes expose reads redirected by callbacks without random inputs.
    for (uint32 i = 0; i < 64; ++i) {
      ctx.setConcreteMemoryValue(original + i, uint8(0x30 + i % 16), false);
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

  void variable(const char* label, const SharedSymbolicVariable& var) {
    std::string value;
    try {
      std::ostringstream number;
      number << ctx.getConcreteVariableValue(var);
      value = number.str();
    } catch (const std::exception& error) {
      value = quoted(std::string("error: ") + error.what());
    }
    row(label, var->getId(), unsigned(var->getType()), var->getOrigin(), var->getSize(),
        quoted(var->getAlias()), value);
  }

  void variables(const char* label) {
    auto values = ctx.getSymbolicVariables();
    std::vector<usize> keys;
    for (const auto& item : values) keys.push_back(item.first);
    std::sort(keys.begin(), keys.end());
    for (auto key : keys) variable(label, values.at(key));
  }

  void snapshot(const char* label) {
    row(label, ctx.getConcreteMemoryValue(MemoryAccess(original, size), false),
        ids(ctx.getSymbolicExpressions()), ids(ctx.getSymbolicVariables()),
        ids(ctx.getSymbolicMemory()));
  }

  void nested(const char* label) {
    ++depth;
    auto var = ctx.symbolizeMemory(MemoryAccess(original, size), "nested");
    kept_variables.push_back(var);
    variable(label, var);
    --depth;
  }

  void install() {
    ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback(
      [this](Context&, const MemoryAccess& mem) {
        row("read", ++reads, depth, mem.getAddress(), mem.getSize());
        snapshot("read-state");
        variables("read-variable");
        if (depth || read_fired) return;
        read_fired = true;
        if (mode == 7) throw std::runtime_error("memory symbolization read failure");
        if (mode == 8 || mode == 9) {
          nested("read-nested");
          if (mode == 9) throw std::runtime_error("memory symbolization read failure");
        }
        if (mode == 14 || mode == 15 || mode == 16) {
          // The actual argument is mutable. Observe the native callback's public retargeting.
          auto& changed = const_cast<MemoryAccess&>(mem);
          changed = MemoryAccess(0x4000, mode == 15 ? 1 : mode == 16 ? 64 : size);
          row("read-changed", changed.getAddress(), changed.getSize());
        }
      }, &read_token));
    ctx.addCallback(SET_CONCRETE_MEMORY_VALUE, setConcreteMemoryValueCallback(
      [this](Context& owner, const MemoryAccess& mem, const uint512& value) {
        row("write", ++writes, depth, mem.getAddress(), mem.getSize(), value);
        snapshot("write-state");
        variables("write-variable");
        if (depth || write_fired) return;
        write_fired = true;
        if (mode == 10) throw std::runtime_error("memory symbolization write failure");
        if (mode == 11 || mode == 12) {
          nested("write-nested");
          if (mode == 12) throw std::runtime_error("memory symbolization write failure");
        }
        if (mode == 13) {
          auto vars = owner.getSymbolicVariables();
          usize id = 0;
          for (const auto& item : vars) id = std::max(id, item.first);
          owner.setConcreteVariableValue(vars.at(id), 1);
          variable("variable-mutated", vars.at(id));
        }
      }, &write_token));
    ctx.addCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(
      [this](Context& owner, const SharedAbstractNode& node) {
        row("visit", depth, unsigned(node->getType()), node->getBitvectorSize(), node->evaluate());
        snapshot("visit-state");
        variables("visit-variable");
        if (depth) return node;
        ++visits;
        if (mode == 17 && visits == 4) throw std::runtime_error("memory symbolization late failure");
        if (symbolic_fired) return node;
        symbolic_fired = true;
        if (mode == 1) return owner.getAstContext()->bv(2, node->isArray() ? 8 : node->getBitvectorSize());
        if (mode == 5) return owner.getAstContext()->bv(1, 1);
        if (mode == 6) return SharedAbstractNode(nullptr);
        if (mode == 3) nested("symbolic-nested");
        if (mode == 2 || mode == 4) {
          ++depth;
          auto expr = owner.newSymbolicExpression(owner.getAstContext()->bv(5, 8), "nested volatile");
          kept_expressions.push_back(expr);
          row("nested-expression", expr->getId());
          --depth;
          if (mode == 4) throw std::runtime_error("memory symbolization symbolic failure");
        }
        return node;
      }, &symbolic_token));
  }

  void project(const char* label, MemoryAccess mem) {
    try {
      auto root = ctx.getMemoryAst(mem);
      row(label, root->getBitvectorSize(), root->evaluate(), root->isSymbolized(), unsigned(root->getType()));
    } catch (const std::exception& error) {
      row(label, quoted(error.what()));
    }
  }

  void run(unsigned storage, unsigned optimized, unsigned prepopulate) {
    ctx.setMode(modes::ALIGNED_MEMORY, storage == 1 || storage == 3);
    ctx.setMode(modes::MEMORY_ARRAY, storage >= 2);
    ctx.setMode(modes::AST_OPTIMIZATIONS, optimized != 0);
    if (prepopulate) ctx.symbolizeMemory(memory, "prior");
    install();
    row("target", original, size);
    snapshot("before");
    try {
      result = ctx.symbolizeMemory(memory, "outer \xE9\x9B\xAA");
      variable("result", result);
    } catch (const std::exception& error) {
      row("error", quoted(error.what()));
    }
    row("live-memory", memory.getAddress(), memory.getSize());
    snapshot("after");
    auto owners = ctx.getSymbolicMemory();
    std::vector<uint64> addresses;
    for (const auto& item : owners) addresses.push_back(item.first);
    std::sort(addresses.begin(), addresses.end());
    for (auto address : addresses) {
      auto expr = owners.at(address);
      auto root = expr->getAst();
      row("owner", address, expr->getId(), unsigned(expr->getType()), unsigned(root->getType()),
          root->getBitvectorSize(), root->evaluate(), root->isSymbolized(),
          expr->getOriginMemory().getAddress(), expr->getOriginMemory().getSize(), quoted(expr->getComment()));
    }
    owners.clear();
    variables("live-variable");
    result.reset();
    snapshot("released");
    ctx.removeCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(nullptr, &symbolic_token));
    // A throwing concrete callback leaves its kind suppressed for this retry.
    if (mode == 7 || mode == 9)
      row("retry-read", ctx.getConcreteMemoryValue(MemoryAccess(original, size)));
    if (mode == 10 || mode == 12) {
      ctx.setConcreteMemoryValue(MemoryAccess(original, size), 3);
      row("retry-write", ctx.getConcreteMemoryValue(MemoryAccess(original, size), false));
    }
    ctx.removeCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback(nullptr, &read_token));
    ctx.removeCallback(SET_CONCRETE_MEMORY_VALUE, setConcreteMemoryValueCallback(nullptr, &write_token));
    auto probe = ctx.newSymbolicExpression(ctx.getAstContext()->bv(0, 8));
    auto var = ctx.newSymbolicVariable(8, "next variable");
    row("next-ids", probe->getId(), var->getId());
    probe.reset();
    var.reset();
    project("project-old", MemoryAccess(original, size));
    project("project-live", memory);
  }
};
}

extern "C" __declspec(dllexport) const char* observe_memory_symbolization(
    unsigned arch, unsigned target, unsigned mode, unsigned storage,
    unsigned optimized, unsigned prepopulate, unsigned address) {
  static thread_local std::string result;
  try {
    Fixture fixture(arch, target, mode, address);
    fixture.run(storage, optimized, prepopulate);
    fixture.out << ']';
    result = fixture.out.str();
  } catch (const std::exception& error) {
    result = "[[\"fixture-error\"," + quoted(error.what()) + "]]";
  }
  return result.c_str();
}
