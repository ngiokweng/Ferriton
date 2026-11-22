#include <algorithm>
#include <iomanip>
#include <memory>
#include <sstream>
#include <stdexcept>
#include <string>
#include <vector>

#include <triton/architecture.hpp>
#include <triton/astContext.hpp>
#include <triton/exceptions.hpp>
#include <triton/symbolicEngine.hpp>

namespace {
using namespace triton;
using namespace triton::engines::symbolic;
constexpr uint64 BASE = 0x1000;

// Read-only access to protected state distinguishes copied containers from
// shared objects without changing the pinned source or native object layout.
struct Probe : SymbolicEngine {
  using SymbolicEngine::SymbolicEngine;
  Probe(const Probe& other) : SymbolicEngine(other) {}
  Probe& operator=(const Probe& other) {
    SymbolicEngine::operator=(other);
    return *this;
  }
  const SharedSymbolicExpression& array() const { return memoryArray; }
  void path_comment(const std::string& value) { pathConstraints.at(0).setComment(value); }
  bool same_aligned(const Probe& other) const {
    return alignedBitvectorMemory == other.alignedBitvectorMemory;
  }

  void raw(std::ostream& out) const {
    out << "\"next\":[" << uniqueSymExprId << ',' << uniqueSymVarId
        << "],\"register_capacity\":" << numberOfRegisters;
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
    out << ",\"registers\":[";
    bool first = true;
    for (usize i = 0; i < symbolicReg.size(); ++i) {
      if (!symbolicReg[i]) continue;
      if (!first) out << ',';
      first = false;
      out << '[' << i << ',' << symbolicReg[i]->getId() << ']';
    }
    out << "],\"bytes\":[";
    std::vector<uint64> addresses;
    for (const auto& entry : memoryBitvector) addresses.push_back(entry.first);
    std::sort(addresses.begin(), addresses.end());
    first = true;
    for (auto address : addresses) {
      if (!first) out << ',';
      first = false;
      out << '[' << address << ',' << memoryBitvector.at(address)->getId() << ']';
    }
    out << "],\"aligned\":[";
    first = true;
    for (const auto& entry : alignedBitvectorMemory) {
      if (!first) out << ',';
      first = false;
      out << '[' << entry.first.first << ',' << entry.first.second << ','
          << entry.second->getId() << ']';
    }
    out << "],\"array_registry_match\":";
    if (!memoryArray) out << "null";
    else {
      const auto entry = symbolicExpressions.find(memoryArray->getId());
      out << std::boolalpha
          << (entry != symbolicExpressions.end() && entry->second.lock() == memoryArray);
    }
  }
};

struct Owner {
  arch::Architecture cpu;
  modes::SharedModes settings = std::make_shared<modes::Modes>();
  ast::SharedAstContext ast = std::make_shared<ast::AstContext>(settings);
  std::unique_ptr<Probe> engine;
  explicit Owner(arch::architecture_e target) {
    cpu.setArchitecture(target);
    engine = std::make_unique<Probe>(&cpu, settings, ast);
  }
  const arch::Register& reg() const {
    return cpu.getRegister(cpu.getArchitecture() == arch::ARCH_ARM32 ? "r0" : "x0");
  }
  void seed(uint512 reg_value, uint512 memory_value) {
    cpu.setConcreteRegisterValue(reg(), reg_value);
    cpu.setConcreteMemoryValue(arch::MemoryAccess(BASE, 2), memory_value);
  }
};

struct Output {
  std::ostringstream out;
  bool first = true;
  Output() { out << '['; }
  void row(const char* step) {
    if (!first) out << ',';
    first = false;
    out << "{\"step\":" << std::quoted(step);
  }
  void id(const SharedSymbolicExpression& expression) {
    if (expression) out << expression->getId();
    else out << "null";
  }
  void node(const ast::SharedAbstractNode& value) {
    out << '[' << static_cast<unsigned>(value->getType()) << ',' << value->getBitvectorSize()
        << ',' << value->evaluate() << ',' << (value->isSymbolized() ? "true" : "false") << ']';
  }
  void state(const char* step, Probe& engine, const arch::Register& reg) {
    row(step);
    out << ",\"array_before_read\":";
    id(engine.array());
    out << ",\"register\":";
    node(engine.getRegisterAst(reg));
    out << ",\"memory\":";
    node(engine.getMemoryAst(arch::MemoryAccess(BASE, 2)));
    out << ",\"array_after_read\":";
    id(engine.array());
    out << ',';
    engine.raw(out);
    out << ",\"paths\":[";
    bool first_path = true;
    for (const auto& path : engine.getPathConstraints()) {
      if (!first_path) out << ',';
      first_path = false;
      out << '[' << std::quoted(path.getComment()) << ',' << path.getThreadId() << ','
          << path.getTakenPredicate()->evaluate() << ']';
    }
    out << "]}";
  }
  void relation(const char* step, Probe& source, Probe& target, const arch::Register& reg) {
    row(step);
    out << std::boolalpha
        << ",\"same_register\":" << (source.getSymbolicRegister(reg) == target.getSymbolicRegister(reg))
        << ",\"same_low_byte\":" << (source.getSymbolicMemory(BASE) == target.getSymbolicMemory(BASE))
        << ",\"same_aligned\":" << source.same_aligned(target)
        << ",\"same_array\":" << (source.array() == target.array())
        << ",\"same_context\":"
        << (source.getPathPredicate()->getContext() == target.getPathPredicate()->getContext()) << '}';
  }
  void physical(const char* step, Owner& source, Owner& target) {
    row(step);
    out << ",\"source_register\":" << source.cpu.getConcreteRegisterValue(source.reg())
        << ",\"target_register\":" << target.cpu.getConcreteRegisterValue(target.reg())
        << ",\"source_memory\":" << source.cpu.getConcreteMemoryValue(arch::MemoryAccess(BASE, 2))
        << ",\"target_memory\":" << target.cpu.getConcreteMemoryValue(arch::MemoryAccess(BASE, 2)) << '}';
  }
  template<class Action> void error(const char* step, Action action) {
    row(step);
    try {
      action();
      out << ",\"error\":null";
    } catch (const exceptions::SymbolicEngine& error) {
      out << ",\"error\":" << std::quoted(error.what());
    }
    out << '}';
  }
  std::string finish() { out << ']'; return out.str(); }
};

std::string observe(arch::architecture_e architecture, unsigned scenario) {
  Owner source(architecture);
  auto& s = *source.engine;
  const auto& reg = source.reg();
  source.seed(0x11223344, 0x2211);
  Output o;

  if (scenario == 15) {
    auto expression = s.newSymbolicExpression(source.ast->bv(3, 8), VOLATILE_EXPRESSION);
    auto variable = s.newSymbolicVariable(UNDEFINED_VARIABLE, 0, 8);
    const auto expression_id = expression->getId();
    const auto variable_id = variable->getId();
    expression.reset();
    variable.reset();
    Probe copy(s);
    o.state("source_before", s, reg);
    o.state("copy_before", copy, reg);
    o.error("copy_expression_first", [&] { copy.getSymbolicExpression(expression_id); });
    o.error("copy_expression_second", [&] { copy.getSymbolicExpression(expression_id); });
    o.error("source_expression_first", [&] { s.getSymbolicExpression(expression_id); });
    o.error("copy_variable_first", [&] { copy.getSymbolicVariable(variable_id); });
    o.error("copy_variable_second", [&] { copy.getSymbolicVariable(variable_id); });
    copy.getSymbolicVariables();
    o.error("source_variable_after_copy_sweep", [&] { s.getSymbolicVariable(variable_id); });
    o.state("source_after", s, reg);
    o.state("copy_after", copy, reg);
  } else if (scenario == 0 || scenario == 14) {
    const auto& view = scenario == 14 ? source.cpu.getRegister("w0") : reg;
    auto variable = s.symbolizeRegister(view, "shared-register");
    Probe copy(s);
    o.relation("identity", s, copy, reg);
    o.state("source_before", s, view);
    o.state("copy_before", copy, view);
    copy.setConcreteVariableValue(variable, 0x55667788);
    copy.getSymbolicRegister(reg)->setComment("shared mutation");
    o.state("source_mutated", s, view);
    o.row("expression_metadata");
    o.out << ",\"source_comment\":" << std::quoted(s.getSymbolicRegister(reg)->getComment()) << '}';
    copy.concretizeRegister(view);
    o.state("copy_detached", copy, view);
    o.state("source_retained", s, view);
  } else if (scenario >= 1 && scenario <= 3) {
    source.settings->setMode(modes::ALIGNED_MEMORY, scenario == 2);
    source.settings->setMode(modes::MEMORY_ARRAY, scenario == 3);
    auto variable = s.symbolizeMemory(arch::MemoryAccess(BASE, 2), "shared-memory");
    Probe copy(s);
    o.relation("identity", s, copy, reg);
    o.state("source_before", s, reg);
    o.state("copy_before", copy, reg);
    copy.setConcreteVariableValue(variable, 0x4433);
    o.state("source_mutated", s, reg);
    o.state("copy_mutated", copy, reg);
    auto retained = copy.getMemoryAst(arch::MemoryAccess(BASE, 2));
    auto replacement = copy.newSymbolicExpression(source.ast->bv(0x6655, 16), VOLATILE_EXPRESSION);
    copy.assignSymbolicExpressionToMemory(replacement, arch::MemoryAccess(BASE, 2));
    o.state("copy_replaced", copy, reg);
    o.state("source_retained", s, reg);
    o.relation("split_identity", s, copy, reg);
    copy.concretizeAllMemory();
    o.state("copy_cleared", copy, reg);
    o.state("source_after_clear", s, reg);
    o.row("retained_read"); o.out << ",\"node\":"; o.node(retained); o.out << '}';
  } else if (scenario == 4) {
    auto original = s.symbolizeRegister(reg);
    Probe copy(s);
    auto left = s.newSymbolicVariable(UNDEFINED_VARIABLE, 0, 8, "left");
    auto right = copy.newSymbolicVariable(UNDEFINED_VARIABLE, 0, 8, "right");
    auto left_node = source.ast->variable(left);
    auto right_node = source.ast->variable(right);
    s.setConcreteVariableValue(left, 0x5a);
    auto left_expression = s.newSymbolicExpression(left_node, VOLATILE_EXPRESSION);
    auto right_expression = copy.newSymbolicExpression(right_node, VOLATILE_EXPRESSION);
    o.row("collisions");
    o.out << std::boolalpha << ",\"variable_ids\":[" << left->getId() << ',' << right->getId()
          << "],\"same_variable\":" << (left == right) << ",\"same_node\":" << (left_node == right_node)
          << ",\"expression_ids\":[" << left_expression->getId() << ',' << right_expression->getId()
          << "],\"same_expression\":" << (left_expression == right_expression)
          << ",\"right_value\":" << copy.getConcreteVariableValue(right) << '}';
    copy.removeSymbolicExpression(left_expression);
    o.row("independent_removal");
    o.out << ",\"source_exists\":" << s.isSymbolicExpressionExists(left_expression->getId())
          << ",\"copy_exists\":" << copy.isSymbolicExpressionExists(right_expression->getId()) << '}';
    o.state("source_after", s, reg);
    o.state("copy_after", copy, reg);
  } else if (scenario == 5) {
    s.symbolizeRegister(reg);
    s.symbolizeMemory(arch::MemoryAccess(BASE, 2));
    Probe copy(s);
    std::weak_ptr<SymbolicExpression> weak = s.getSymbolicRegister(reg);
    source.engine.reset();
    o.state("copy_after_source_drop", copy, reg);
    o.row("owner_alive"); o.out << ",\"expired\":" << std::boolalpha << weak.expired() << '}';
    copy.concretizeAllRegister();
    copy.concretizeAllMemory();
    o.row("owner_released"); o.out << ",\"expired\":" << weak.expired() << ','; copy.raw(o.out); o.out << '}';
  } else if (scenario == 11) {
    auto variable = s.symbolizeRegister(reg);
    const auto predicate = source.ast->equal(s.getRegisterAst(reg), source.ast->bv(0x11223344, reg.getBitSize()));
    s.pushPathConstraint(predicate, "source path");
    Probe copy(s);
    copy.path_comment("copy path");
    copy.setConcreteVariableValue(variable, 7);
    o.row("path_identity");
    o.out << ",\"same_predicate\":" << std::boolalpha
          << (s.getPathConstraints()[0].getTakenPredicate() == copy.getPathConstraints()[0].getTakenPredicate()) << '}';
    o.state("source_mutated", s, reg);
    o.state("copy_mutated", copy, reg);
    copy.clearPathConstraints();
    o.state("source_retained", s, reg);
    o.state("copy_cleared", copy, reg);
  } else if (scenario == 10) {
    source.settings->setMode(modes::MEMORY_ARRAY, true);
    s.symbolizeRegister(reg);
    s.symbolizeMemory(arch::MemoryAccess(BASE, 2));
    auto old_array = s.array();
    o.state("before", s, reg);
    s = s;
    o.state("after", s, reg);
    o.row("identity"); o.out << ",\"same_array\":" << std::boolalpha << (old_array == s.array()) << '}';
  } else if (scenario >= 6 && scenario <= 13) {
    const bool cross = scenario == 13;
    const auto target_arch = cross ? (architecture == arch::ARCH_ARM32 ? arch::ARCH_AARCH64 : arch::ARCH_ARM32) : architecture;
    Owner target(target_arch);
    auto& d = *target.engine;
    target.seed(0xaabbccdd, 0x8877);
    const bool array = scenario >= 7 && scenario <= 9;
    source.settings->setMode(modes::MEMORY_ARRAY, array);
    target.settings->setMode(modes::MEMORY_ARRAY, array);
    source.settings->setMode(modes::ALIGNED_MEMORY, scenario == 6);
    target.settings->setMode(modes::ALIGNED_MEMORY, scenario == 6);
    auto variable = s.symbolizeRegister(reg, "source register");
    if (scenario != 9) s.symbolizeMemory(arch::MemoryAccess(BASE, 2), "source memory");
    d.symbolizeRegister(target.reg(), "old destination register");
    std::weak_ptr<SymbolicExpression> old_register = d.getSymbolicRegister(target.reg());
    if (scenario != 7) d.symbolizeMemory(arch::MemoryAccess(BASE, 2), "old destination memory");
    auto old_array = d.array();
    source.settings->setMode(modes::PC_TRACKING_SYMBOLIC, false);
    s.pushPathConstraint(source.ast->equal(source.ast->bv(1, 1), source.ast->bv(1, 1)), "source path");
    target.settings->setMode(modes::PC_TRACKING_SYMBOLIC, false);
    d.pushPathConstraint(target.ast->equal(target.ast->bv(0, 1), target.ast->bv(1, 1)), "old destination path");
    if (scenario != 9) o.state("source_before", s, reg);
    // Do not initialize either intentionally-empty array through a read.
    o.row("before_assignment");
    o.out << ",\"source_array\":"; o.id(s.array());
    o.out << ",\"destination_array\":"; o.id(d.array()); o.out << '}';
    d = s;
    o.row("assignment_identity");
    o.out << std::boolalpha << ",\"kept_destination_array\":" << (d.array() == old_array)
          << ",\"copied_source_array\":" << (d.array() == s.array())
          << ",\"old_register_expired\":" << old_register.expired()
          << ",\"source_context\":" << (d.getPathPredicate()->getContext() == source.ast) << '}';
    o.state("destination_after", d, reg);
    o.state("source_after", s, reg);
    o.relation("identity", s, d, reg);
    d.setConcreteVariableValue(variable, 0x12345678);
    o.physical("physical_after_write", source, target);
    if (array) {
      if (scenario != 9) {
        d.setConcreteVariableValue(s.getSymbolicVariable(1), 0x4433);
        o.state("destination_after_variable", d, reg);
        o.state("source_after_variable", s, reg);
      }
      auto replacement = d.newSymbolicExpression(source.ast->bv(0xaa, 8), VOLATILE_EXPRESSION);
      d.assignSymbolicExpressionToMemory(replacement, arch::MemoryAccess(BASE, 1));
      o.state("destination_written", d, reg);
      o.state("source_after_write", s, reg);
      o.physical("physical_after_memory_write", source, target);
    }
    if (scenario == 12) {
      // Both SymbolicEngine and inherited PathManager must use source modes.
      source.settings->setMode(modes::PC_TRACKING_SYMBOLIC, true);
      source.settings->setMode(modes::MEMORY_ARRAY, true);
      target.settings->setMode(modes::PC_TRACKING_SYMBOLIC, false);
      d.pushPathConstraint(source.ast->equal(source.ast->bv(0, 1), source.ast->bv(1, 1)), "must be skipped");
      o.state("source_modes_enabled", d, reg);
      source.settings->setMode(modes::PC_TRACKING_SYMBOLIC, false);
      d.pushPathConstraint(source.ast->equal(source.ast->bv(0, 1), source.ast->bv(1, 1)), "source modes used");
      d.path_comment("destination path");
      o.state("destination_modes_disabled", d, reg);
      o.state("source_paths_retained", s, reg);
    }
  } else {
    throw std::invalid_argument("unknown engine-copy fixture");
  }
  return o.finish();
}
}

extern "C" __declspec(dllexport) const char* observe_symbolic_engine_copy(
    unsigned architecture, unsigned scenario) noexcept {
  static thread_local std::string result;
  try {
    result = observe(architecture == 0 ? triton::arch::ARCH_ARM32 : triton::arch::ARCH_AARCH64, scenario);
  } catch (const std::exception& error) {
    result = std::string("Native observation failed: ") + error.what();
  }
  return result.c_str();
}
