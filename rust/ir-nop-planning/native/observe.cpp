// Verification-only transport: the retained serializer reads initialized live Instructions.
#include "../../context-disassembly-planning/native/observe.cpp"
#include <algorithm>

namespace {
struct NopFixture : Fixture {
  unsigned route, modes, state_seed, hook, shape;
  bool composition, fired = false;
  int hook_tokens[3] = {};
  engines::symbolic::SharedSymbolicExpression held;

  NopFixture(unsigned a, unsigned e, unsigned m, unsigned s, unsigned addr,
             unsigned cb, unsigned p, unsigned model)
      : Fixture(a, addr, 1, 0, 0), route(e), modes(m), state_seed(s),
        hook(cb), shape(p), composition(model != 0) {
    if (arch != 3) {
      ctx.setMode(modes::ONLY_ON_SYMBOLIZED, m & 1);
      ctx.setMode(modes::ONLY_ON_TAINTED, m & 2);
      ctx.setMode(modes::PC_TRACKING_SYMBOLIC, m & 4);
      if (s & 1) ctx.symbolizeRegister(pc, "old-pc");
      if (s & 2) ctx.taintRegister(pc);
      if (shape == 3) {
        ctx.setConcreteRegisterValue(reg, 0x8000, false);
        ctx.symbolizeRegister(reg, "lea-base");
      }
    }
    // Fixture's old Instruction state is deliberately distinct from CPU taint.
    inst.setTaint(s & 4);
    if (arch == 3) return;
    ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, ComparableFunctor<void(Context&, const Register&)>(
      [this](Context& owner, const Register& value) {
        row("read-hook", step, value.getId(), physical(), owner.isThumb());
        if (!fired && (hook == 1 || hook == 2)) {
          fired = true;
          owner.setConcreteRegisterValue(pc, 0x5000, false);
          row("pc-patch", step, physical());
          if (hook == 2) throw std::runtime_error("nop-read-stop");
        }
      }, &hook_tokens[0]));
    ctx.addCallback(SET_CONCRETE_REGISTER_VALUE, ComparableFunctor<void(Context&, const Register&, const uint512&)>(
      [this](Context&, const Register& value, const uint512& proposed) {
        row("write-hook", step, value.getId(), std::quoted(printed(proposed)), physical());
        if (!fired && hook == 3) { fired = true; throw std::runtime_error("nop-write-stop"); }
      }, &hook_tokens[1]));
    ctx.addCallback(SYMBOLIC_SIMPLIFICATION, ComparableFunctor<ast::SharedAbstractNode(Context&, const ast::SharedAbstractNode&)>(
      [this](Context& owner, const ast::SharedAbstractNode& node) -> ast::SharedAbstractNode {
        row("simplify-hook", step, std::quoted(printed(node->evaluate())), node->isSymbolized());
        if (!fired && hook >= 4) {
          fired = true;
          if (hook == 4) throw std::runtime_error("nop-simplify-stop");
          if (hook == 6) {
            auto nested = owner.newSymbolicExpression(owner.getAstContext()->bv(0x42, pc.getBitSize()), "nested");
            nested->isTainted = true;
            row("nested-expression", step, nested->getId());
            return node;
          }
          if (hook == 7) return owner.getAstContext()->bv(0x7001, pc.getBitSize());
          auto var = owner.newSymbolicVariable(pc.getBitSize(), "new-pc");
          auto replacement = owner.getAstContext()->variable(var);
          owner.setConcreteVariableValue(var, node->evaluate());
          row("replacement", step, std::quoted(printed(replacement->evaluate())));
          return replacement;
        }
        return node;
      }, &hook_tokens[2]));
  }

  template<class T> void clear_or_filter(T& values, bool only_symbolic) {
    if (!only_symbolic) { values.clear(); return; }
    T kept;
    for (const auto& value : values)
      if (value.second && value.second->isSymbolized()) kept.insert(value);
    values = kept;
  }

  exception_e decomposed() {
    if (route == 0) ctx.disassembly(inst);
    // The native public guard precedes every shared IR mutation.
    if (arch == 3) throw std::runtime_error(route == 0
        ? "Context::checkArchitecture(): You must define an architecture."
        : "Context::checkIrBuilder(): IR builder is undefined, you should define an architecture first.");
    for (auto& operand : inst.operands)
      if (operand.getType() == OP_MEM) ctx.getSymbolicEngine()->initLeaAst(operand.getMemory());
    inst.symbolicExpressions.clear();
    inst.getLoadAccess().clear(); inst.getStoreAccess().clear();
    inst.getReadRegisters().clear(); inst.getWrittenRegisters().clear(); inst.getReadImmediates().clear();
    if (!inst.getAddress()) inst.setAddress(static_cast<uint64>(ctx.getConcreteRegisterValue(pc)));
    const bool unknown = route == 2;
    if (!unknown) {
      auto node = ctx.getAstContext()->bv(inst.getNextAddress(), pc.getBitSize());
      auto expr = ctx.createSymbolicRegisterExpression(inst, node, pc, "Program Counter");
      expr->isTainted = ctx.setTaintRegister(pc, engines::taint::UNTAINTED);
    }
    inst.setTaint();
    bool symbolized = ctx.isModeEnabled(modes::ONLY_ON_SYMBOLIZED);
    if (symbolized || (ctx.isModeEnabled(modes::ONLY_ON_TAINTED) && !inst.isTainted())) {
      for (auto& operand : inst.operands)
        if (operand.getType() == OP_MEM) {
          auto& mem = operand.getMemory();
          if (!symbolized || (mem.getLeaAst() && !mem.getLeaAst()->isSymbolized())) mem.setLeaAst(nullptr);
        }
      clear_or_filter(inst.getLoadAccess(), symbolized); clear_or_filter(inst.getStoreAccess(), symbolized);
      clear_or_filter(inst.getReadRegisters(), symbolized); clear_or_filter(inst.getWrittenRegisters(), symbolized);
      clear_or_filter(inst.getReadImmediates(), symbolized);
      std::vector<engines::symbolic::SharedSymbolicExpression> kept;
      for (const auto& expr : inst.symbolicExpressions) {
        if (symbolized && expr->isSymbolized()) kept.push_back(expr);
        else ctx.removeSymbolicExpression(expr);
      }
      inst.symbolicExpressions = kept;
    }
    ctx.getAstContext()->garbage();
    return unknown ? FAULT_UD : NO_FAULT;
  }

  void engine(const char* label) {
    row(label, step, physical(), ctx.isThumb(), arch != 3 && ctx.isRegisterTainted(pc));
    if (arch == 3) return;
    auto registers = ctx.getSymbolicRegisters();
    auto found = registers.find(pc.getId());
    row("pc-symbolic", step, found != registers.end());
    if (found != registers.end()) {
      const auto& expr = found->second;
      row("pc-expression", step, expr->getId(), std::quoted(printed(expr->getAst()->evaluate())),
          expr->getAst()->isSymbolized(), expr->isTainted, std::quoted(expr->getComment()));
    }
    auto expressions = ctx.getSymbolicExpressions();
    std::vector<usize> ids;
    for (const auto& pair : expressions) ids.push_back(pair.first);
    std::sort(ids.begin(), ids.end());
    row("registry-count", step, ids.size(), ctx.getPathConstraints().size());
    for (auto id : ids) {
      const auto& expr = expressions.at(id);
      row("registry-expression", step, id, expr->getType(), expr->getOriginRegister().getId(),
          expr->getAddress(), std::quoted(expr->getDisassembly()), std::quoted(expr->getComment()),
          std::quoted(printed(expr->getAst())), std::quoted(printed(expr->getAst()->evaluate())),
          expr->getAst()->isSymbolized(), expr->isTainted);
    }
    if (!inst.symbolicExpressions.empty()) held = inst.symbolicExpressions.back();
    if (held) row("held-expression", step, held->getId(), std::quoted(printed(held->getAst()->evaluate())), held->isTainted);
  }

  std::string run_nop() {
    for (step = 0; step < 2; ++step) {
      // A prior odd PC expression can switch ARM to Thumb; keep this fixture in the NOP domain.
      const std::string nop = arch == 2 ? "1f2003d5" : ctx.isThumb() ? "00bf" : "00f020e3";
      auto data = bytes(shape == 1 ? (arch == 2 ? "ffffffff" : arch == 1 ? "00" : "ffffffff") : nop);
      inst.setOpcode(data.data(), static_cast<uint32>(data.size()));
      if (shape == 7) inst.setSize(0);
      inst.setAddress(address == 3 ? 0x1000 : address == 4 ? ~uint64(0) : 0);
      if (route != 0 && arch != 3) {
        // Preparation happens outside the observed call with callbacks disabled.
        auto label = inst.getAddress();
        inst.setAddress(0x1000); ctx.disassembly(inst); inst.setAddress(label);
        if (route == 2) inst.setType(0);
        if (shape == 2 || shape == 3) {
          MemoryAccess mem(0, 4);
          mem.setBaseRegister(reg);
          mem.setDisplacement(Immediate(3, reg.getSize()));
          ctx.setConcreteRegisterValue(reg, 0x8000, false);
          inst.operands.push_back(OperandWrapper(mem));
        }
        if (shape == 4) inst.setSize(0);
        if (shape == 5) inst.setSize(~uint32(0));
        if (shape == 6) {
          inst.setSize(1);
          inst.setArchitecture(arch == 2 ? ARCH_ARM32 : ARCH_AARCH64);
        }
      }
      snapshot("before"); engine("engine-before");
      try {
        auto fault = composition ? decomposed() : route == 0 ? ctx.processing(inst) : ctx.buildSemantics(inst);
        row("status", step, true, fault, std::quoted(std::string()));
      } catch (const std::exception& error) {
        row("status", step, false, -1, std::quoted(std::string(error.what())));
      }
      snapshot("after"); engine("engine-after");
    }
    out << ']'; return out.str();
  }
};
}

extern "C" __declspec(dllexport) const char* observe_ir_nop(
    unsigned arch, unsigned entry, unsigned modes, unsigned seed, unsigned address,
    unsigned callback, unsigned shape, unsigned model) {
  static thread_local std::string result;
  try { result = NopFixture(arch, entry, modes, seed, address, callback, shape, model).run_nop(); }
  catch (const std::exception& error) { result = "\"observer failure: " + std::string(error.what()) + "\""; }
  return result.c_str();
}
