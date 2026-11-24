// Characterization fixture only; the production library never loads this DLL.
#include <iomanip>
#include <sstream>
#include <stdexcept>
#include <string>
#include <triton/context.hpp>

namespace {
using namespace triton;
using namespace triton::arch;
using namespace triton::arch::arm;
using namespace triton::callbacks;
const unsigned sizes[] = {1, 2, 4, 8, 10, 16, 32, 64};

struct Fixture {
  Context ctx;
  Instruction inst;
  std::ostringstream out;
  bool first = true;
  int token = 0;
  explicit Fixture(unsigned arch) : ctx(arch ? ARCH_AARCH64 : ARCH_ARM32) {
    out << '[' << std::boolalpha;
    ctx.setConcreteRegisterValue(base(), 0x100, false);
    ctx.setConcreteRegisterValue(index(), 4, false);
    ctx.setConcreteRegisterValue(segment(), 9, false);
    ctx.setConcreteMemoryValue(MemoryAccess(0x100, 8), 0x44332211, false);
    ctx.setConcreteMemoryValue(MemoryAccess(0x200, 8), 0x88776655, false);
  }
  const Register& base() { return ctx.getRegister(ctx.getArchitecture() == ARCH_ARM32 ? "r0" : "x0"); }
  const Register& index() { return ctx.getRegister(ctx.getArchitecture() == ARCH_ARM32 ? "r1" : "x1"); }
  const Register& segment() { return ctx.getRegister(ctx.getArchitecture() == ARCH_ARM32 ? "r2" : "x2"); }
  template <class... T> void row(const char* label, const T&... values) {
    if (!first) out << ',';
    first = false;
    out << '[' << std::quoted(label);
    ((out << ',' << values), ...);
    out << ']';
  }
  void node(const char* label, const ast::SharedAbstractNode& n) {
    row(label, n->evaluate(), n->getBitvectorSize(), n->isSymbolized());
    for (unsigned rep = 0; rep < 3; ++rep) {
      ctx.setAstRepresentationMode(static_cast<ast::representations::mode_e>(rep));
      std::ostringstream printed;
      printed << n;
      row("print", std::quoted(label), rep, std::quoted(printed.str()));
    }
    ctx.setAstRepresentationMode(ast::representations::SMT_REPRESENTATION);
  }
  template <class F> ast::SharedAbstractNode attempt(const char* label, F operation) {
    try { auto n = operation(); node(label, n); return n; }
    catch (const std::exception& e) { row(label, std::quoted(e.what())); return nullptr; }
  }
  void snapshot(bool details = true) {
    row("state", inst.getLoadAccess().size(), inst.getReadRegisters().size(),
        inst.getReadImmediates().size(), inst.getStoreAccess().size(),
        inst.getWrittenRegisters().size(), inst.symbolicExpressions.size());
    if (!details) return;
    for (const auto& e : inst.getLoadAccess()) {
      row("load", e.first.getAddress(), e.first.getSize(), e.first.getLeaAst() != nullptr,
          e.second->evaluate(), e.second->getBitvectorSize(), e.second->isSymbolized());
    }
    for (const auto& e : inst.getReadRegisters()) {
      row("read", std::quoted(e.first.getName()), e.first.getShiftType(), e.first.getExtendType(),
          e.second->evaluate(), e.second->getBitvectorSize(), e.second->isSymbolized());
    }
    for (const auto& e : inst.getReadImmediates()) {
      row("immediate", e.first.getValue(), e.first.getSize(), e.first.getShiftType(),
          e.second->evaluate(), e.second->getBitvectorSize(), e.second->isSymbolized());
    }
  }
  ast::SharedAbstractNode reg(const Register& value, bool aware, bool wrapped) {
    if (wrapped) return aware ? ctx.getOperandAst(inst, OperandWrapper(value)) : ctx.getOperandAst(OperandWrapper(value));
    return aware ? ctx.getRegisterAst(inst, value) : ctx.getRegisterAst(value);
  }
  ast::SharedAbstractNode imm(const Immediate& value, bool aware, bool wrapped) {
    if (wrapped) return aware ? ctx.getOperandAst(inst, OperandWrapper(value)) : ctx.getOperandAst(OperandWrapper(value));
    return aware ? ctx.getImmediateAst(inst, value) : ctx.getImmediateAst(value);
  }
  ast::SharedAbstractNode mem(MemoryAccess& value, bool aware, bool wrapped) {
    if (!wrapped) return aware ? ctx.getMemoryAst(inst, value) : ctx.getMemoryAst(value);
    OperandWrapper operand(value);
    try {
      auto result = aware ? ctx.getOperandAst(inst, operand) : ctx.getOperandAst(operand);
      value = operand.getConstMemory();
      return result;
    }
    catch (...) { value = operand.getConstMemory(); throw; }
  }
  void scalar(unsigned kind, unsigned aware, unsigned flags) {
    const bool symbolic = flags & 1, wrapped = flags & 2;
    if (symbolic) {
      ctx.symbolizeRegister(base(), "base");
      ctx.symbolizeRegister(index(), "index");
    }
    auto r = base();
    Immediate i(3, base().getSize());
    if (kind == 2 || kind == 4) {
      r.setShiftType(ID_SHIFT_LSL_REG);
      r.setShiftValue(index().getId());
      i.setShiftType(ID_SHIFT_LSL_REG);
      i.setShiftValue(index().getId());
    }
    if (kind == 3) { r.setExtendType(ID_EXTEND_SXTB); r.setExtendedSize(base().getBitSize()); }
    attempt("result", [&] {
      if (kind == 5) return reg(ctx.getRegister(ctx.getArchitecture() == ARCH_ARM32 ? "r1" : "w0"), aware, wrapped);
      return kind == 0 || kind == 4 ? imm(i, aware, wrapped) : reg(r, aware, wrapped);
    });
    snapshot();
  }
  void memory(unsigned size, unsigned mode, unsigned flags) {
    const bool symbolic = flags & 1, wrapped = flags & 2, aware = flags & 4;
    ctx.setMode(modes::ALIGNED_MEMORY, mode == 1);
    ctx.setMode(modes::MEMORY_ARRAY, mode == 2 || mode == 3);
    ctx.setMode(modes::SYMBOLIZE_LOAD, mode == 3);
    ctx.setMode(modes::AST_OPTIMIZATIONS, mode == 4);
    MemoryAccess m(0x100, sizes[size]);
    m.setBaseRegister(base()); m.setIndexRegister(index());
    m.setScale(Immediate(2, base().getSize())); m.setDisplacement(Immediate(8, base().getSize()));
    if (symbolic) {
      ctx.symbolizeRegister(base(), "base"); ctx.symbolizeRegister(index(), "index");
      ctx.symbolizeMemory(m, "memory");
    }
    attempt("result", [&] { return mem(m, aware, wrapped); });
    row("operand", m.getAddress(), m.getSize(), m.getLeaAst() != nullptr);
    snapshot();
  }
  void implicit(unsigned topology, unsigned symbolic, unsigned wrapped) {
    if (symbolic) { ctx.symbolizeRegister(base(), "base"); ctx.symbolizeRegister(index(), "index"); ctx.symbolizeRegister(segment(), "segment"); }
    MemoryAccess m(0x100, 4);
    if (topology != 1 && topology != 5) m.setBaseRegister(base());
    if (topology != 0 && topology != 5) m.setIndexRegister(index());
    if (topology == 3) m.setSegmentRegister(segment());
    if (topology == 4) m.setIndexRegister(base());
    if (topology == 6) {
      auto r = index(); r.setShiftType(ID_SHIFT_LSL_REG); r.setShiftValue(segment().getId());
      m.setIndexRegister(r);
    }
    if (topology == 7) {
      auto pc = ctx.getRegister("pc"); ctx.setConcreteRegisterValue(pc, 0x300, false);
      m.setBaseRegister(pc); m.setPcRelative(0x1234);
    }
    ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback([&](Context&, const Register& r) {
      row("reg-hook", std::quoted(r.getName()));
    }, &token));
    attempt("result", [&] { return mem(m, true, wrapped); });
    // The duplicate operand's nodes have equal observations; no pointer tie order leaks.
    snapshot();
  }
  void callbacks(unsigned action, unsigned mode, unsigned wrapped) {
    ctx.setMode(modes::ALIGNED_MEMORY, mode == 2);
    ctx.setMode(modes::MEMORY_ARRAY, mode == 3);
    ctx.setMode(modes::SYMBOLIZE_LOAD, mode == 3);
    MemoryAccess m(0x100, 4);
    m.setBaseRegister(base()); m.setIndexRegister(index());
    m.setScale(Immediate(1, base().getSize()));
    if (action == 6) m.setSegmentRegister(segment());
    if (action == 0) {
      ctx.setConcreteRegisterValue(base(), 0xfc, false);
      ctx.initLeaAst(m);
    }
    if (mode) ctx.symbolizeMemory(MemoryAccess(0x100, 4), "old-memory");
    if (mode == 3) ctx.setConcreteMemoryValue(MemoryAccess(0x200, 4), 0x88776655, false);
    ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback([&](Context& owner, const MemoryAccess& access) {
      row("mem-hook", access.getAddress(), access.getSize());
      if (action == 1) throw std::runtime_error("memory hook failure");
      if (action == 0 || action == 4) owner.setConcreteRegisterValue(base(), action == 0 ? 0x1fc : 0x200, false);
    }, &token));
    ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback([&](Context& owner, const Register& r) {
      row("reg-hook", std::quoted(r.getName()));
      if ((action == 2 && r.getId() == base().getId()) ||
          (action == 3 && r.getId() == index().getId()) ||
          (action == 6 && r.getId() == segment().getId())) throw std::runtime_error("register hook failure");
      if (action == 5 && r.getId() == base().getId()) owner.setConcreteMemoryValue(MemoryAccess(0x100, 4), 0x55667788, false);
    }, &token));
    attempt("result", [&] { return mem(m, true, wrapped); });
    row("operand", m.getAddress(), m.getSize(), m.getLeaAst() != nullptr);
    snapshot();
    try { row("probe-memory", ctx.getConcreteMemoryValue(MemoryAccess(0x100, 4))); }
    catch (const std::exception& e) { row("probe-memory", std::quoted(e.what())); }
    for (auto r : {base(), index()}) {
      try { auto v = ctx.getConcreteRegisterValue(r); row("probe-register", std::quoted(r.getName()), v); }
      catch (const std::exception& e) { row("probe-register", std::quoted(r.getName()), std::quoted(e.what())); }
    }
  }
  void failure(unsigned kind, unsigned aware) {
    attempt("result", [&]() -> ast::SharedAbstractNode {
      if (kind == 0) return imm(Immediate(), aware, false);
      if (kind == 1) return reg(Register(), aware, false);
      if (kind == 2) { MemoryAccess m; return mem(m, aware, false); }
      if (kind == 3) { auto r = base(); r.setShiftType(ID_SHIFT_RRX); return reg(r, aware, true); }
      if (kind == 4) { auto r = base(); r.setShiftType(ID_SHIFT_RRX_REG); return reg(r, aware, false); }
      if (kind == 5) { Context empty; return aware ? empty.getImmediateAst(inst, Immediate(3, 4)) : empty.getImmediateAst(Immediate(3, 4)); }
      Context other(ctx.getArchitecture() == ARCH_ARM32 ? ARCH_AARCH64 : ARCH_ARM32);
      return reg(other.getRegister(ctx.getArchitecture() == ARCH_ARM32 ? "x0" : "r0"), aware, false);
    });
    snapshot();
  }
  void identity(unsigned kind, unsigned symbolic, unsigned wrapped) {
    MemoryAccess m(0x100, 4);
    if (symbolic && kind == 0) ctx.symbolizeRegister(base(), "base");
    if (symbolic && kind == 2) { ctx.setMode(modes::ALIGNED_MEMORY, true); ctx.symbolizeMemory(m, "memory"); }
    auto call = [&] { return kind == 0 ? reg(base(), true, wrapped) : kind == 1 ? imm(Immediate(3, 4), true, wrapped) : mem(m, true, wrapped); };
    auto first_node = attempt("first", call);
    auto second_node = attempt("second", call);
    row("same-node", first_node == second_node);
    // ADR-029 observes labelled membership, excluding allocator-dependent tie iteration.
    snapshot(false);
    if (symbolic && kind != 1) ctx.setConcreteVariableValue(ctx.getSymbolicVariable(0), 0x12345678);
    else if (kind == 0) ctx.setConcreteRegisterValue(base(), 0x201, false);
    else if (kind == 2) ctx.setConcreteMemoryValue(m, 0x12345678, false);
    if (first_node) node("retained-first", first_node);
    if (second_node) node("retained-second", second_node);
  }
  void wrapping(unsigned origin, unsigned array, unsigned symbolic) {
    const uint64 origins[] = {uint64(-1), uint64(-2), 0};
    ctx.setMode(modes::MEMORY_ARRAY, array != 0);
    ctx.setMode(modes::SYMBOLIZE_LOAD, true);
    MemoryAccess m(origins[origin], 4);
    ctx.setConcreteMemoryValue(m, 0x44332211, false);
    if (symbolic) ctx.symbolizeMemory(m, "wrapped");
    attempt("result", [&] { return mem(m, true, true); });
    snapshot();
  }
  void live_index(unsigned mode, unsigned failing, unsigned wrapped) {
    ctx.setMode(modes::MEMORY_ARRAY, mode != 0);
    ctx.setMode(modes::SYMBOLIZE_LOAD, mode == 2);
    ctx.symbolizeRegister(base(), "address");
    MemoryAccess m(0x100, 4); m.setBaseRegister(base());
    ctx.initLeaAst(m);
    ctx.symbolizeMemory(m, "old-memory");
    ctx.setConcreteMemoryValue(MemoryAccess(0x200, 4), 0x88776655, false);
    ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback([&](Context& owner, const Register& r) {
      row("reg-hook", std::quoted(r.getName()));
      owner.setConcreteVariableValue(owner.getSymbolicVariable(0), 0x200);
      if (failing) throw std::runtime_error("register hook failure");
    }, &token));
    attempt("result", [&] { return mem(m, true, wrapped); });
    row("lea", m.getLeaAst()->evaluate());
    snapshot();
    row("registry", ctx.getSymbolicExpressions().size(), ctx.getSymbolicVariables().size());
  }
};
}

/// Return ordered observations for one bounded native scenario; arguments index the documented fixture domain.
extern "C" __declspec(dllexport) const char* observe_instruction_read(unsigned arch, unsigned family, unsigned a, unsigned b, unsigned c) {
  static thread_local std::string result;
  try {
    Fixture f(arch);
    switch (family) {
      case 0: f.scalar(a, b, c); break;
      case 1: f.memory(a, b, c); break;
      case 2: f.implicit(a, b, c); break;
      case 3: f.callbacks(a, b, c); break;
      case 4: f.failure(a, b); break;
      case 5: f.identity(a, b, c); break;
      case 6: f.wrapping(a, b, c); break;
      case 7: f.live_index(a, b, c); break;
      default: throw std::runtime_error("invalid fixture family");
    }
    f.out << ']'; result = f.out.str();
  }
  catch (const std::exception& e) { std::ostringstream out; out << "[[\"fixture-error\"," << std::quoted(e.what()) << "]]"; result = out.str(); }
  return result.c_str();
}
