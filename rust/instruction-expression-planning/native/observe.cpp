// Characterization transport only; production Rust never loads this library.
#include <algorithm>
#include <iomanip>
#include <sstream>
#include <string>
#include <vector>
#include <triton/context.hpp>

namespace {
using namespace triton;
using namespace triton::arch;
using namespace triton::arch::arm;
using namespace triton::callbacks;
using engines::symbolic::SharedSymbolicExpression;

std::string quoted(const std::string& value) {
  std::ostringstream out;
  out << '"';
  for (unsigned char ch : value) {
    if (ch == '"' || ch == '\\') out << '\\' << ch;
    else if (ch < 32) out << "\\u" << std::hex << std::setw(4) << std::setfill('0') << unsigned(ch) << std::dec;
    else out << ch;
  }
  out << '"';
  return out.str();
}

struct Fixture {
  Context ctx;
  Instruction inst;
  std::ostringstream out;
  bool first = true;
  int token = 0;
  std::vector<SharedSymbolicExpression> retained;
  ast::SharedAbstractNode input;
  SharedSymbolicExpression result;
  engines::symbolic::SharedSymbolicVariable source_variable;
  explicit Fixture(unsigned arch) : ctx(arch ? ARCH_AARCH64 : ARCH_ARM32) {
    out << '[' << std::boolalpha;
    inst.setAddress(0x400);
    inst.setDisassembly("fixture write");
  }
  template <class... T> void row(const char* label, const T&... values) {
    if (!first) out << ',';
    first = false;
    out << '[' << quoted(label);
    ((out << ',' << values), ...);
    out << ']';
  }
  Register base() { return ctx.getRegister(ctx.getArchitecture() == ARCH_ARM32 ? "r0" : "x0"); }
  Register small() {
    if (ctx.getArchitecture() == ARCH_AARCH64) return ctx.getRegister("h0");
    auto r = base();
    return Register(r.getId(), "low-byte", r.getParent(), 7, 0, true);
  }
  Register target(unsigned kind) {
    const char* a64[] = {"x0", "w0", "q0", "d0", "s0", "h0", "b0", "v0", "xzr", "wzr", "c"};
    const char* arm[] = {"r0", "r1", "sp", "pc", "c", "n", "z", "apsr"};
    if (kind == 11) return Register();
    if (ctx.getArchitecture() == ARCH_AARCH64) return ctx.getRegister(a64[kind]);
    if (kind < 8) return ctx.getRegister(arm[kind]);
    auto r = base();
    return Register(r.getId(), kind == 8 ? "low-byte" : kind == 9 ? "high-byte" : "low-word",
                    r.getParent(), kind == 8 ? 7 : 15, kind == 9 ? 8 : 0, true);
  }
  void expression(const char* label, const SharedSymbolicExpression& e) {
    if (!e) { row(label, -1); return; }
    auto n = e->getAst();
    row(label, e->getId(), unsigned(e->getType()), quoted(e->getOriginRegister().getName()),
        quoted(e->getComment()), e->getAddress(), quoted(e->getDisassembly()),
        n->evaluate(), n->getBitvectorSize(), n->isSymbolized(), e->isTainted);
    for (unsigned rep = 0; rep < 3; ++rep) {
      ctx.setAstRepresentationMode(static_cast<ast::representations::mode_e>(rep));
      std::ostringstream text;
      text << n;
      row("print", quoted(label), e->getId(), rep, quoted(text.str()));
    }
    ctx.setAstRepresentationMode(ast::representations::SMT_REPRESENTATION);
  }
  void state(const Register& reg) {
    row("state", inst.getLoadAccess().size(), inst.getReadRegisters().size(), inst.getReadImmediates().size(),
        inst.getStoreAccess().size(), inst.getWrittenRegisters().size(), inst.symbolicExpressions.size());
    for (const auto& e : inst.symbolicExpressions) expression("attached", e);
    for (const auto& e : inst.getWrittenRegisters()) {
      row("written", quoted(e.first.getName()), e.first.getShiftType(), e.first.getShiftImmediate(),
          e.second->evaluate(), e.second->getBitvectorSize(), e.second == input);
    }
    if (reg.getId() != ID_REG_INVALID) {
      try {
        auto owner = ctx.getSymbolicRegister(reg);
        row("owner", owner ? int(owner->getId()) : -1, result && owner == result);
        if (owner) expression("owned", owner);
        row("physical", ctx.getConcreteRegisterValue(ctx.getParentRegister(reg), false));
      } catch (const std::exception& e) { row("owner-error", quoted(e.what())); }
    }
    auto live = ctx.getSymbolicExpressions();
    std::vector<usize> ids;
    for (const auto& e : live) ids.push_back(e.first);
    std::sort(ids.begin(), ids.end());
    for (auto id : ids) row("live", id);
    auto next = ctx.newSymbolicExpression(ctx.getAstContext()->bv(0, 8), "probe");
    row("next-id", next->getId());
  }
  template <class F> void attempt(F operation) {
    try {
      result = operation();
      expression("result", result);
      row("returned-input", result->getAst() == input);
    } catch (const std::exception& e) { row("error", quoted(e.what())); }
  }
  void seed(const Register& reg, bool symbolic) {
    if (reg.getId() == ID_REG_INVALID) return;
    auto parent = ctx.getParentRegister(reg);
    ctx.setConcreteRegisterValue(parent, uint512(0x1122334455667788ULL) & parent.getMaxValue(), false);
    if (symbolic && parent.isMutable()) ctx.symbolizeRegister(parent, "old-parent");
  }
  ast::SharedAbstractNode source(unsigned width, bool symbolic) {
    auto ast = ctx.getAstContext();
    auto value = uint512(0x5a) & ((uint512(1) << width) - 1);
    if (!symbolic) return ast->bv(value, width);
    source_variable = ctx.newSymbolicVariable(width, "source");
    auto n = ast->variable(source_variable);
    ctx.setConcreteVariableValue(source_variable, value);
    return n;
  }
  void register_case(unsigned kind, unsigned node_kind, unsigned flags) {
    auto reg = target(kind);
    seed(reg, flags & 2);
    ctx.setMode(modes::AST_OPTIMIZATIONS, flags & 1);
    if (flags & 2) { reg.setShiftType(ID_SHIFT_LSL); reg.setShiftValue(3); }
    unsigned bits = kind == 11 ? 32 : reg.getBitSize();
    unsigned parent_bits = kind == 11 ? 32 : ctx.getParentRegister(reg).getBitSize();
    unsigned width = node_kind == 2 ? (bits == 1 ? 2 : bits - 1) : node_kind == 3 ? parent_bits + 1 : bits;
    input = source(width, node_kind == 1);
    row("destination", quoted(reg.getName()), bits, parent_bits, reg.isMutable());
    attempt([&] { return ctx.createSymbolicRegisterExpression(inst, input, reg, "register comment"); });
    state(reg);
  }
  void volatile_case(unsigned kind, unsigned optimize, unsigned prepopulate) {
    auto ast = ctx.getAstContext();
    if (prepopulate) {
      inst.setAddress(0x300);
      ctx.createSymbolicVolatileExpression(inst, ast->bv(9, 8), "previous");
      inst.setAddress(0x400);
    }
    ctx.setMode(modes::AST_OPTIMIZATIONS, optimize);
    input = source(kind == 6 ? 512 : 8, kind == 1);
    if (kind == 2) input = ast->zx(8, input);
    if (kind == 3) input = ast->sx(8, ast->bv(0x80, 8));
    if (kind == 4) input = ast->zx(8, ast->sx(8, ast->bv(0x80, 8)));
    if (kind == 5) input = ast->zx(8, source(8, true));
    if (kind == 7) {
      auto owner = ctx.newSymbolicExpression(input, "outside");
      retained.push_back(owner);
      input = ast->zx(8, ast->reference(owner));
    }
    const std::string comment("unicode \xc3\xa9\0tail", 15);
    attempt([&] { return ctx.createSymbolicVolatileExpression(inst, input, comment); });
    state(Register());
  }
  void callback_case(unsigned action, unsigned destination, unsigned prepopulate) {
    auto ast = ctx.getAstContext();
    auto reg = destination == 0 ? base() : destination == 1 ? small() : ctx.getRegister(ctx.getArchitecture() == ARCH_AARCH64 ? "xzr" : "c");
    seed(reg, false);
    if (prepopulate) ctx.createSymbolicVolatileExpression(inst, ast->bv(9, 8), "previous");
    input = source(reg.getBitSize(), action == 8);
    ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback([&](Context&, const Register& r) {
      row("get-hook", quoted(r.getName()));
      if (action == 6) throw std::runtime_error("parent read failure");
    }, &token));
    ctx.addCallback(SET_CONCRETE_REGISTER_VALUE, setConcreteRegisterValueCallback([&](Context& owner, const Register& r, const uint512& value) {
      auto installed = owner.getSymbolicRegister(r);
      row("set-hook", quoted(r.getName()), value, installed ? int(installed->getId()) : -1,
          owner.getConcreteRegisterValue(r, false), inst.getWrittenRegisters().size(), inst.symbolicExpressions.size());
      if (action == 1) throw std::runtime_error("register write failure");
      if (action == 2 || action == 7) retained.push_back(owner.newSymbolicExpression(ast->bv(7, 8), "callback"));
      if (action == 3) owner.createSymbolicVolatileExpression(inst, ast->bv(7, 8), "nested");
      if (action == 4) owner.setConcreteRegisterValue(r, 0, false);
      if (action == 5) { auto dead = owner.newSymbolicExpression(ast->bv(7, 8), "expired"); }
      if (action == 7) throw std::runtime_error("write failure after allocation");
      if (action == 8) owner.setConcreteVariableValue(source_variable, 1);
      if (action == 9) owner.symbolizeRegister(r, "replacement");
      if (action == 10) {
        owner.removeSymbolicExpression(installed);
        // Without a previous tail, retain one eligible callback expression.
        if (!prepopulate) retained.push_back(owner.newSymbolicExpression(ast->bv(7, 8), "survivor"));
      }
    }, &token));
    attempt([&] { return ctx.createSymbolicRegisterExpression(inst, input, reg, "outer"); });
    state(reg);
    // Dispatch flags belong to read callbacks; this probe exposes sticky GET failure.
    try { row("get-probe", ctx.getConcreteRegisterValue(ctx.getParentRegister(reg))); }
    catch (const std::exception& e) { row("get-probe-error", quoted(e.what())); }
    if (action == 1 || action == 7) {
      try {
        ctx.setConcreteRegisterValue(ctx.getParentRegister(reg), 1);
        row("set-probe", ctx.getConcreteRegisterValue(ctx.getParentRegister(reg), false));
      } catch (const std::exception& e) { row("set-probe-error", quoted(e.what())); }
    }
  }
  void failure_case(unsigned kind, unsigned optimize) {
    auto ast = ctx.getAstContext();
    ctx.setMode(modes::AST_OPTIMIZATIONS, optimize);
    auto reg = base();
    seed(reg, false);
    input = ast->bv(0x5a, 8);
    attempt([&]() -> SharedSymbolicExpression {
      if (kind == 0) { Context empty; return empty.createSymbolicVolatileExpression(inst, input, ""); }
      if (kind == 1) { Context empty; return empty.createSymbolicRegisterExpression(inst, input, reg, ""); }
      if (kind == 2) return ctx.createSymbolicRegisterExpression(inst, input, Register(), "");
      if (kind == 3) {
        Context other(ctx.getArchitecture() == ARCH_ARM32 ? ARCH_AARCH64 : ARCH_ARM32);
        return ctx.createSymbolicRegisterExpression(inst, input, other.getRegister(ctx.getArchitecture() == ARCH_ARM32 ? "x0" : "r0"), "");
      }
      if (kind == 4) {
        // Optimized native null nodes dereference before validation, outside this domain.
        ctx.setMode(modes::AST_OPTIMIZATIONS, false);
        return ctx.createSymbolicVolatileExpression(inst, nullptr, "");
      }
      if (kind == 5) {
        auto short_reg = Register(reg.getId(), "odd-size", reg.getParent(), 23, 0, true);
        return ctx.createSymbolicRegisterExpression(inst, ast->bv(1, 24), short_reg, "");
      }
      return ctx.createSymbolicVolatileExpression(inst, ast->equal(input, input), "logical");
    });
    state(reg);
  }
  void sequence_case(unsigned action, unsigned optimize, unsigned prepopulate) {
    auto ast = ctx.getAstContext();
    auto reg = base();
    seed(reg, false);
    if (prepopulate) ctx.createSymbolicVolatileExpression(inst, ast->bv(9, 8), "previous");
    ctx.setMode(modes::AST_OPTIMIZATIONS, optimize);
    input = source(reg.getBitSize(), false);
    attempt([&] { return ctx.createSymbolicRegisterExpression(inst, input, reg, "first"); });
    auto first_owner = ctx.getSymbolicRegister(reg);
    inst.setAddress(0x500);
    inst.setDisassembly("second write");
    if (action == 0) attempt([&] { return ctx.createSymbolicRegisterExpression(inst, input, reg, "second"); });
    if (action == 1) attempt([&] { return ctx.createSymbolicVolatileExpression(inst, input, "second"); });
    if (action == 2) {
      ctx.concretizeRegister(reg);
      row("after-concretize", first_owner->getId(), first_owner->getAst()->evaluate(), ctx.getSymbolicRegister(reg) != nullptr);
      attempt([&] { return ctx.createSymbolicRegisterExpression(inst, input, reg, "second"); });
    }
    if (action == 3) {
      ctx.removeSymbolicExpression(first_owner);
      row("after-remove", first_owner->getId(), ctx.isSymbolicExpressionExists(first_owner->getId()), inst.symbolicExpressions.front() == first_owner);
      attempt([&] { return ctx.createSymbolicVolatileExpression(inst, input, "second"); });
    }
    row("first-still-owned", first_owner == ctx.getSymbolicRegister(reg));
    state(reg);
  }
};
}

extern "C" __declspec(dllexport) const char* observe_instruction_expression(unsigned arch, unsigned family, unsigned a, unsigned b, unsigned c) {
  static thread_local std::string result;
  try {
    Fixture f(arch);
    if (family == 0) f.register_case(a, b, c);
    if (family == 1) f.volatile_case(a, b, c);
    if (family == 2) f.callback_case(a, b, c);
    if (family == 3) f.failure_case(a, b);
    if (family == 4) f.sequence_case(a, b, c);
    f.out << ']';
    result = f.out.str();
  } catch (const std::exception& e) { result = "[[\"fixture-error\"," + quoted(e.what()) + "]]"; }
  return result.c_str();
}
