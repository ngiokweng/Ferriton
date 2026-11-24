// Verification transport: append is bounded so native live-list traversal terminates.
#include <iomanip>
#include <sstream>
#include <stdexcept>
#include <triton/context.hpp>

namespace {
using namespace triton;
using namespace triton::arch;
using namespace triton::callbacks;

struct Probe : engines::symbolic::SymbolicEngine {
  explicit Probe(const engines::symbolic::SymbolicEngine& source) : SymbolicEngine(source) {}
  void counters(std::ostream& out) const { out << uniqueSymExprId << ',' << uniqueSymVarId; }
};

struct Fixture {
  Context ctx;
  ast::SharedAstContext held_ast;
  ast::SharedAbstractNode held_node;
  Register r0, r1;
  unsigned outer, target, duplicate, failure, nested, chain_left, chain_added = 0;
  int tokens[8] = {};
  bool armed = true, first = true;
  std::ostringstream out;

  Fixture(unsigned architecture, unsigned outer, unsigned target, unsigned duplicate,
          unsigned failure, unsigned nested, unsigned chain)
      : outer(outer), target(target), duplicate(duplicate), failure(failure), nested(nested), chain_left(chain) {
    if (architecture != 2) {
      ctx.setArchitecture(architecture ? ARCH_AARCH64 : ARCH_ARM32);
      r0 = ctx.getRegister(architecture ? "x0" : "r0");
      r1 = ctx.getRegister(architecture ? "x1" : "r1");
      ctx.setConcreteRegisterValue(r0, 19, false);
      ctx.setConcreteRegisterValue(r1, 23, false);
      ctx.setConcreteMemoryValue(uint64(0x1000), uint8(48), false);
      ctx.symbolizeRegister(r0, "seed-register");
      ctx.symbolizeMemory(MemoryAccess(0x1000, 1), "seed-memory");
      ctx.taintRegister(r0);
      ctx.taintMemory(0x1000);
    }
    held_ast = ctx.getAstContext();
    held_node = held_ast->bv(7, 8);
    out << '[';
  }

  void separator() { if (!first) out << ','; first = false; }

  void event(const char* label, unsigned token, unsigned kind) {
    separator();
    out << '[' << std::quoted(label) << ',' << token << ',' << kind << ']';
  }

  void install(unsigned kind, unsigned token) {
    // Added entries intentionally share one identity, while retaining different closures.
    auto identity = &tokens[token == 3 ? 2 : token];
    switch (kind) {
      case 0: ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback(
          [this, token, kind](Context&, const MemoryAccess&) { callback(token, kind); }, identity)); break;
      case 1: ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback(
          [this, token, kind](Context&, const Register&) { callback(token, kind); }, identity)); break;
      case 2: ctx.addCallback(SET_CONCRETE_MEMORY_VALUE, setConcreteMemoryValueCallback(
          [this, token, kind](Context&, const MemoryAccess&, const uint512&) { callback(token, kind); }, identity)); break;
      case 3: ctx.addCallback(SET_CONCRETE_REGISTER_VALUE, setConcreteRegisterValueCallback(
          [this, token, kind](Context&, const Register&, const uint512&) { callback(token, kind); }, identity)); break;
      case 4: ctx.addCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(
          [this, token, kind](Context&, const ast::SharedAbstractNode& node) {
            bool null_return = token == 0 && armed && failure == 2;
            callback(token, kind); return null_return ? nullptr : node;
          }, identity)); break;
    }
  }

  void callback(unsigned token, unsigned kind) {
    event("visit", token, kind);
    if ((token == 2 || token >= 6) && chain_left) {
      --chain_left;
      unsigned added = 6 + chain_added++;
      install(target, added);
      event("append", added, target);
    }
    if (token != 0 || !armed) return;
    armed = false;
    install(target, 2);
    event("append", 2, target);
    if (duplicate) { install(target, 3); event("append", 3, target); }
    if (nested) { invoke(target); event("nested-ok", 0, target); }
    if (failure == 1) throw std::runtime_error("registration callback failure");
  }

  void invoke(unsigned kind) {
    switch (kind) {
      case 0: ctx.getConcreteMemoryValue(uint64(0x1000)); break;
      case 1: ctx.getConcreteRegisterValue(r0); break;
      case 2: ctx.setConcreteMemoryValue(uint64(0x2000), uint8(71)); break;
      case 3: ctx.setConcreteRegisterValue(r1, 71); break;
      case 4: {
        auto result = ctx.processCallbacks(SYMBOLIC_SIMPLIFICATION, held_node);
        if (result != held_node) throw std::runtime_error("unexpected symbolic replacement");
        break;
      }
    }
  }

  void operate(const char* label, unsigned kind) {
    std::string status = "ok";
    try { invoke(kind); }
    catch (const std::exception& error) { status = error.what(); }
    separator();
    out << "{\"label\":" << std::quoted(label) << ",\"status\":" << std::quoted(status)
        << ",\"same_ast\":" << (held_ast == ctx.getAstContext())
        << ",\"held\":" << held_node->evaluate() << ",\"mask\":";
    unsigned mask = 0;
    for (unsigned i = 0; i < 12; ++i)
      if (ctx.isModeEnabled(static_cast<modes::mode_e>(i))) mask |= 1u << i;
    out << mask << ",\"physical\":[";
    if (ctx.getArchitecture() != ARCH_INVALID)
      out << ctx.getConcreteRegisterValue(r0, false) << ',' << ctx.getConcreteRegisterValue(r1, false)
          << ',' << unsigned(ctx.getConcreteMemoryValue(uint64(0x1000), false))
          << ',' << unsigned(ctx.getConcreteMemoryValue(uint64(0x2000), false));
    out << "],\"seeds\":[";
    if (ctx.getArchitecture() != ARCH_INVALID)
      out << ctx.getSymbolicRegister(r0)->getId() << ',' << ctx.getSymbolicMemory(uint64(0x1000))->getId();
    out << "],\"taint\":[";
    if (ctx.getArchitecture() != ARCH_INVALID)
      out << ctx.isRegisterTainted(r0) << ',' << ctx.isMemoryTainted(uint64(0x1000));
    out << "],\"next\":[";
    if (ctx.getArchitecture() != ARCH_INVALID) { Probe probe(*ctx.getSymbolicEngine()); probe.counters(out); }
    out << "]}";
  }
};
}

extern "C" __declspec(dllexport) const char* observe_callback_registration(
    unsigned arch, unsigned outer, unsigned target, unsigned duplicate,
    unsigned failure, unsigned nested, unsigned preexisting, unsigned chain) {
  static thread_local std::string result;
  try {
    Fixture f(arch, outer, target, duplicate, failure, nested, chain);
    f.install(outer, 0);
    f.install(outer, 1);
    if (preexisting && target != outer) { f.install(target, 4); f.install(target, 5); }
    f.operate("first", outer);
    f.operate("retry", outer);
    f.operate("target", target);
    f.operate("target-retry", target);
    f.out << ']';
    result = f.out.str();
  }
  catch (const std::exception& error) { result = std::string("\"fixture error: ") + error.what() + "\""; }
  return result.c_str();
}

extern "C" __declspec(dllexport) const char* observe_registration_lea(unsigned arch, unsigned failure) {
  static thread_local std::string result;
  try {
    Context ctx(arch ? ARCH_AARCH64 : ARCH_ARM32);
    auto base = ctx.getRegister(arch ? "x0" : "r0");
    ctx.setConcreteRegisterValue(base, 256, false);
    MemoryAccess mem(0, 1);
    mem.setBaseRegister(base);
    mem.setDisplacement(Immediate(8, base.getSize()));
    ctx.initLeaAst(mem);
    auto held = mem.getLeaAst();
    ctx.setConcreteMemoryValue(uint64(264), uint8(9), false);
    ctx.setConcreteMemoryValue(uint64(792), uint8(77), false);
    int tokens[4] = {};
    bool first = true, armed = true, added_armed = true;
    std::ostringstream out;
    out << '[';
    auto state = [&](const char* label, const MemoryAccess& cell) {
      if (!first) out << ','; first = false;
      out << '[' << std::quoted(label) << ',' << cell.getAddress() << ',' << cell.getLeaAst()->evaluate()
          << ',' << cell.getConstDisplacement().getValue() << ',' << ctx.getConcreteRegisterValue(base, false) << ']';
    };
    ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback(
        [&](Context& owner, const MemoryAccess& cell) {
          state("initial", cell);
          if (!armed) return;
          armed = false;
          owner.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback(
              [&](Context& nested_owner, const MemoryAccess& added_cell) {
                state("added", added_cell);
                if (!added_armed) return;
                added_armed = false;
                const_cast<MemoryAccess&>(added_cell).setDisplacement(Immediate(24, base.getSize()));
                nested_owner.setConcreteRegisterValue(base, 768, false);
              }, &tokens[2]));
          const_cast<MemoryAccess&>(cell).setDisplacement(Immediate(16, base.getSize()));
          owner.setConcreteRegisterValue(base, 512, false);
          if (failure == 1) throw std::runtime_error("appending memory callback failure");
        }, &tokens[0]));
    ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback(
        [&](Context&, const MemoryAccess& cell) { state("tail", cell); }, &tokens[1]));
    if (failure == 2)
      ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback(
          [&](Context&, const Register&) {
            state("refresh", mem);
            throw std::runtime_error("appending LEA refresh failure");
          }, &tokens[3]));
    for (const char* label : {"read", "retry"}) {
      std::string status;
      try { std::ostringstream value; value << ctx.getConcreteMemoryValue(mem); status = value.str(); }
      catch (const std::exception& error) { status = error.what(); }
      if (!first) out << ','; first = false;
      out << '[' << std::quoted(label) << ',' << std::quoted(status) << ']';
      state("after", mem);
    }
    out << ",[\"held\"," << held->evaluate() << ',' << (held == mem.getLeaAst()) << "]]";
    result = out.str();
  }
  catch (const std::exception& error) { result = std::string("\"fixture error: ") + error.what() + "\""; }
  return result.c_str();
}
