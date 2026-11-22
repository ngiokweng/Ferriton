#include <algorithm>
#include <iomanip>
#include <limits>
#include <memory>
#include <sstream>
#include <string>
#include <vector>

#include <triton/architecture.hpp>
#include <triton/astContext.hpp>
#include <triton/taintEngine.hpp>

namespace {
using namespace triton;
using namespace triton::arch;
using namespace triton::engines::symbolic;
using triton::engines::taint::TaintEngine;
constexpr uint64 BASE = 0x1000;

// Read-only protected-state inspection; no private access or layout changes.
struct TaintProbe : TaintEngine {
  using TaintEngine::TaintEngine;
  TaintProbe(const TaintProbe& other) : TaintEngine(other) {}
  TaintProbe& operator=(const TaintProbe& other) {
    TaintEngine::operator=(other);
    return *this;
  }
  std::vector<register_e> ids() const {
    std::vector<register_e> result(taintedRegisters.begin(), taintedRegisters.end());
    std::sort(result.begin(), result.end());
    return result;
  }
};

struct SymbolicProbe : SymbolicEngine {
  using SymbolicEngine::SymbolicEngine;
  const auto& array() const { return memoryArray; }
  const auto& aligned() const { return alignedBitvectorMemory; }
  usize next_expression() const { return uniqueSymExprId; }
  usize next_variable() const { return uniqueSymVarId; }
};

struct Owner {
  Architecture cpu;
  modes::SharedModes settings = std::make_shared<modes::Modes>();
  ast::SharedAstContext ast = std::make_shared<ast::AstContext>(settings);
  std::unique_ptr<SymbolicProbe> symbolic;
  std::unique_ptr<TaintProbe> taint;
  SharedSymbolicExpression saved;
  bool aarch64;

  Owner(unsigned architecture, unsigned graph, bool source) : aarch64(architecture != 0) {
    cpu.setArchitecture(aarch64 ? ARCH_AARCH64 : ARCH_ARM32);
    settings->setMode(modes::ALIGNED_MEMORY, graph == 2);
    settings->setMode(modes::MEMORY_ARRAY, graph == 3);
    settings->setMode(modes::TAINT_THROUGH_POINTERS, !source);
    symbolic = std::make_unique<SymbolicProbe>(&cpu, settings, ast);
    taint = std::make_unique<TaintProbe>(settings, symbolic.get(), *cpu.getCpuInstance());
    cpu.setConcreteRegisterValue(reg(0), source ? 0x11223344 : 0xaabbccdd);
    cpu.setConcreteMemoryValue(MemoryAccess(BASE, 4), source ? 0x44332211 : 0x88776655);
    if (graph != 0) {
      symbolic->symbolizeRegister(reg(0));
      symbolic->getSymbolicRegister(reg(0))->isTainted = !source;
      symbolic->symbolizeMemory(MemoryAccess(BASE, 4));
      for (uint32 i = 0; i < 4; ++i) symbolic->getSymbolicMemory(BASE + i)->isTainted = true;
      saved = symbolic->getSymbolicMemory(BASE);
    }
  }

  const Register& reg(unsigned number, bool alias = false) const {
    return cpu.getRegister(std::string(aarch64 ? (alias ? "w" : "x") : "r") + std::to_string(number));
  }
};

template <typename T>
void numbers(std::ostream& out, const std::vector<T>& values) {
  out << '[';
  for (usize i = 0; i < values.size(); ++i) {
    if (i) out << ',';
    out << values[i];
  }
  out << ']';
}

void expression(std::ostream& out, const SharedSymbolicExpression& value) {
  if (value) out << '[' << value->getId() << ',' << value->isTainted << ']';
  else out << "null";
}

void graph(std::ostream& out, Owner& owner) {
  out << "{\"bytes\":[";
  for (uint32 i = 0; i < 4; ++i) {
    if (i) out << ',';
    expression(out, owner.symbolic->getSymbolicMemory(BASE + i));
  }
  out << "],\"saved\":";
  expression(out, owner.saved);
  out << ",\"saved_is_current\":" << (owner.saved == owner.symbolic->getSymbolicMemory(BASE));
  out << ",\"register\":";
  expression(out, owner.symbolic->getSymbolicRegister(owner.reg(0)));
  out << ",\"array\":";
  expression(out, owner.symbolic->array());
  out << ",\"aligned\":[";
  bool first = true;
  for (const auto& entry : owner.symbolic->aligned()) {
    if (!first) out << ',';
    first = false;
    out << '[' << entry.first.first << ',' << entry.first.second << ',';
    expression(out, entry.second);
    out << ']';
  }
  out << "],\"next\":[" << owner.symbolic->next_expression() << ','
      << owner.symbolic->next_variable() << "],\"physical\":["
      << owner.cpu.getConcreteRegisterValue(owner.reg(0)) << ','
      << owner.cpu.getConcreteMemoryValue(MemoryAccess(BASE, 4)) << "]}";
}

void taint(std::ostream& out, const TaintProbe* value, const Owner& source, const Owner& target) {
  if (!value) {
    out << "null";
    return;
  }
  out << "{\"registers\":";
  numbers(out, value->ids());
  const auto& memory = value->getTaintedMemory();
  std::vector<uint64> bytes(memory.begin(), memory.end());
  std::sort(bytes.begin(), bytes.end());
  out << ",\"memory\":";
  numbers(out, bytes);
  out << ",\"cpu_registers\":";
  try {
    const auto pointers = value->getTaintedRegisters();
    std::vector<const Register*> registers(pointers.begin(), pointers.end());
    std::sort(registers.begin(), registers.end(), [](const auto* left, const auto* right) {
      return left->getId() < right->getId();
    });
    out << '[';
    for (usize i = 0; i < registers.size(); ++i) {
      if (i) out << ',';
      const auto* reg = registers[i];
      const auto owner = [&](const Owner& candidate) {
        return candidate.cpu.isRegisterValid(reg->getId()) &&
               &candidate.cpu.getRegister(reg->getId()) == reg;
      };
      out << '[' << reg->getId() << ',' << std::quoted(reg->getName()) << ','
          << std::quoted(owner(source) ? "source" : (owner(target) ? "target" : "other")) << ']';
    }
    out << "],\"cpu_error\":null";
  }
  catch (const std::exception& exception) {
    out << "null,\"cpu_error\":" << std::quoted(exception.what());
  }
  out << '}';
}

void snapshot(std::ostream& out, const char* step, const TaintProbe* value,
              Owner& source, Owner& target) {
  out << "{\"step\":" << std::quoted(step) << ",\"result\":";
  taint(out, value, source, target);
  out << ",\"source\":";
  taint(out, source.taint.get(), source, target);
  out << ",\"target\":";
  taint(out, target.taint.get(), source, target);
  out << ",\"source_graph\":";
  graph(out, source);
  out << ",\"target_graph\":";
  graph(out, target);
  out << '}';
}

void observe(std::ostream& out, unsigned architecture, unsigned action, unsigned graph_kind,
             unsigned seed, bool wrapping) {
  const unsigned target_architecture = action == 2 ? 1 - architecture : architecture;
  Owner source(architecture, graph_kind, true), target(target_architecture, graph_kind, false);
  const auto address = wrapping ? std::numeric_limits<uint64>::max() : BASE;
  if (seed & 1) {
    source.taint->taintRegister(source.reg(0, true));
    source.taint->taintMemory(address);
  }
  if (seed & 2) {
    source.taint->taintRegister(source.reg(1));
    source.taint->taintMemory(address + 2);
  }
  target.taint->taintRegister(target.reg(2));
  target.taint->taintMemory(BASE + 1);
  target.taint->taintMemory(uint64(0x4000));
  out << '[';
  snapshot(out, "before", nullptr, source, target);

  std::unique_ptr<TaintProbe> copied;
  TaintProbe* result;
  if (action == 0 || action == 4) {
    copied = std::make_unique<TaintProbe>(*source.taint);
    result = copied.get();
  }
  else if (action == 3) {
    result = source.taint.get();
    *result = *source.taint;
  }
  else {
    *target.taint = *source.taint;
    result = target.taint.get();
  }
  if (action == 4) source.taint.reset(); // Keep borrowed CPU, modes and symbolic engine alive.
  out << ',';
  snapshot(out, "after_copy", result, source, target);

  result->taintRegister(source.reg(0, true));
  MemoryAccess pointer(0x9000, 1);
  pointer.setBaseRegister(source.reg(0, true));
  out << ",{\"step\":\"mode_alias\",\"queries\":[" << result->isMemoryTainted(pointer);
  source.settings->setMode(modes::TAINT_THROUGH_POINTERS, true);
  out << ',' << result->isMemoryTainted(pointer);
  source.settings->setMode(modes::TAINT_THROUGH_POINTERS, false);
  target.settings->setMode(modes::TAINT_THROUGH_POINTERS, true);
  out << ',' << result->isMemoryTainted(pointer) << "]},";

  result->untaintMemory(address);
  result->taintMemory(uint64(0x5000));
  if (source.taint && action != 3) {
    source.taint->taintRegister(source.reg(3));
    source.taint->taintMemory(uint64(0x6000));
  }
  snapshot(out, "independent_sets", result, source, target);

  const MemoryAccess dest(BASE, 4);
  out << ",{\"step\":\"propagate_source_registry\",\"return\":"
      << result->taintUnion(dest, Immediate(7, 1)) << "},";
  snapshot(out, "after_propagation", result, source, target);
  if (graph_kind != 0) {
    source.symbolic->symbolizeMemory(BASE, usize(1));
    source.symbolic->getSymbolicMemory(BASE)->isTainted = true;
    out << ',';
    snapshot(out, "replaced_source_owner", result, source, target);
    out << ",{\"step\":\"propagate_replaced_registry\",\"return\":"
        << result->taintUnion(dest, Immediate(7, 1)) << "},";
    snapshot(out, "after_replacement_propagation", result, source, target);
  }
  out << ']';
}
}

extern "C" __declspec(dllexport) const char* observe_taint_engine_copy(
    unsigned architecture, unsigned action, unsigned graph_kind, unsigned seed, unsigned wrapping) {
  static thread_local std::string result;
  std::ostringstream out;
  out << std::boolalpha;
  try {
    observe(out, architecture, action, graph_kind, seed, wrapping != 0);
    result = out.str();
  }
  catch (const std::exception& exception) {
    std::ostringstream failed;
    failed << "{\"native_error\":" << std::quoted(exception.what()) << '}';
    result = failed.str();
  }
  return result.c_str();
}
