// Native characterization only; production Rust never loads this library.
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
const unsigned counts[] = {0, 1, 7, 8, 31, 32, 33, 63, 64, 65, 255, 256, 0xffffffffu};
const unsigned destinations[] = {8, 16, 32, 64};
const int lanes[] = {-2, -1, 0, 1, 2, 0x7fffffff};

struct Fixture {
  Context ctx;
  std::ostringstream out;
  bool first = true;
  int token = 0;
  explicit Fixture(unsigned arch) : ctx(arch ? ARCH_AARCH64 : ARCH_ARM32) {
    out << '[' << std::boolalpha;
    ctx.setConcreteRegisterValue(base(), value(), false);
    ctx.setConcreteRegisterValue(aux(), 3, false);
    if (!arch) ctx.setConcreteRegisterValue(ctx.getRegister("c"), 1, false);
  }
  const Register& base() { return ctx.getRegister(ctx.getArchitecture() == ARCH_ARM32 ? "r0" : "x0"); }
  const Register& aux() { return ctx.getRegister(ctx.getArchitecture() == ARCH_ARM32 ? "r1" : "x1"); }
  uint512 value() { return base().getBitSize() == 32 ? uint512(0x81234581u) : uint512(0x8123456789abcd81ull); }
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
      row("print", rep, std::quoted(printed.str()));
    }
    ctx.setAstRepresentationMode(ast::representations::SMT_REPRESENTATION);
  }
  template <class F> ast::SharedAbstractNode attempt(const char* label, F operation) {
    try { auto n = operation(); node(label, n); return n; }
    catch (const std::exception& error) { row(label, std::quoted(error.what())); return nullptr; }
  }
  void symbolic(unsigned mode) {
    ctx.setMode(modes::SYMBOLIZE_INDEX_ROTATION, (mode & 2) != 0);
    if (mode & 1) {
      ctx.symbolizeRegister(base(), "base");
      ctx.symbolizeRegister(aux(), "count");
      if (ctx.getArchitecture() == ARCH_ARM32) ctx.symbolizeRegister(ctx.getRegister("c"), "carry");
    }
  }
  void update(const ast::SharedAbstractNode& retained, unsigned mode) {
    if (!retained || !(mode & 1)) return;
    auto b = ctx.getSymbolicRegister(base());
    auto a = ctx.getSymbolicRegister(aux());
    ctx.setConcreteVariableValue(ctx.getSymbolicVariable(0), 0x12345678u);
    ctx.setConcreteVariableValue(ctx.getSymbolicVariable(1), 257);
    if (ctx.getArchitecture() == ARCH_ARM32) ctx.setConcreteVariableValue(ctx.getSymbolicVariable(2), 0);
    ctx.concretizeRegister(base());
    ctx.concretizeRegister(aux());
    node("retained", retained);
  }
  void shift(unsigned type, unsigned count, unsigned mode) {
    ctx.setConcreteRegisterValue(aux(), counts[count], false);
    symbolic(mode);
    auto reg = base();
    reg.setShiftType(static_cast<shift_e>(type));
    reg.setShiftValue(counts[count]);
    reg.setShiftValue(aux().getId());
    update(attempt("node", [&] { return ctx.getRegisterAst(reg); }), mode);
  }
  void extend(unsigned type, unsigned destination, unsigned count) {
    const unsigned mode = count / 13;
    count %= 13;
    symbolic(mode);
    auto reg = base();
    reg.setExtendType(static_cast<extend_e>(type + 1));
    try { reg.setExtendedSize(destinations[destination]); }
    catch (const std::exception& error) { row("setup", std::quoted(error.what()), reg.getExtendSize()); return; }
    reg.setShiftValue(counts[count]);
    update(attempt("node", [&] { return ctx.getRegisterAst(reg); }), mode);
  }
  void vector(unsigned arrangement, unsigned lane, unsigned symbolic_flag) {
    auto reg = ctx.getArchitecture() == ARCH_ARM32 ? base() : ctx.getRegister("q0");
    const uint512 v = (uint512(0x0123456789abcdefull) << 64) | uint512(0xfedcba9876543281ull);
    const uint512 mask = (uint512(1) << reg.getBitSize()) - 1;
    ctx.setConcreteRegisterValue(reg, v & mask, false);
    if (symbolic_flag) ctx.symbolizeRegister(reg, "vector");
    reg.setVASType(static_cast<vas_e>(arrangement));
    reg.setVectorIndex(lanes[lane]);
    row("properties", reg.getVASSize(), reg.getVectorIndex());
    auto retained = attempt("node", [&] { return ctx.getRegisterAst(reg); });
    if (retained && symbolic_flag) {
      ctx.setConcreteVariableValue(ctx.getSymbolicVariable(0), 0x12345678u);
      ctx.concretizeRegister(reg);
      node("retained", retained);
    }
  }
  void priority(unsigned choice, unsigned count, unsigned symbolic_flag) {
    symbolic(symbolic_flag);
    auto reg = base();
    reg.setVASType(ID_VAS_1B);
    reg.setVectorIndex(0);
    if (choice != 2) {
      reg.setShiftType(ID_SHIFT_LSL);
      reg.setShiftValue(counts[count]);
    }
    if (choice == 0) {
      reg.setExtendType(ID_EXTEND_SXTB);
      reg.setExtendedSize(base().getBitSize());
    }
    update(attempt("node", [&] { return ctx.getRegisterAst(reg); }), symbolic_flag);
  }
  void immediate(unsigned type, unsigned size, unsigned count) {
    Immediate imm(0x81, 1u << size);
    imm.setShiftType(static_cast<shift_e>(type));
    imm.setShiftValue(counts[count]);
    imm.setShiftValue(aux().getId());
    attempt("node", [&] { return ctx.getImmediateAst(imm); });
  }
  void callbacks(unsigned kind, unsigned action, unsigned symbolic_flag) {
    symbolic(symbolic_flag);
    auto reg = base();
    reg.setShiftValue(aux().getId());
    reg.setShiftValue(1u);
    reg.setShiftType(kind == 0 ? ID_SHIFT_LSL_REG : kind == 1 ? ID_SHIFT_RRX : ID_SHIFT_LSL);
    ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback(
      [this, action](Context& owner, const Register& read) {
        row("read", std::quoted(read.getName()), owner.getConcreteRegisterValue(read, false));
        const bool primary = read.getId() == base().getId();
        if (action == 1 && !primary) owner.setConcreteRegisterValue(base(), 0x12345678u, false);
        if (action == 4 && primary && !owner.isRegisterSymbolized(base())) owner.symbolizeRegister(base(), "hook");
        if (action == 5 && primary) owner.concretizeRegister(base());
        if (action == 6 && !primary && owner.isRegisterSymbolized(base()))
          owner.setConcreteVariableValue(owner.getSymbolicVariable(0), 0x12345678u);
        if (action == 7 && !primary) owner.concretizeRegister(base());
        if ((action == 2 && !primary) || (action == 3 && primary)) throw std::runtime_error("operand read failure");
      }, &token));
    attempt("node", [&] { return ctx.getRegisterAst(reg); });
    attempt("second", [&] { return ctx.getRegisterAst(reg); });
    row("physical", ctx.getConcreteRegisterValue(base(), false), ctx.getConcreteRegisterValue(aux(), false));
  }
  void boundary(unsigned which) {
    auto reg = base();
    if (which < 3) {
      reg.setShiftType(ID_SHIFT_LSL_REG);
      reg.setShiftValue(which == 0 ? ID_REG_INVALID : which == 1 ? ctx.getRegister(ctx.getArchitecture() == ARCH_ARM32 ? "c" : "n").getId() :
          ctx.getRegister(ctx.getArchitecture() == ARCH_ARM32 ? "r1" : "w1").getId());
      attempt("node", [&] { return ctx.getRegisterAst(reg); });
    }
    else if (which == 3) {
      Immediate imm(0x81, 1);
      imm.setShiftType(ID_SHIFT_LSL_REG);
      imm.setShiftValue(aux().getId());
      attempt("node", [&] { return ctx.getImmediateAst(imm); });
    }
    else if (which == 4) attempt("node", [&] { return ctx.getRegisterAst(Register()); });
    else if (which == 5) {
      reg.setExtendType(ID_EXTEND_SXTB);
      attempt("node", [&] { return ctx.getRegisterAst(reg); });
    }
    else {
      Immediate imm(0x81, 1);
      imm.setExtendType(ID_EXTEND_SXTB);
      imm.setExtendedSize(64);
      imm.setVASType(ID_VAS_1B);
      imm.setVectorIndex(2);
      imm.setSubtracted(true);
      if (which == 7) { imm.setShiftType(ID_SHIFT_LSL); imm.setShiftValue(1u); }
      attempt("node", [&] { return ctx.getImmediateAst(imm); });
    }
  }
  void lea(unsigned which, unsigned symbolic_flag, unsigned entry) {
    symbolic(symbolic_flag);
    auto b = base(), i = aux();
    auto& decorated = which == 0 || which == 2 ? b : i;
    if (which < 2) { decorated.setShiftType(ID_SHIFT_LSL); decorated.setShiftValue(1u); }
    else { decorated.setExtendType(ID_EXTEND_SXTB); decorated.setExtendedSize(which == 2 ? base().getBitSize() : 8); }
    MemoryAccess mem(8192, 4);
    mem.setBaseRegister(b);
    mem.setIndexRegister(i);
    mem.setScale(Immediate(4, base().getSize()));
    mem.setDisplacement(Immediate(8, base().getSize()));
    mem.setLeaAst(ctx.getAstContext()->bv(77, base().getBitSize()));
    try {
      if (entry) ctx.initLeaAst(mem, false);
      else ctx.getSymbolicEngine()->initLeaAst(mem, false);
      node("node", mem.getLeaAst());
    }
    catch (const std::exception& error) { row("node", std::quoted(error.what())); }
    row("memory", mem.getAddress(), mem.getLeaAst()->evaluate(), mem.getLeaAst()->getBitvectorSize());
  }
  void decoded(unsigned index) {
    const unsigned char arm[][4] = {{0x71,0x02,0xa0,0xe1},{0x61,0x00,0xa0,0xe1},{0x82,0x01,0x81,0xe0}};
    const unsigned char a64[][4] = {{0x20,0xc0,0x22,0x8b},{0x2a,0x3c,0x04,0x0e},{0x20,0x0c,0x02,0x8b}};
    Instruction inst;
    inst.setOpcode(ctx.getArchitecture() == ARCH_ARM32 ? arm[index] : a64[index], 4);
    ctx.disassembly(inst);
    row("decode", std::quoted(inst.getDisassembly()));
    for (const auto& op : inst.operands) {
      if (op.getType() == OP_REG) {
        const auto& reg = op.getConstRegister();
        row("operand", std::quoted(reg.getName()), reg.getShiftType(), reg.getExtendType(), reg.getVASSize(), reg.getVectorIndex());
        attempt("node", [&] { return ctx.getRegisterAst(reg); });
      }
      else if (op.getType() == OP_IMM) attempt("node", [&] { return ctx.getImmediateAst(op.getConstImmediate()); });
    }
  }
};
}

extern "C" __declspec(dllexport) const char* observe_operand_ast(
    unsigned arch, unsigned family, unsigned a, unsigned b, unsigned c) {
  static thread_local std::string result;
  try {
    Fixture f(arch);
    switch (family) {
      case 0: f.shift(a, b, c); break;
      case 1: f.extend(a, b, c); break;
      case 2: f.vector(a, b, c); break;
      case 3: f.priority(a, b, c); break;
      case 4: f.immediate(a, b, c); break;
      case 5: f.callbacks(a, b, c); break;
      case 6: f.decoded(a); break;
      case 7: f.boundary(a); break;
      case 8: f.lea(a, b, c); break;
      default: throw std::logic_error("unknown fixture family");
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
