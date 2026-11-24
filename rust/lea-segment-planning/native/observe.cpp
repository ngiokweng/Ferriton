// Characterization transport only; production Rust never loads this observer.
#include <iomanip>
#include <sstream>
#include <stdexcept>
#include <string>
#include <triton/context.hpp>

namespace {
using namespace triton;
using namespace triton::arch;
using namespace triton::callbacks;

template <class T> std::string decimal(const T& value) {
  std::ostringstream text;
  text << value;
  return text.str();
}

struct Fixture {
  Context ctx;
  unsigned shape, entry, flags, effect;
  Register base, index, segment;
  MemoryAccess mem;
  ast::SharedAbstractNode sentinel, held, variable_anchor;
  engines::symbolic::SharedSymbolicVariable variable;
  std::ostringstream out;
  bool first = true, armed = true;
  int tokens[3] = {};

  Fixture(unsigned arch, unsigned s, unsigned e, unsigned f, unsigned a, unsigned x, unsigned sym)
      : ctx(arch ? ARCH_AARCH64 : ARCH_ARM32), shape(s), entry(e), flags(f), effect(x),
        base(ctx.getRegister(arch ? (s == 6 ? "w0" : "x0") : "r0")),
        index(ctx.getRegister(arch ? (s == 6 ? "w1" : "x1") : "r1")),
        segment(ctx.getRegister(arch ? (s == 7 || s == 9 ? "w2" : s == 8 ? "v2" : "x2") : "r2")),
        mem(a == 0 ? 0 : a == 1 ? 8192 : ~uint64(0), 4) {
    out << '[' << std::boolalpha;
    ctx.setConcreteRegisterValue(base, (f & 1) ? (uint512(1) << base.getBitSize()) - 32 : 19, false);
    ctx.setConcreteRegisterValue(index, 3, false);
    ctx.setConcreteRegisterValue(segment, 48, false);
    if (s == 2) segment = base;
    if (s == 3) segment = Register();
    if (s == 10) {
      Context foreign(arch ? ARCH_ARM32 : ARCH_AARCH64);
      segment = foreign.getRegister(arch ? "r2" : "x2");
    }
    if (sym) {
      variable = ctx.symbolizeRegister(segment, "segment");
      // Keep the fixture's variable alive even when a callback concretizes its register.
      variable_anchor = ctx.getAstContext()->variable(variable);
    }
    if (s != 1) {
      mem.setBaseRegister(base);
      auto idx = index;
      idx.setSubtracted((f & 4) != 0);
      mem.setIndexRegister(idx);
    }
    auto decorated = segment;
    if (s == 4) {
      decorated.setShiftType(arm::ID_SHIFT_LSL);
      decorated.setShiftValue(uint32(1));
    }
    if (s == 9) {
      decorated.setExtendType(arm::ID_EXTEND_UXTW);
      decorated.setExtendedSize(64);
    }
    mem.setSegmentRegister(decorated);
    mem.setScale(Immediate(2, s == 1 ? 1 : base.getSize()));
    mem.setDisplacement(Immediate(s == 1 ? ((f & 1) ? 240 : 16) : 8, s == 1 ? 1 : base.getSize()));
    if (f & 2) mem.setPcRelative(1024);
    if (s == 5) mem.setBits((f % 7), 0);
    sentinel = ctx.getAstContext()->bv(9, 8);
    mem.setLeaAst(sentinel);
    install();
  }

  template <class... T> void row(const char* label, const T&... values) {
    if (!first) out << ',';
    first = false;
    out << '[' << std::quoted(label);
    ((out << ',' << values), ...);
    out << ']';
  }

  uint512 physical(const Register& reg) {
    return !ctx.isRegisterValid(reg) ? uint512(0) : ctx.getConcreteRegisterValue(reg, false);
  }

  void install() {
    ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback(
        [this](Context& owner, const Register& reg) {
          row("read", std::quoted(reg.getName()), physical(reg));
          const bool at_segment = ctx.isRegisterValid(segment) && reg.getId() == segment.getId();
          if (at_segment && effect == 1) owner.setConcreteRegisterValue(segment, 80, false);
          if (at_segment && effect == 3) owner.setConcreteRegisterValue(base, 64, false);
          const bool fail = (effect == 2 && at_segment) || (effect == 4 && reg.getId() == base.getId()) ||
                            (effect == 5 && reg.getId() == index.getId());
          if (armed && fail) {
            armed = false;
            if (ctx.isRegisterValid(segment)) owner.setConcreteRegisterValue(segment, 80, false);
            throw std::runtime_error("segment register failure");
          }
        }, &tokens[0]));
    if (entry >= 4) {
      for (unsigned slot = 0; slot < entry - 3; ++slot) {
        ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback(
            [this, slot](Context&, const MemoryAccess&) { row("memory", slot); }, &tokens[slot + 1]));
      }
    }
  }

  void state(const char* label) {
    auto node = mem.getLeaAst();
    std::ostringstream text;
    text << node;
    std::string extension = "-";
    if (node->getType() == ast::BVADD_NODE && node->getChildren().size() == 2 &&
        node->getChildren()[1]->getType() == ast::SX_NODE) {
      std::ostringstream value;
      value << ast::getInteger<uint32>(node->getChildren()[1]->getChildren()[0]);
      extension = value.str();
    }
    row("state", std::quoted(label), mem.getAddress(), std::quoted(decimal(node->evaluate())),
        node->getBitvectorSize(), node->isSymbolized(), node == sentinel,
        std::quoted(extension), std::quoted(decimal(physical(base))), std::quoted(decimal(physical(index))),
        std::quoted(decimal(physical(segment))), ctx.isRegisterValid(segment) && bool(ctx.getSymbolicRegister(segment)),
        std::quoted(variable ? decimal(ctx.getConcreteVariableValue(variable)) : "0"),
        std::quoted(held ? decimal(held->evaluate()) : "0"), held && held->isSymbolized(), held && held == node,
        std::quoted(text.str()), std::quoted(decimal(node->getHash())), node->getLevel());
  }

  void attempt(const char* label) {
    try {
      if (entry < 2) ctx.initLeaAst(mem, (entry & 1) != 0);
      else if (entry < 4) ctx.getSymbolicEngine()->initLeaAst(mem, (entry & 1) != 0);
      else row("value", ctx.getConcreteMemoryValue(mem));
      row("status", std::quoted(label), std::quoted("ok"));
    }
    catch (const std::exception& error) { row("status", std::quoted(label), std::quoted(error.what())); }
    state(label);
  }

  std::string run() {
    state("before");
    attempt("first");
    held = mem.getLeaAst();
    if (variable) ctx.setConcreteVariableValue(variable, 97);
    state("updated");
    attempt("retry");
    out << ']';
    return out.str();
  }
};
}

extern "C" __declspec(dllexport) const char* observe_lea_segment(
    unsigned arch, unsigned shape, unsigned entry, unsigned flags, unsigned address, unsigned effect, unsigned symbolic) {
  static thread_local std::string result;
  try { result = Fixture(arch, shape, entry, flags, address, effect, symbolic).run(); }
  catch (const std::exception& error) { result = std::string("observer failure: ") + error.what(); }
  return result.c_str();
}
