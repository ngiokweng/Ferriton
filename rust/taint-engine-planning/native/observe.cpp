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

struct SymbolicProbe : SymbolicEngine {
  using SymbolicEngine::SymbolicEngine;
  const auto& aligned() const { return alignedBitvectorMemory; }
  const auto& array() const { return memoryArray; }
  usize next_expression() const { return uniqueSymExprId; }
  usize next_variable() const { return uniqueSymVarId; }
};

struct Fixture {
  Architecture cpu;
  modes::SharedModes modes = std::make_shared<triton::modes::Modes>();
  ast::SharedAstContext ast = std::make_shared<triton::ast::AstContext>(modes);
  std::unique_ptr<SymbolicProbe> symbolic;
  std::unique_ptr<TaintEngine> taint;
  bool aarch64;

  Fixture(unsigned architecture, unsigned graph) : aarch64(architecture != 0) {
    cpu.setArchitecture(aarch64 ? ARCH_AARCH64 : ARCH_ARM32);
    modes->setMode(triton::modes::ALIGNED_MEMORY, graph == 2);
    modes->setMode(triton::modes::MEMORY_ARRAY, graph == 3);
    symbolic = std::make_unique<SymbolicProbe>(&cpu, modes, ast);
    taint = std::make_unique<TaintEngine>(modes, symbolic.get(), *cpu.getCpuInstance());
  }

  const Register& reg(unsigned index, bool parent = false) const {
    return cpu.getRegister(std::string(aarch64 ? (parent ? "x" : "w") : "r") + std::to_string(index));
  }
};

template <typename T>
void numbers(std::ostream& out, const std::vector<T>& values) {
  out << '[';
  for (usize i = 0; i < values.size(); ++i) {
    if (i != 0) out << ',';
    out << values[i];
  }
  out << ']';
}

template <typename Action>
void error(std::ostream& out, Action action) {
  try {
    action();
    out << "null";
  }
  catch (const std::exception& exception) {
    out << std::quoted(exception.what());
  }
}

void expression(std::ostream& out, const SharedSymbolicExpression& value) {
  if (!value) {
    out << "null";
    return;
  }
  out << '[' << value->getId() << ',' << value->isTainted << ']';
}

void state(std::ostream& out, const Fixture& fixture, const MemoryAccess& dest,
           const std::vector<SharedSymbolicExpression>& saved) {
  const auto& taint = *fixture.taint;
  const auto& symbolic = *fixture.symbolic;
  const auto& memory = taint.getTaintedMemory();
  std::vector<uint64> bytes(memory.begin(), memory.end());
  std::sort(bytes.begin(), bytes.end());
  out << "{\"memory\":";
  numbers(out, bytes);
  out << ",\"registers\":[";
  std::vector<std::string> names;
  for (auto reg : taint.getTaintedRegisters()) names.push_back(reg->getName());
  std::sort(names.begin(), names.end());
  for (usize i = 0; i < names.size(); ++i) {
    if (i != 0) out << ',';
    out << std::quoted(names[i]);
  }
  out << "],\"byte_owners\":[";
  for (uint32 i = 0; i < dest.getSize(); ++i) {
    if (i != 0) out << ',';
    expression(out, symbolic.getSymbolicMemory(dest.getAddress() + i));
  }
  out << "],\"saved\":[";
  for (usize i = 0; i < saved.size(); ++i) {
    if (i != 0) out << ',';
    expression(out, saved[i]);
  }
  out << "],\"register_owners\":[";
  expression(out, symbolic.getSymbolicRegister(fixture.reg(0, true)));
  out << ',';
  expression(out, symbolic.getSymbolicRegister(fixture.reg(1, true)));
  out << "],\"aligned\":[";
  bool first = true;
  for (const auto& entry : symbolic.aligned()) {
    if (!first) out << ',';
    first = false;
    out << '[' << entry.first.first << ',' << entry.first.second << ',';
    expression(out, entry.second);
    out << ']';
  }
  out << "],\"array\":";
  expression(out, symbolic.array());
  out << ",\"next\":[" << symbolic.next_expression() << ',' << symbolic.next_variable() << ']';
  out << ",\"tainted_expressions\":";
  std::vector<usize> ids;
  for (const auto& value : symbolic.getTaintedSymbolicExpressions()) ids.push_back(value->getId());
  std::sort(ids.begin(), ids.end());
  numbers(out, ids);
  out << '}';
}

void storage(std::ostream& out, Fixture& fixture) {
  auto& taint = *fixture.taint;
  const auto& alias = fixture.reg(0);
  const auto& parent = fixture.reg(0, true);
  const auto limit = std::numeric_limits<uint64>::max();
  const MemoryAccess wrapping(limit - 1, 4);
  const MemoryAccess empty;
  const OperandWrapper immediate(Immediate(7, 1));
  out << "{\"register\":["
      << taint.isRegisterTainted(alias) << ',' << taint.taintRegister(alias) << ','
      << taint.isRegisterTainted(parent) << ',' << taint.isRegisterTainted(fixture.reg(1)) << ','
      << taint.getTaintedRegisters().count(&parent) << ','
      << taint.untaintRegister(parent) << ',' << taint.isRegisterTainted(alias) << ','
      << taint.setTaint(OperandWrapper(alias), true) << ','
      << taint.isTainted(OperandWrapper(parent)) << ','
      << taint.setTaintRegister(alias, false) << "],\"memory\":["
      << taint.taintMemory(wrapping) << ',' << taint.isMemoryTainted(limit, 3) << ','
      << taint.isMemoryTainted(limit, 0) << ',' << taint.isMemoryTainted(uint64(1)) << ','
      << taint.isMemoryTainted(uint64(2)) << ',' << taint.untaintMemory(limit) << ','
      << taint.isMemoryTainted(limit) << ',' << taint.isTainted(OperandWrapper(wrapping)) << ','
      << taint.setTaintMemory(wrapping, false) << ',' << taint.isMemoryTainted(wrapping) << ','
      << taint.taintMemory(empty) << ',' << taint.untaintMemory(empty) << ','
      << taint.isMemoryTainted(empty) << ',' << taint.taintMemory(uint64(7)) << ','
      << taint.setTaint(OperandWrapper(MemoryAccess(7, 1)), false)
      << "],\"immediate\":[" << taint.isTainted(immediate) << ',' << taint.setTaint(immediate, true)
      << "],\"zero_register\":";
  if (fixture.aarch64) {
    const auto& zero = fixture.cpu.getRegister("xzr");
    const auto& low = fixture.cpu.getRegister("wzr");
    out << '[' << taint.taintRegister(low) << ',' << taint.isRegisterTainted(zero) << ','
        << taint.getTaintedRegisters().count(&zero) << ',' << taint.untaintRegister(zero) << ']';
  }
  else out << "null";
  out << ",\"errors\":[";
  error(out, [&] { taint.taintAssignment(immediate, OperandWrapper(parent)); });
  out << ',';
  error(out, [&] { taint.taintUnion(immediate, OperandWrapper(wrapping)); });
  out << ',';
  error(out, [&] { TaintEngine invalid(fixture.modes, nullptr, *fixture.cpu.getCpuInstance()); });
  out << "],\"final\":";
  state(out, fixture, empty, {});
  out << '}';
}

void pointer(std::ostream& out, Fixture& fixture, unsigned field, bool empty) {
  auto& taint = *fixture.taint;
  MemoryAccess access = empty ? MemoryAccess() : MemoryAccess(0x1000, 4);
  if (field == 0) access.setBaseRegister(fixture.reg(2));
  if (field == 1) access.setIndexRegister(fixture.reg(2));
  if (field == 2) access.setSegmentRegister(fixture.reg(2));
  taint.taintRegister(fixture.reg(2, true));
  out << '[' << taint.isMemoryTainted(access) << ',';
  fixture.modes->setMode(triton::modes::TAINT_THROUGH_POINTERS, true);
  out << taint.isMemoryTainted(access) << ',' << taint.isMemoryTainted(access, false) << ','
      << taint.isMemoryTainted(access.getAddress(), access.getSize()) << ','
      << taint.isTainted(OperandWrapper(access)) << ',';
  taint.taintMemory(access.getAddress());
  out << taint.isMemoryTainted(access, false) << ',';
  taint.untaintRegister(fixture.reg(2));
  out << taint.isMemoryTainted(access) << ',';
  taint.untaintMemory(access.getAddress());
  out << taint.isMemoryTainted(access) << ']';
}

template <typename Dst, typename Src>
bool apply(TaintEngine& engine, const Dst& dest, const Src& source, bool assign, bool wrapped) {
  if (wrapped) {
    const OperandWrapper dst(dest), src(source);
    return assign ? engine.taintAssignment(dst, src) : engine.taintUnion(dst, src);
  }
  return assign ? engine.taintAssignment(dest, source) : engine.taintUnion(dest, source);
}

void propagate(std::ostream& out, Fixture& fixture, unsigned operation, unsigned seeds,
               unsigned pointer_mode, unsigned layout, unsigned graph, bool wrapped, bool direct) {
  auto& taint = *fixture.taint;
  auto& symbolic = *fixture.symbolic;
  const auto& dst_reg = fixture.reg(0);
  const auto& src_reg = fixture.reg(1);
  const Immediate immediate(7, 1);
  const uint64 src_address = 0x2000;
  uint64 dst_address = 0x1000;
  if (layout == 3) dst_address = src_address + 1;
  if (layout == 4) dst_address = src_address - 1;
  if (layout == 5) dst_address = std::numeric_limits<uint64>::max() - 1;
  MemoryAccess source = layout == 6 ? MemoryAccess() : MemoryAccess(src_address, layout == 1 ? 1 : 4);
  MemoryAccess dest = layout == 7 ? MemoryAccess() : MemoryAccess(dst_address, layout == 2 ? 1 : 4);
  source.setBaseRegister(fixture.reg(2));
  dest.setIndexRegister(fixture.reg(3));
  fixture.modes->setMode(triton::modes::TAINT_THROUGH_POINTERS, pointer_mode != 0);
  if (pointer_mode == 2 || pointer_mode == 4) taint.taintRegister(fixture.reg(2, true));
  if (pointer_mode == 3 || pointer_mode == 4) taint.taintRegister(fixture.reg(3, true));

  const auto pair = operation % 6;
  const bool assign = operation < 6;
  const bool memory_dest = pair < 3;
  if (seeds & 1) {
    if (pair % 3 == 1) {
      taint.taintMemory(source.getAddress());
      taint.taintMemory(source.getAddress() + 2);
    }
    if (pair % 3 == 2) taint.taintRegister(src_reg);
  }
  if (seeds & 2) {
    if (memory_dest) taint.taintMemory(dest.getAddress() + (dest.getSize() > 1 ? 1 : 0));
    else taint.taintRegister(dst_reg);
  }

  std::vector<SharedSymbolicExpression> saved;
  if (graph != 0) {
    symbolic.symbolizeRegister(fixture.reg(0, true));
    symbolic.symbolizeRegister(fixture.reg(1, true));
    symbolic.getSymbolicRegister(fixture.reg(0, true))->isTainted = true;
    if (dest.getSize() != 0) {
      // Keep the old first owner across replacement. The current last owner is optional.
      symbolic.symbolizeMemory(dest);
      auto old = symbolic.getSymbolicMemory(dest.getAddress());
      old->isTainted = true;
      saved.push_back(old);
      symbolic.symbolizeMemory(dest.getAddress(), 1);
      for (uint32 i = 0; i < dest.getSize(); ++i)
        symbolic.getSymbolicMemory(dest.getAddress() + i)->isTainted = i % 2 == 0;
      if (graph == 1 && dest.getSize() > 1) {
        const auto last = dest.getAddress() + dest.getSize() - 1;
        saved.push_back(symbolic.getSymbolicMemory(last));
        symbolic.concretizeMemory(last, false);
      }
    }
  }
  out << "{\"before\":";
  state(out, fixture, dest, saved);
  bool flag;
  if (direct) {
    if (memory_dest) flag = taint.setTaintMemory(dest, !assign);
    else flag = taint.setTaintRegister(dst_reg, !assign);
  }
  else {
    switch (pair) {
      case 0: flag = apply(taint, dest, immediate, assign, wrapped); break;
      case 1: flag = apply(taint, dest, source, assign, wrapped); break;
      case 2: flag = apply(taint, dest, src_reg, assign, wrapped); break;
      case 3: flag = apply(taint, dst_reg, immediate, assign, wrapped); break;
      case 4: flag = apply(taint, dst_reg, source, assign, wrapped); break;
      default: flag = apply(taint, dst_reg, src_reg, assign, wrapped); break;
    }
  }
  out << ",\"result\":" << flag << ",\"after\":";
  state(out, fixture, dest, saved);
  out << '}';
}
}

extern "C" __declspec(dllexport) const char* observe_taint_engine(
    unsigned architecture, unsigned kind, unsigned operation, unsigned seeds, unsigned pointer_mode,
    unsigned layout, unsigned graph, unsigned wrapped) {
  static thread_local std::string result;
  std::ostringstream out;
  out << std::boolalpha;
  try {
    Fixture fixture(architecture, graph);
    if (kind == 0) storage(out, fixture);
    else if (kind == 1) pointer(out, fixture, operation, seeds != 0);
    else propagate(out, fixture, operation, seeds, pointer_mode, layout, graph, wrapped != 0, kind == 3);
    result = out.str();
  }
  catch (const std::exception& exception) {
    std::ostringstream failed;
    failed << "{\"native_error\":" << std::quoted(exception.what()) << '}';
    result = failed.str();
  }
  return result.c_str();
}
