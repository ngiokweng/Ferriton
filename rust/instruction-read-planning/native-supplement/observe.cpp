// Reuse the frozen fixture in a separate DLL; its source and binary stay unchanged.
#include "../native/observe.cpp"

namespace {
void mixed_refresh(Fixture& f, unsigned mask_choice, unsigned aligned, unsigned wrapped) {
  const unsigned masks[] = {2, 5, 15};
  const unsigned mask = masks[mask_choice];
  f.ctx.setMode(modes::ALIGNED_MEMORY, aligned != 0);
  f.ctx.setConcreteRegisterValue(f.base(), 0xfc, false);
  MemoryAccess m(0x100, 4); m.setBaseRegister(f.base()); m.setIndexRegister(f.index());
  m.setScale(Immediate(1, f.base().getSize())); f.ctx.initLeaAst(m);
  std::vector<engines::symbolic::SharedSymbolicVariable> old;
  for (unsigned i = 0; i < 4; ++i) {
    if (mask & (1u << i)) old.push_back(f.ctx.symbolizeMemory(MemoryAccess(0x100 + i, 1), "old-byte"));
  }
  auto conflicting = f.ctx.symbolizeMemory(MemoryAccess(0x200, 4), "new-owner");
  f.ctx.setConcreteVariableValue(conflicting, 0xaabbccdd);
  f.ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback([&](Context& ctx, const MemoryAccess& access) {
    f.row("mem-hook", access.getAddress(), access.getSize());
    ctx.setConcreteRegisterValue(f.base(), 0x1fc, false);
  }, &f.token));
  f.ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback([&](Context&, const Register& r) {
    f.row("reg-hook", std::quoted(r.getName()));
  }, &f.token));
  auto n = f.attempt("result", [&] { return f.mem(m, true, wrapped); });
  f.row("operand", m.getAddress(), m.getSize(), m.getLeaAst() != nullptr);
  f.snapshot();
  for (auto v : old) f.ctx.setConcreteVariableValue(v, 0x99);
  f.ctx.setConcreteVariableValue(conflicting, 0x01020304);
  if (n) f.node("retained-first", n);
}

void prepopulated(Fixture& f, unsigned action, unsigned symbolic, unsigned wrapped) {
  auto ast = f.ctx.getAstContext();
  auto seed_load = ast->bv(0xaa, 8), seed_read = ast->bv(9, f.base().getBitSize());
  auto seed_imm = ast->bv(7, 8), seed_store = ast->bv(0xbb, 8), seed_write = ast->bv(4, f.base().getBitSize());
  auto seed_expr = f.ctx.newSymbolicExpression(ast->bv(0x55, 8), "seed");
  f.inst.setLoadAccess(MemoryAccess(0x300, 1), seed_load);
  f.inst.setReadRegister(f.segment(), seed_read);
  f.inst.setReadImmediate(Immediate(7, 1), seed_imm);
  f.inst.setStoreAccess(MemoryAccess(0x400, 1), seed_store);
  f.inst.setWrittenRegister(f.index(), seed_write);
  f.inst.setUndefinedRegister(f.index());
  f.inst.addSymbolicExpression(seed_expr);
  f.inst.operands.push_back(OperandWrapper(Immediate(9, 1)));
  f.inst.setAddress(0x3000); f.inst.setThreadId(17); f.inst.setBranch(true);
  f.inst.setTaint(true); f.inst.setThumb(true);
  if (symbolic) f.ctx.symbolizeRegister(f.base(), "base");
  MemoryAccess m(0x100, 4);
  if (action == 2) { m.setBaseRegister(f.base()); m.setIndexRegister(f.index()); }
  if (action == 5 && symbolic) { f.ctx.setMode(modes::ALIGNED_MEMORY, true); f.ctx.symbolizeMemory(m, "memory"); }
  if (action == 2) f.ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback([&](Context&, const Register& r) {
    f.row("reg-hook", std::quoted(r.getName()));
    if (r.getId() == f.index().getId()) throw std::runtime_error("register hook failure");
  }, &f.token));
  auto first = f.attempt("first", [&]() -> ast::SharedAbstractNode {
    if (action == 1) return f.imm(Immediate(5, 4), true, wrapped);
    if (action == 2 || action == 5) return f.mem(m, true, wrapped);
    if (action == 3) { auto r = f.base(); r.setShiftType(ID_SHIFT_RRX_REG); return f.reg(r, true, wrapped); }
    if (action == 6) return f.imm(Immediate(3, 4), true, wrapped);
    return f.reg(f.base(), true, wrapped);
  });
  ast::SharedAbstractNode second;
  if (action == 4) {
    f.ctx.setConcreteRegisterValue(f.base(), 0x201, false);
    second = f.attempt("second", [&] { return f.reg(f.base(), true, wrapped); });
  }
  if (action == 5) second = f.attempt("second", [&] { return f.mem(m, true, wrapped); });
  if (action == 6) {
    Immediate imm(3, 4); imm.setShiftType(ID_SHIFT_LSL); imm.setShiftValue(2u);
    second = f.attempt("second", [&] { return f.imm(imm, true, wrapped); });
  }
  auto contains = [](const auto& effects, const auto& node) {
    for (const auto& entry : effects) if (entry.second == node) return true;
    return false;
  };
  auto member = [&](const ast::SharedAbstractNode& n) {
    return action == 1 || action == 6 ? contains(f.inst.getReadImmediates(), n) :
           action == 2 || action == 5 ? contains(f.inst.getLoadAccess(), n) : contains(f.inst.getReadRegisters(), n);
  };
  if (first) f.row("membership", std::quoted("first"), member(first));
  if (second) { f.row("membership", std::quoted("second"), member(second)); f.row("same-node", first == second); }
  if (action == 2) for (const auto& entry : f.inst.getLoadAccess()) {
    if (entry.first.getAddress() == 0x100) f.node("published-load", entry.second);
  }
  f.snapshot(false);
  f.row("seed-handles", contains(f.inst.getLoadAccess(), seed_load), contains(f.inst.getReadRegisters(), seed_read),
        contains(f.inst.getReadImmediates(), seed_imm), contains(f.inst.getStoreAccess(), seed_store),
        contains(f.inst.getWrittenRegisters(), seed_write), f.inst.symbolicExpressions.size() == 1 && f.inst.symbolicExpressions[0] == seed_expr);
  f.row("sentinels", f.inst.getAddress(), f.inst.getThreadId(), f.inst.isBranch(), f.inst.isTainted(), f.inst.isThumb(),
        f.inst.operands.size(), f.inst.getUndefinedRegisters().size());
}

void foreign_implicit(Fixture& f, unsigned position, unsigned unused, unsigned wrapped) {
  Context other(f.ctx.getArchitecture() == ARCH_ARM32 ? ARCH_AARCH64 : ARCH_ARM32);
  auto foreign = other.getRegister(f.ctx.getArchitecture() == ARCH_ARM32 ? "x0" : "r0");
  MemoryAccess m(0x100, 4); m.setBaseRegister(f.base()); m.setIndexRegister(f.index());
  if (position == 0 || position == 3) m.setSegmentRegister(foreign);
  if (position == 1 || position == 3) m.setBaseRegister(foreign);
  if (position == 2 || position == 3) m.setIndexRegister(foreign);
  f.ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback([&](Context&, const Register& r) {
    f.row("reg-hook", std::quoted(r.getName()));
  }, &f.token));
  f.attempt("result", [&] { return f.mem(m, true, wrapped); });
  f.snapshot();
}

void refresh_failure(Fixture& f, unsigned failing_index, unsigned symbolic, unsigned wrapped) {
  f.ctx.setConcreteRegisterValue(f.base(), 0xfc, false);
  MemoryAccess m(0x100, 4); m.setBaseRegister(f.base()); m.setIndexRegister(f.index());
  m.setScale(Immediate(1, f.base().getSize())); f.ctx.initLeaAst(m);
  if (symbolic) f.ctx.symbolizeMemory(m, "memory");
  f.ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback([&](Context& ctx, const MemoryAccess& access) {
    f.row("mem-hook", access.getAddress(), access.getSize());
    ctx.setConcreteRegisterValue(f.base(), 0x1fc, false);
  }, &f.token));
  f.ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback([&](Context&, const Register& r) {
    f.row("reg-hook", std::quoted(r.getName()));
    if (r.getId() == (failing_index ? f.index() : f.base()).getId()) throw std::runtime_error("refresh hook failure");
  }, &f.token));
  f.attempt("result", [&] { return f.mem(m, true, wrapped); });
  f.row("operand", m.getAddress(), m.getSize(), m.getLeaAst() != nullptr);
  f.row("lea", m.getLeaAst()->evaluate()); f.snapshot();
  f.row("probe-memory", f.ctx.getConcreteMemoryValue(MemoryAccess(0x100, 4)));
  f.row("probe-register", std::quoted(f.base().getName()), f.ctx.getConcreteRegisterValue(f.base()));
}
}

/// Observe supplemental contract witnesses without rebuilding the frozen initial observer.
extern "C" __declspec(dllexport) const char* observe_instruction_read_extra(unsigned arch, unsigned family, unsigned a, unsigned b, unsigned c) {
  static thread_local std::string result;
  try {
    Fixture f(arch);
    switch (family) {
      case 0: mixed_refresh(f, a, b, c); break;
      case 1: prepopulated(f, a, b, c); break;
      case 2: foreign_implicit(f, a, b, c); break;
      case 3: refresh_failure(f, a, b, c); break;
      default: throw std::runtime_error("invalid supplemental family");
    }
    f.out << ']'; result = f.out.str();
  }
  catch (const std::exception& e) { std::ostringstream out; out << "[[\"fixture-error\"," << std::quoted(e.what()) << "]]"; result = out.str(); }
  return result.c_str();
}
