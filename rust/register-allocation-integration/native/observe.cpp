// Supplemental native witnesses; the frozen planning observer is included unchanged.
#include "../../register-allocation-planning/native/observe.cpp"

extern "C" __declspec(dllexport) const char* observe_register_allocation_supplement(unsigned arch, unsigned action) {
  static thread_local std::string output;
  try {
    Fixture f(arch, 0, 0);
    Instruction other;
    int symbolic_token = 0, read_token = 0, write_token = 0;
    unsigned visits = 0, writes = 0;
    if (action == 0) {
      auto prior = f.ctx.getAstContext()->bv(0x7700, f.parent.getBitSize());
      f.ctx.createSymbolicRegisterExpression(other, prior, f.parent, "old");
      f.reg = Register(f.parent.getId(), "low-byte", f.parent.getParent(), 7, 0, true);
    } else {
      f.ctx.createSymbolicVolatileExpression(f.inst, f.ctx.getAstContext()->bv(0, 8), "prior");
    }
    f.ctx.addCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(
      [&](Context&, const SharedAbstractNode& node) { ++visits; return node; }, &symbolic_token));
    if (action == 0) {
      f.ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback(
        [&](Context& ctx, const Register&) {
          auto replacement = ctx.getAstContext()->bv(0xab00, f.parent.getBitSize());
          ctx.createSymbolicRegisterExpression(other, replacement, f.parent, "read replacement");
        }, &read_token));
    }
    f.ctx.addCallback(SET_CONCRETE_REGISTER_VALUE, setConcreteRegisterValueCallback(
      [&](Context& ctx, const Register&, const uint512&) {
        ++writes;
        if (action != 0) {
          // Removal clears the register slot; retain its owner rather than alias that slot.
          auto current = ctx.getSymbolicRegister(f.parent);
          ctx.removeSymbolicExpression(current);
          if (action == 2) {
            auto replacement = ctx.getAstContext()->bv(9, f.parent.getBitSize());
            ctx.createSymbolicRegisterExpression(other, replacement, f.parent, "write replacement");
          }
        }
      }, &write_token));
    f.input = f.ctx.getAstContext()->bv(action == 0 ? 1 : 3, f.reg.getBitSize());
    f.result = f.ctx.createSymbolicRegisterExpression(f.inst, f.input, f.reg, "outer");
    f.row("result", f.result->getId());
    auto owner = f.ctx.getSymbolicRegister(f.parent);
    f.row("owner", owner ? int(owner->getId()) : -1, owner ? owner->getAst()->evaluate() : uint512(0));
    f.row("physical", f.ctx.getConcreteRegisterValue(f.parent, false));
    f.row("visits", visits);
    f.row("writes", writes);
    for (const auto& expr : f.inst.symbolicExpressions) f.row("attached", expr->getId());
    for (const auto& effect : f.inst.getWrittenRegisters()) f.row("written", effect.second == f.input);
    f.ctx.removeCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(nullptr, &symbolic_token));
    auto probe = f.ctx.newSymbolicExpression(f.ctx.getAstContext()->bv(0, 8), "probe");
    f.row("next-id", probe->getId());
    f.out << ']';
    output = f.out.str();
  } catch (const std::exception& error) {
    output = "[[\"fixture-error\"," + quoted(error.what()) + "]]";
  }
  return output.c_str();
}
