// Native characterization only: production Rust never calls this observer.
#include <iomanip>
#include <sstream>
#include <stdexcept>
#include <string>
#include <triton/context.hpp>

namespace {
using namespace triton;
using namespace triton::arch;
using namespace triton::callbacks;

struct Fixture {
  Context ctx;
  std::ostringstream out;
  bool first = true;
  int tokens[3] = {};

  explicit Fixture(unsigned arch) : ctx(arch ? ARCH_AARCH64 : ARCH_ARM32) {
    out << '[' << std::boolalpha;
    ctx.setConcreteRegisterValue(base(), 256, false);
    ctx.setConcreteRegisterValue(index(), 3, false);
  }

  const Register& base() { return ctx.getRegister(ctx.getArchitecture() == ARCH_ARM32 ? "r0" : "x0"); }
  const Register& index() { return ctx.getRegister(ctx.getArchitecture() == ARCH_ARM32 ? "r1" : "x1"); }

  template <class... T> void row(const char* label, const T&... values) {
    if (!first) out << ',';
    first = false;
    out << '[' << std::quoted(label);
    ((out << ',' << values), ...);
    out << ']';
  }

  template <class F> void attempt(const char* label, F operation) {
    try { row(label, operation()); }
    catch (const std::exception& error) { row(label, std::quoted(error.what())); }
  }

  MemoryAccess memory(uint64 address, unsigned model = 0) {
    MemoryAccess mem(address, 4);
    mem.setBaseRegister(base());
    auto idx = index();
    idx.setSubtracted((model & 1) != 0);
    mem.setIndexRegister(idx);
    const auto bytes = base().getSize();
    mem.setScale(Immediate(4, bytes));
    mem.setDisplacement(Immediate(8, bytes));
    if (model & 2) mem.setPcRelative(1024);
    return mem;
  }

  void state(const char* label, const MemoryAccess& mem) {
    auto lea = mem.getLeaAst();
    row(label, mem.getAddress(), lea ? lea->evaluate() : uint512(0),
        lea ? lea->getBitvectorSize() : 0u, lea && lea->isSymbolized());
  }

  void register_trace(bool fail = false) {
    ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback(
        [this, fail](Context& owner, const Register& reg) {
          row("register", std::quoted(reg.getName()), owner.getConcreteRegisterValue(reg, false));
          if (fail) throw std::runtime_error("lea register failure");
        }, &tokens[2]));
  }

  void init(unsigned entry, unsigned address, unsigned model) {
    auto mem = memory(address == 0 ? 0 : address == 1 ? 8192 : ~uint64(0), model);
    const auto initialize = [&] {
      if (entry < 2) ctx.initLeaAst(mem, (entry & 1) != 0);
      else ctx.getSymbolicEngine()->initLeaAst(mem, (entry & 1) != 0);
    };
    initialize();
    state("initial", mem);
    auto retained = mem.getLeaAst();
    ctx.setConcreteRegisterValue(base(), 512, false);
    ctx.setConcreteRegisterValue(index(), 5, false);
    initialize();
    state("second", mem);
    row("retained", retained->evaluate(), retained != mem.getLeaAst());
  }

  void refresh(unsigned hooks, unsigned lea, unsigned flags) {
    auto mem = memory((flags & 2) ? 0 : 8192);
    if (lea) ctx.initLeaAst(mem);
    auto retained = mem.getLeaAst();
    ctx.setConcreteMemoryValue(mem.getAddress(), 90, false);
    ctx.setConcreteMemoryValue(540, 170, false);
    ctx.setConcreteMemoryValue(800, 187, false);
    register_trace();
    for (unsigned i = 0; i < hooks; ++i) {
      ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback(
          [this, i](Context& owner, const MemoryAccess& cell) {
            state(i == 0 ? "hook0" : "hook1", cell);
            owner.setConcreteRegisterValue(base(), 512 + i * 256, false);
            owner.setConcreteRegisterValue(index(), 5 + i, false);
          }, &tokens[i]));
    }
    attempt("read", [&] { return ctx.getConcreteMemoryValue(mem, (flags & 1) != 0); });
    state("after", mem);
    row("retained", retained ? retained->evaluate() : uint512(0), retained != mem.getLeaAst());
  }

  void failure(unsigned stage, unsigned second_hook, unsigned repeat) {
    auto mem = memory(8192);
    ctx.initLeaAst(mem);
    auto retained = mem.getLeaAst();
    ctx.setConcreteMemoryValue(mem.getAddress(), 90, false);
    register_trace(stage == 1);
    ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback(
        [this, stage](Context& owner, const MemoryAccess& cell) {
          state("hook0", cell);
          owner.setConcreteRegisterValue(base(), 512, false);
          if (stage == 0) throw std::runtime_error("lea memory failure");
        }, &tokens[0]));
    if (second_hook) {
      ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback(
          [this](Context&, const MemoryAccess& cell) { state("hook1", cell); }, &tokens[1]));
    }
    attempt("read", [&] { return ctx.getConcreteMemoryValue(mem); });
    state("after", mem);
    if (repeat) {
      attempt("retry", [&] { return ctx.getConcreteMemoryValue(mem); });
      attempt("register-retry", [&] { return ctx.getConcreteRegisterValue(base()); });
    }
    row("retained", retained->evaluate(), retained != mem.getLeaAst());
  }

  void symbolic(unsigned replace, unsigned force, unsigned address) {
    auto variable = ctx.symbolizeRegister(base(), "base");
    auto mem = memory(address ? 8192 : 0);
    ctx.initLeaAst(mem);
    auto retained = mem.getLeaAst();
    state("initial", mem);
    if (replace) ctx.setConcreteRegisterValue(base(), 512, false);
    else ctx.setConcreteVariableValue(variable, 512);
    state("live", mem);
    ctx.getSymbolicEngine()->initLeaAst(mem, force != 0);
    state("rebuilt", mem);
    row("retained", retained->evaluate(), retained->isSymbolized(), retained != mem.getLeaAst());
  }

  void boundary(unsigned kind, unsigned force) {
    if (kind == 0) {
      Context empty;
      auto mem = memory(8192);
      attempt("unconfigured", [&] { empty.initLeaAst(mem, force != 0); return 0; });
      state("after", mem);
    }
    else if (kind == 1) {
      MemoryAccess mem;
      auto sentinel = ctx.getAstContext()->bv(7, 8);
      mem.setLeaAst(sentinel);
      ctx.getSymbolicEngine()->initLeaAst(mem, force != 0);
      state("zero-width", mem);
      row("same", sentinel == mem.getLeaAst());
    }
    else if (kind == 2) {
      auto mem = memory(8192);
      mem.setDisplacement(Immediate(8, 1));
      ctx.initLeaAst(mem, force != 0);
      state("base-width", mem);
    }
    else {
      MemoryAccess mem(8192, 4);
      mem.setDisplacement(Immediate(255, 1));
      ctx.initLeaAst(mem, force != 0);
      state("displacement-width", mem);
    }
  }

  void read_order(unsigned mutation, unsigned pc, unsigned symbolic_base) {
    if (symbolic_base) ctx.symbolizeRegister(base(), "base");
    auto mem = memory(8192, pc ? 2 : 0);
    ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback(
        [this, mutation](Context& owner, const Register& reg) {
          row("register", std::quoted(reg.getName()), owner.getConcreteRegisterValue(reg, false));
          if (reg.getId() == base().getId() && mutation != 1)
            owner.setConcreteRegisterValue(index(), 7, false);
          if (reg.getId() == index().getId() && mutation != 0)
            owner.setConcreteRegisterValue(base(), 512, false);
        }, &tokens[2]));
    ctx.initLeaAst(mem);
    state("after", mem);
    row("physical", ctx.getConcreteRegisterValue(base(), false),
        ctx.getConcreteRegisterValue(index(), false), ctx.isRegisterSymbolized(base()));
  }
};
}

extern "C" __declspec(dllexport) const char* observe_context_lea(
    unsigned arch, unsigned family, unsigned a, unsigned b, unsigned c) {
  static thread_local std::string result;
  try {
    Fixture f(arch);
    switch (family) {
      case 0: f.init(a, b, c); break;
      case 1: f.refresh(a, b, c); break;
      case 2: f.failure(a, b, c); break;
      case 3: f.symbolic(a, b, c); break;
      case 4: f.boundary(a, b); break;
      case 5: f.read_order(a, b, c); break;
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
