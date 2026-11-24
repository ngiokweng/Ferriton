// Only nonactive entries are erased: native list cursors and executing functors survive.
#include <iomanip>
#include <memory>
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
  unsigned outer, target, position, nested, failure, append, caught;
  int identities[11] = {};
  std::weak_ptr<int> lives[10];
  bool armed = true, entered = false, first = true;
  std::ostringstream out;

  Fixture(unsigned arch, unsigned outer, unsigned target, unsigned position,
          unsigned nested, unsigned failure, unsigned append, unsigned caught)
      : outer(outer), target(target), position(position), nested(nested), failure(failure), append(append), caught(caught) {
    if (arch != 2) {
      ctx.setArchitecture(arch ? ARCH_AARCH64 : ARCH_ARM32);
      r0 = ctx.getRegister(arch ? "x0" : "r0");
      r1 = ctx.getRegister(arch ? "x1" : "r1");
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
    separator(); out << '[' << std::quoted(label) << ',' << token << ',' << kind << ']';
  }
  void* identity(unsigned token) {
    if (position == 4 && (token == 1 || token == 5)) return &identities[token - 1];
    return &identities[position == 2 && (token == 3 || token == 8) ? token - (token == 3 ? 1 : 2) : token];
  }
  void install(unsigned kind, unsigned token) {
    auto life = std::make_shared<int>(token);
    lives[token] = life;
    auto id = identity(token);
    switch (kind) {
      case 0: ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback(
          [this, token, kind, life](Context&, const MemoryAccess&) { (void)life; callback(token, kind); }, id)); break;
      case 1: ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback(
          [this, token, kind, life](Context&, const Register&) { (void)life; callback(token, kind); }, id)); break;
      case 2: ctx.addCallback(SET_CONCRETE_MEMORY_VALUE, setConcreteMemoryValueCallback(
          [this, token, kind, life](Context&, const MemoryAccess&, const uint512&) { (void)life; callback(token, kind); }, id)); break;
      case 3: ctx.addCallback(SET_CONCRETE_REGISTER_VALUE, setConcreteRegisterValueCallback(
          [this, token, kind, life](Context&, const Register&, const uint512&) { (void)life; callback(token, kind); }, id)); break;
      case 4: ctx.addCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(
          [this, token, kind, life](Context&, const ast::SharedAbstractNode& node) {
            (void)life;
            bool null_return = armed && token == (nested == 2 ? 5u : 1u) && failure == 2;
            callback(token, kind); return null_return ? nullptr : node;
          }, id)); break;
    }
  }
  void erase(unsigned kind, unsigned token) {
    auto id = identity(token);
    switch (kind) {
      case 0: ctx.removeCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback({}, id)); break;
      case 1: ctx.removeCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback({}, id)); break;
      case 2: ctx.removeCallback(SET_CONCRETE_MEMORY_VALUE, setConcreteMemoryValueCallback({}, id)); break;
      case 3: ctx.removeCallback(SET_CONCRETE_REGISTER_VALUE, setConcreteRegisterValueCallback({}, id)); break;
      case 4: ctx.removeCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback({}, id)); break;
    }
  }
  void callback(unsigned token, unsigned kind) {
    event("visit", token, kind);
    if (nested == 2 && token == 1 && !entered) {
      entered = true; invoke(target); event("nested-ok", token, target);
    }
    if (token != (nested == 2 ? 5u : 1u) || !armed) return;
    armed = false;
    unsigned victim_kind = nested == 2 ? outer : target;
    unsigned base = victim_kind == outer ? 0 : 4;
    unsigned victim = position == 3 ? 10 : base + (position == 1 || position == 2 ? 2 : 0);
    try {
      erase(victim_kind, victim);
      event("remove", victim, victim_kind);
      event("expired", victim, lives[victim].expired() ? 1 : 0);
    } catch (const std::exception&) {
      if (!caught) throw;
      event("missing", victim, victim_kind);
    }
    if (append) { install(victim_kind, 7); event("append", 7, victim_kind); }
    if (nested == 1) { invoke(target); event("nested-ok", token, target); }
    if (failure == 1) throw std::runtime_error("removal callback failure");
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
    try { invoke(kind); } catch (const std::exception& error) { status = error.what(); }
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
    out << "],\"live\":[";
    bool comma = false;
    for (unsigned i = 0; i < 10; ++i) if (!lives[i].expired()) {
      if (comma) out << ','; comma = true; out << i;
    }
    out << "]}";
  }
};
}

extern "C" __declspec(dllexport) const char* observe_callback_removal(
    unsigned arch, unsigned outer, unsigned target, unsigned position,
    unsigned nested, unsigned failure, unsigned append, unsigned caught) {
  static thread_local std::string result;
  try {
    Fixture f(arch, outer, target, position, nested, failure, append, caught);
    for (unsigned token : {0, 1, 2, 3}) f.install(outer, token);
    if (outer != target) for (unsigned token : {4, 5, 6, 8}) f.install(target, token);
    f.operate("first", outer); f.operate("retry", outer);
    f.operate("target", target); f.operate("target-retry", target);
    // Clear happens only after all callbacks have returned or unwound.
    f.ctx.clearCallbacks(); f.operate("cleared", outer);
    f.install(outer, 9); f.operate("readded", outer);
    f.out << ']'; result = f.out.str();
  } catch (const std::exception& error) { result = std::string("\"fixture error: ") + error.what() + "\""; }
  return result.c_str();
}

extern "C" __declspec(dllexport) const char* observe_removal_lea(
    unsigned arch, unsigned position, unsigned refresh, unsigned failure, unsigned append) {
  static thread_local std::string result;
  try {
    Context ctx(arch ? ARCH_AARCH64 : ARCH_ARM32);
    auto base = ctx.getRegister(arch ? "x0" : "r0");
    ctx.setConcreteRegisterValue(base, 256, false);
    MemoryAccess mem(0, 1); mem.setBaseRegister(base);
    mem.setDisplacement(Immediate(8, base.getSize())); ctx.initLeaAst(mem);
    auto held = mem.getLeaAst();
    ctx.setConcreteMemoryValue(uint64(264), uint8(9), false);
    ctx.setConcreteMemoryValue(uint64(528), uint8(77), false);
    int ids[5] = {};
    bool first = true, armed = true, ready = false;
    std::ostringstream out; out << '[';
    auto state = [&](const char* label, const MemoryAccess& cell) {
      if (!first) out << ','; first = false;
      out << '[' << std::quoted(label) << ',' << cell.getAddress() << ',' << cell.getLeaAst()->evaluate()
          << ',' << cell.getConstDisplacement().getValue() << ',' << ctx.getConcreteRegisterValue(base, false) << ']';
    };
    auto erase = [&] {
      ctx.removeCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback({}, &ids[position ? 2 : 0]));
      state("removed", mem);
      if (append) ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback(
          [&](Context&, const MemoryAccess& cell) { state("appended", cell); }, &ids[3]));
    };
    for (unsigned token : {0, 1, 2})
      ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback(
          [&, token](Context& owner, const MemoryAccess& cell) {
            state(token == 0 ? "before" : token == 1 ? "actor" : "after", cell);
            if (token != 1 || !armed) return;
            armed = false; ready = true;
            const_cast<MemoryAccess&>(cell).setDisplacement(Immediate(16, base.getSize()));
            owner.setConcreteRegisterValue(base, 512, false);
            if (!refresh) erase();
            if (failure == 1) throw std::runtime_error("removing memory callback failure");
          }, &ids[token]));
    ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback(
        [&](Context&, const Register&) {
          if (!ready) return;
          ready = false; state("refresh", mem);
          if (refresh) erase();
          if (failure == 2) throw std::runtime_error("removing LEA refresh failure");
        }, &ids[4]));
    for (const char* label : {"read", "retry"}) {
      std::string status;
      try { std::ostringstream value; value << ctx.getConcreteMemoryValue(mem); status = value.str(); }
      catch (const std::exception& error) { status = error.what(); }
      state(label, mem);
      out << ',' << '[' << std::quoted(status) << ',' << (held == mem.getLeaAst()) << ',' << held->evaluate() << ']';
    }
    out << ']'; result = out.str();
  } catch (const std::exception& error) { result = std::string("\"fixture error: ") + error.what() + "\""; }
  return result.c_str();
}
