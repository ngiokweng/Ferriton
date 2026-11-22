#include <algorithm>
#include <iomanip>
#include <memory>
#include <sstream>
#include <stdexcept>
#include <string>
#include <vector>

#include <triton/architecture.hpp>
#include <triton/astContext.hpp>
#include <triton/symbolicEngine.hpp>

namespace {
using namespace triton;
using namespace triton::engines::symbolic;

std::string decimal(const uint512& value) {
  std::ostringstream out;
  out << value;
  return out.str();
}

struct Probe : SymbolicEngine {
  using SymbolicEngine::SymbolicEngine;
  const SharedSymbolicExpression& array() const { return memoryArray; }
  void counters(std::ostream& out) const { out << '[' << uniqueSymExprId << ',' << uniqueSymVarId << ']'; }

  void raw(std::ostream& out) const {
    out << "\"next\":[" << uniqueSymExprId << ',' << uniqueSymVarId << ']';
    const auto weak_map = [&out](const char* name, const auto& entries) {
      std::vector<usize> ids;
      for (const auto& entry : entries) ids.push_back(entry.first);
      std::sort(ids.begin(), ids.end());
      out << ',' << std::quoted(name) << ":[";
      bool first = true;
      for (auto id : ids) {
        if (!first) out << ',';
        first = false;
        out << '[' << id << ',' << (entries.at(id).expired() ? "false" : "true") << ']';
      }
      out << ']';
    };
    weak_map("expressions", symbolicExpressions);
    weak_map("variables", symbolicVariables);
    std::vector<uint64> addresses;
    for (const auto& entry : memoryBitvector) addresses.push_back(entry.first);
    std::sort(addresses.begin(), addresses.end());
    out << ",\"bytes\":[";
    bool first = true;
    for (auto address : addresses) {
      if (!first) out << ',';
      first = false;
      auto expression = memoryBitvector.at(address);
      auto node = expression->getAst();
      out << '[' << address << ',' << expression->getId() << ','
          << static_cast<unsigned>(node->getType()) << ',' << node->getBitvectorSize()
          << ',' << std::quoted(decimal(node->evaluate())) << ','
          << (node->isSymbolized() ? "true" : "false") << ','
          << expression->getOriginMemory().getAddress() << ','
          << expression->getOriginMemory().getSize() << ','
          << std::quoted(expression->getComment()) << ']';
    }
    out << "],\"aligned\":[";
    first = true;
    for (const auto& entry : alignedBitvectorMemory) {
      if (!first) out << ',';
      first = false;
      out << '[' << entry.first.first << ',' << entry.first.second << ','
          << entry.second->getId() << ']';
    }
    out << "],\"array\":";
    if (memoryArray) out << memoryArray->getId();
    else out << "null";
    out << ",\"variable_metadata\":[";
    std::vector<usize> ids;
    for (const auto& entry : symbolicVariables) ids.push_back(entry.first);
    std::sort(ids.begin(), ids.end());
    first = true;
    for (auto id : ids) {
      auto variable = symbolicVariables.at(id).lock();
      if (!variable) continue;
      if (!first) out << ',';
      first = false;
      out << '[' << id << ',' << variable->getOrigin() << ',' << variable->getSize()
          << ',' << std::quoted(variable->getAlias()) << ','
          << std::quoted(decimal(getConcreteVariableValue(variable))) << ']';
    }
    out << ']';
  }
};

struct Owner {
  arch::Architecture cpu;
  modes::SharedModes settings = std::make_shared<modes::Modes>();
  ast::SharedAstContext ast = std::make_shared<ast::AstContext>(settings);
  std::unique_ptr<Probe> engine;
  Owner(unsigned architecture, unsigned mode) {
    cpu.setArchitecture(architecture == 0 ? arch::ARCH_ARM32 : arch::ARCH_AARCH64);
    settings->setMode(modes::ALIGNED_MEMORY, mode == 1 || mode == 3);
    settings->setMode(modes::MEMORY_ARRAY, mode >= 2);
    if (mode == 4) {
      settings->setMode(modes::AST_OPTIMIZATIONS, true);
      settings->setMode(modes::ONLY_ON_SYMBOLIZED, true);
      settings->setMode(modes::SYMBOLIZE_LOAD, true);
    }
    engine = std::make_unique<Probe>(&cpu, settings, ast);
  }
  void seed(uint64 base, usize size) {
    cpu.setConcreteMemoryValue(base - 1, 0xa5);
    for (usize i = 0; i < size; ++i) cpu.setConcreteMemoryValue(base + i, (i * 37 + 17) & 255);
    cpu.setConcreteMemoryValue(base + size, 0x5a);
  }
};

struct Output {
  std::ostringstream out;
  bool first = true;
  Output() { out << std::boolalpha << '['; }
  void row(const char* step) {
    if (!first) out << ',';
    first = false;
    out << "{\"step\":" << std::quoted(step);
  }
  template<class Action> void action(const char* step, Action action) {
    row(step);
    try {
      action();
      out << ",\"error\":null";
    } catch (const std::exception& error) {
      out << ",\"error\":" << std::quoted(error.what());
    }
    out << '}';
  }
  void node(const ast::SharedAbstractNode& node) {
    out << '[' << static_cast<unsigned>(node->getType()) << ',' << node->getBitvectorSize()
        << ',' << std::quoted(decimal(node->evaluate())) << ',' << node->isSymbolized() << ']';
  }
  void saved(const char* step, const ast::SharedAbstractNode& root) {
    row(step);
    out << ",\"node\":";
    node(root);
    out << '}';
  }
  void state(const char* step, Owner& owner, uint64 base, usize size) {
    row(step);
    auto& engine = *owner.engine;
    out << ',';
    engine.raw(out);
    out << ",\"symbolized\":" << engine.isMemorySymbolized(base, static_cast<uint32>(size))
        << ",\"zero_symbolized\":" << engine.isMemorySymbolized(base, 0)
        << ",\"before_symbolized\":" << engine.isMemorySymbolized(base - 1, 1)
        << ",\"after_symbolized\":" << engine.isMemorySymbolized(base + size, 1)
        << ",\"concrete\":[";
    for (usize i = 0; i < size; ++i) {
      if (i) out << ',';
      out << static_cast<unsigned>(owner.cpu.getConcreteMemoryValue(base + i));
    }
    out << "],\"values\":[";
    try {
      auto values = engine.getSymbolicMemoryAreaValue(base, size);
      for (usize i = 0; i < values.size(); ++i) {
        if (i) out << ',';
        out << static_cast<unsigned>(values[i]);
      }
      out << "],\"read_error\":null";
    } catch (const std::exception& error) {
      out << "],\"read_error\":" << std::quoted(error.what());
    }
    out << ",\"after_read_next\":";
    engine.counters(out);
    out << ",\"array_after_read\":";
    // A second raw state is intentional: a read may lazily allocate an array.
    if (engine.array()) out << engine.array()->getId();
    else out << "null";
    out << '}';
  }
  std::string finish() { out << ']'; return out.str(); }
};

std::string observe(unsigned architecture, unsigned mode, unsigned fixture, uint64 base, usize size) {
  Owner owner(architecture, mode);
  auto& engine = *owner.engine;
  owner.seed(base, size);
  Output o;
  if (fixture == 0) {
    o.state("concrete_only", owner, base, size);
    o.state("second_read", owner, base, size);
  } else if (fixture == 1 || fixture == 2) {
    o.action("symbolize", [&] { engine.symbolizeMemory(base, size); });
    o.state("symbolized", owner, base, size);
    ast::SharedAbstractNode saved;
    if (size) saved = engine.getMemoryAst(arch::MemoryAccess(base, 1));
    std::vector<ast::SharedAbstractNode> old_reads;
    if (fixture == 2) {
      std::vector<SharedSymbolicVariable> old_variables;
      for (usize i = 0; i < size; ++i) {
        old_variables.push_back(engine.getSymbolicVariable(i));
        old_reads.push_back(engine.getMemoryAst(arch::MemoryAccess(base + i, 1)));
      }
      o.action("resymbolize", [&] { engine.symbolizeMemory(base, size); });
      o.state("replaced", owner, base, size);
      o.action("update_old", [&] {
        for (usize i = 0; i < size; ++i) engine.setConcreteVariableValue(old_variables[i], (0xe0 + i) & 255);
      });
      o.state("old_variables_updated", owner, base, size);
      if (saved) o.saved("old_read_updated", saved);
      old_variables.clear();
    }
    o.action("update_current", [&] {
      for (usize i = 0; i < size; ++i) {
        const auto id = (fixture == 2 ? size : 0) + i;
        engine.setConcreteVariableValue(engine.getSymbolicVariable(id), (0x80 + i) & 255);
      }
    });
    o.state("current_variables_updated", owner, base, size);
    if (saved) o.saved("retained_read", saved);
  } else if (fixture == 3) {
    engine.symbolizeMemory(base + 1, 1);
    engine.symbolizeMemory(base + 3, 1);
    o.state("sparse", owner, base, size);
    o.row("queries");
    o.out << ",\"values\":[" << engine.isMemorySymbolized(base, 1) << ','
          << engine.isMemorySymbolized(base, 2) << ',' << engine.isMemorySymbolized(base + 2, 1)
          << ',' << engine.isMemorySymbolized(base + 2, 2) << ','
          << engine.isMemorySymbolized(base + size, 0) << "]}";
    auto expression = engine.newSymbolicExpression(owner.ast->bv(0x42, 8), VOLATILE_EXPRESSION);
    engine.assignSymbolicExpressionToMemory(expression, arch::MemoryAccess(base + 1, 1));
    o.state("constant_replaced", owner, base, size);
    engine.concretizeMemory(base + 3);
    o.state("last_symbolic_removed", owner, base, size);
  } else if (fixture == 4 || fixture == 5) {
    engine.symbolizeMemory(base, size);
    auto saved = engine.getMemoryAst(arch::MemoryAccess(base, 1));
    for (usize i = 0; i < size; ++i) owner.cpu.setConcreteMemoryValue(base + i, (0xc0 + i) & 255);
    o.state("physical_diverged", owner, base, size);
    if (fixture == 4) {
      o.action("concretize_false", [&] {
        for (usize i = 0; i < size; ++i) engine.concretizeMemory(base + i, false);
      });
    } else {
      o.action("concretize_false", [&] { engine.concretizeMemory(arch::MemoryAccess(base, 2), false); });
    }
    o.state("erased_without_array_store", owner, base, size);
    o.saved("retained_after_erase", saved);
    if (fixture == 4) {
      o.action("concretize_true", [&] {
        for (usize i = 0; i < size; ++i) engine.concretizeMemory(base + i, true);
      });
    } else {
      o.action("concretize_true", [&] { engine.concretizeMemory(arch::MemoryAccess(base, 2), true); });
    }
    o.state("imported_concrete", owner, base, size);
    o.saved("retained_after_import", saved);
  } else if (fixture == 6) {
    // Default MemoryAccess carries a zero-byte size; no invalid constructor is needed.
    arch::MemoryAccess empty;
    empty.setAddress(base);
    o.action("symbolize_zero", [&] { engine.symbolizeMemory(base, 0); });
    o.action("concretize_zero", [&] { engine.concretizeMemory(empty); });
    o.row("empty_queries");
    o.out << ",\"access\":" << engine.isMemorySymbolized(empty)
          << ",\"range\":" << engine.isMemorySymbolized(base, 0)
          << ",\"values_size\":" << engine.getSymbolicMemoryAreaValue(base, 0).size() << '}';
    o.state("empty_state", owner, base, 0);
  } else if (fixture == 7) {
    owner.settings->setMode(modes::ALIGNED_MEMORY, true);
    owner.settings->setMode(modes::MEMORY_ARRAY, false);
    auto word = engine.symbolizeMemory(arch::MemoryAccess(base, 4), "old word");
    o.state("old_aligned", owner, base, size);
    owner.settings->setMode(modes::MEMORY_ARRAY, true);
    o.action("area_in_array", [&] { engine.symbolizeMemory(base, size); });
    o.state("array_area", owner, base, size);
    owner.settings->setMode(modes::MEMORY_ARRAY, false);
    o.state("array_cells_in_bitvector_mode", owner, base, size);
    o.action("repair_cells", [&] { engine.symbolizeMemory(base, size); });
    o.state("bitvector_area", owner, base, size);
  } else throw std::invalid_argument("unknown area fixture");
  return o.finish();
}
}

extern "C" __declspec(dllexport) const char* observe_symbolic_memory_area(
    unsigned architecture, unsigned mode, unsigned fixture, uint64_t base, size_t size) noexcept {
  static thread_local std::string result;
  try {
    result = observe(architecture, mode, fixture, base, size);
  } catch (const std::exception& error) {
    result = std::string("Native observation failed: ") + error.what();
  }
  return result.c_str();
}
