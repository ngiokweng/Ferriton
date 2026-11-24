// Extend the frozen observer without changing its source or original DLL.
#include "../native/observe.cpp"

extern "C" __declspec(dllexport) const char* observe_instruction_expression_supplement(unsigned arch, unsigned family, unsigned a, unsigned b, unsigned c) {
  static thread_local std::string result;
  try {
    Fixture f(arch);
    auto ast = f.ctx.getAstContext();
    if (family == 0) {
      auto parent = a == 3 || a == 4 ? f.ctx.getRegister("c") : f.base();
      unsigned high[] = {0, 23, 31, 31, 7, 23, 15, 31, 31, 31};
      unsigned low[] = {0, 16, 24, 0, 0, 8, 0, 0, 0, 0};
      auto own_id = parent.getId();
      if (a == 8) own_id = ID_REG_INVALID;
      if (a == 9) {
        Context other(arch ? ARCH_ARM32 : ARCH_AARCH64);
        own_id = other.getRegister(arch ? "r0" : "x0").getId();
      }
      Register reg(own_id, "custom", parent.getParent(), high[a], low[a], a != 7);
      f.seed(reg, false);
      f.ctx.setMode(modes::AST_OPTIMIZATIONS, b);
      f.input = f.source(reg.getBitSize(), c);
      f.ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback([&](Context&, const Register& r) {
        f.row("get-hook", quoted(r.getName()));
      }, &f.token));
      f.row("custom", reg.getBitSize(), reg.getLow(), reg.getHigh(), reg.isMutable());
      f.attempt([&] { return f.ctx.createSymbolicRegisterExpression(f.inst, f.input, reg, "custom"); });
      f.state(parent);
    }
    if (family == 1) {
      f.ctx.setMode(modes::AST_OPTIMIZATIONS, b);
      f.inst.setTaint(c);
      if (a == 0) f.input = ast->integer(3);
      if (a == 1) f.input = ast->string("scope");
      if (a == 2) f.input = ast->array(arch ? 64 : 32);
      if (a == 3) f.input = ast->compound(std::vector<ast::SharedAbstractNode>{ast->bv(7, 8), ast->bv(9, 8)});
      f.attempt([&] { return f.ctx.createSymbolicVolatileExpression(f.inst, f.input, "non-bitvector"); });
      f.row("instruction-taint", f.inst.isTainted());
      f.state(Register());
    }
    if (family == 2) {
      auto reg = f.base();
      f.seed(reg, false);
      f.ctx.setMode(modes::AST_OPTIMIZATIONS, b);
      f.inst.setTaint(c);
      f.input = f.source(reg.getBitSize(), false);
      f.ctx.addCallback(SET_CONCRETE_REGISTER_VALUE, setConcreteRegisterValueCallback([&](Context& owner, const Register& r, const uint512&) {
        auto installed = owner.getSymbolicRegister(r);
        f.row("callback-taint", f.inst.isTainted(), installed->isTainted);
        if (a == 0) {
          f.inst.setAddress(0x600);
          f.inst.setDisassembly("callback metadata");
        }
        if (a == 1) installed->isTainted = true;
        if (a == 2) f.inst.setTaint(!c);
        if (a == 3) owner.createSymbolicVolatileExpression(f.inst, ast->bv(7, 8), "nested");
      }, &f.token));
      f.attempt([&] { return f.ctx.createSymbolicRegisterExpression(f.inst, f.input, reg, "metadata"); });
      if (a == 3) {
        f.result->setComment("after-alias");
        f.result->isTainted = true;
        for (unsigned i = 0; i < f.inst.symbolicExpressions.size(); ++i) {
          auto e = f.inst.symbolicExpressions[i];
          f.row("alias", i, e == f.result, quoted(e->getComment()), e->isTainted);
        }
      }
      f.row("instruction-taint", f.inst.isTainted());
      f.state(reg);
    }
    f.out << ']';
    result = f.out.str();
  } catch (const std::exception& e) { result = "[[\"fixture-error\"," + quoted(e.what()) + "]]"; }
  return result.c_str();
}
