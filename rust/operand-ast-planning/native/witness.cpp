// Extend the frozen fixture without changing its original export or recording.
#include "observe.cpp"

extern "C" __declspec(dllexport) const char* observe_operand_ast_witness(
    unsigned arch, unsigned family, unsigned a, unsigned b, unsigned c) {
  static thread_local std::string result;
  try {
    Fixture f(arch);
    if (family == 0) {
      f.ctx.setConcreteRegisterValue(f.aux(), f.value(), false);
      f.ctx.setConcreteRegisterValue(f.ctx.getRegister(arch ? "x2" : "r2"), 0x80000003u, false);
      if (arch) f.ctx.setConcreteRegisterValue(f.ctx.getRegister("q1"), (uint512(1) << 96) | 0x89abcdefu, false);
      f.decoded(a);
    }
    else if (family == 1) {
      f.symbolic(c);
      auto reg = f.base();
      reg.setShiftType(a ? ID_SHIFT_RRX : ID_SHIFT_LSL_REG);
      reg.setShiftValue(f.aux().getId());
      f.ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback(
        [&f, b, a](Context& owner, const Register& read) {
          f.row("read", std::quoted(read.getName()), owner.getConcreteRegisterValue(read, false));
          if (read.getId() == f.base().getId()) return;
          if (b < 2) owner.setConcreteRegisterValue(read, a ? 0 : 5, false);
          if (b == 1) owner.symbolizeRegister(read, "hook-count");
          if (b == 2) owner.concretizeRegister(read);
        }, &f.token));
      f.attempt("node", [&] { return f.ctx.getRegisterAst(reg); });
      f.row("physical", f.ctx.getConcreteRegisterValue(f.base(), false),
            f.ctx.getConcreteRegisterValue(f.aux(), false));
    }
    else {
      f.ctx.setMode(modes::CONSTANT_FOLDING, (b & 1) != 0);
      f.ctx.setMode(modes::AST_OPTIMIZATIONS, (b & 2) != 0);
      f.ctx.setMode(modes::SYMBOLIZE_INDEX_ROTATION, (b & 4) != 0);
      if (a == 0) f.shift(ID_SHIFT_ROR_REG, 2, c | ((b & 4) ? 2 : 0));
      else if (a == 1) f.extend(4, 3, c * 13 + 1);
      else f.vector(ID_VAS_1B, 2, c);
    }
    f.out << ']';
    result = f.out.str();
  }
  catch (const std::exception& error) {
    std::ostringstream failure;
    failure << "{\"error\":" << std::quoted(error.what()) << '}';
    result = failure.str();
  }
  return result.c_str();
}
