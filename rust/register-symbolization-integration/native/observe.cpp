// Additional native witnesses keep the approved observer and frozen cases unchanged.
#include <sstream>
#include <string>
#include <triton/context.hpp>

extern "C" __declspec(dllexport) const char* observe_register_symbolization_supplement(unsigned arch, unsigned action) {
  using namespace triton;
  using namespace triton::arch;
  using namespace triton::callbacks;
  static thread_local std::string result;
  try {
    Context ctx(arch ? ARCH_AARCH64 : ARCH_ARM32);
    auto reg = ctx.getRegister(arch ? "b0" : "r0");
    if (!arch) reg = Register(reg.getId(), "low-byte", reg.getParent(), 7, 0, true);
    auto parent = ctx.getParentRegister(reg);
    ctx.setConcreteRegisterValue(parent, 0x7f, false);
    Instruction inst;
    unsigned reads = 0, writes = 0;
    int read_token = 0, write_token = 0;
    std::ostringstream out;
    out << '[' << std::boolalpha;
    bool first = true;
    auto row = [&](const char* label, const auto&... values) {
      if (!first) out << ',';
      first = false;
      out << "[\"" << label << '"';
      ((out << ',' << values), ...);
      out << ']';
    };
    ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback(
      [&](Context& owner, const Register&) {
        ++reads;
        if (reads == 2) {
          auto var = owner.getSymbolicVariable(0);
          row("publication", var->getId(), owner.getConcreteVariableValue(var), owner.isSymbolicExpressionExists(0));
          if (action == 0)
            owner.createSymbolicRegisterExpression(inst, owner.getAstContext()->bv(0xab03, parent.getBitSize()), parent, "replacement");
        }
      }, &read_token));
    ctx.addCallback(SET_CONCRETE_REGISTER_VALUE, setConcreteRegisterValueCallback(
      [&](Context& owner, const Register&, const uint512&) {
        ++writes;
        if (writes == 2 && action != 0) {
          if (action == 1) owner.concretizeRegister(parent);
          else owner.createSymbolicRegisterExpression(inst, owner.getAstContext()->bv(9, parent.getBitSize()), parent, "nested");
          // The inserted root remains alive even after removing its installed expression.
          row("during-value", owner.getConcreteVariableValue(owner.getSymbolicVariable(0)));
        }
      }, &write_token));
    auto variable = ctx.symbolizeRegister(reg, "outer");
    row("result", variable->getId());
    auto owner = ctx.getSymbolicRegister(parent);
    row("owner", owner ? int(owner->getId()) : -1, owner ? owner->getAst()->evaluate() : uint512(0));
    row("physical", ctx.getConcreteRegisterValue(parent, false));
    row("counts", reads, writes, inst.symbolicExpressions.size());
    bool dead_value = false;
    try { row("value", ctx.getConcreteVariableValue(variable)); }
    catch (const std::exception& error) {
      dead_value = std::string(error.what()) == "AstContext::getVariableValue(): This symbolic variable is dead.";
    }
    row("dead-value", dead_value);
    variable.reset();
    owner.reset();
    row("released", ctx.getSymbolicExpressions().size(), ctx.getSymbolicVariables().size());
    auto expr = ctx.newSymbolicExpression(ctx.getAstContext()->bv(0, 8));
    auto var = ctx.newSymbolicVariable(8);
    row("next-ids", expr->getId(), var->getId());
    out << ']';
    result = out.str();
  } catch (const std::exception& error) {
    result = "[[\"fixture-error\",\"" + std::string(error.what()) + "\"]]";
  }
  return result.c_str();
}
