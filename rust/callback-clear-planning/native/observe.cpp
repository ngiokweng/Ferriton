// Clear is called only after every invocation has returned or unwound.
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
  unsigned failed_kind, failure;
  bool armed = true, first = true;
  int identities[5] = {};
  std::weak_ptr<int> lives[15];
  std::ostringstream out;

  Fixture(unsigned arch, unsigned kind, unsigned failure) : failed_kind(kind), failure(failure) {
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
  bool callback(unsigned kind, unsigned token) {
    separator(); out << "[\"visit\"," << token << ',' << kind << ']';
    bool fail = armed && kind == failed_kind;
    if (fail) armed = false;
    if (fail && failure == 1) throw std::runtime_error("clear callback failure");
    return fail && failure == 2;
  }

  void install(unsigned kind, unsigned slot) {
    unsigned token = kind * 3 + slot;
    auto life = std::make_shared<int>(token);
    lives[token] = life;
    // Repeated IDs remain separate registrations and must all be cleared.
    auto id = &identities[kind];
    switch (kind) {
      case 0: ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback(
          [this, token, kind, life](Context&, const MemoryAccess&) { (void)life; callback(kind, token); }, id)); break;
      case 1: ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback(
          [this, token, kind, life](Context&, const Register&) { (void)life; callback(kind, token); }, id)); break;
      case 2: ctx.addCallback(SET_CONCRETE_MEMORY_VALUE, setConcreteMemoryValueCallback(
          [this, token, kind, life](Context&, const MemoryAccess&, const uint512&) { (void)life; callback(kind, token); }, id)); break;
      case 3: ctx.addCallback(SET_CONCRETE_REGISTER_VALUE, setConcreteRegisterValueCallback(
          [this, token, kind, life](Context&, const Register&, const uint512&) { (void)life; callback(kind, token); }, id)); break;
      case 4: ctx.addCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(
          [this, token, kind, life](Context&, const ast::SharedAbstractNode& node) {
            (void)life; return callback(kind, token) ? nullptr : node;
          }, id)); break;
    }
  }

  void invoke(unsigned kind) {
    switch (kind) {
      case 0: ctx.getConcreteMemoryValue(uint64(0x1000)); break;
      case 1: ctx.getConcreteRegisterValue(r0); break;
      case 2: ctx.setConcreteMemoryValue(uint64(0x2000), uint8(71)); break;
      case 3: ctx.setConcreteRegisterValue(r1, 71); break;
      case 4:
        if (ctx.processCallbacks(SYMBOLIC_SIMPLIFICATION, held_node) != held_node)
          throw std::runtime_error("unexpected symbolic replacement");
        break;
    }
  }

  void snapshot(const std::string& label, const std::string& status = "ok") {
    std::string overload = "same";
    // This wrong overload exposes Context's defined guard without executing a callback.
    try {
      if (ctx.processCallbacks(GET_CONCRETE_MEMORY_VALUE, held_node) != held_node) overload = "changed";
    } catch (const std::exception& error) { overload = error.what(); }
    separator();
    out << "{\"label\":" << std::quoted(label) << ",\"status\":" << std::quoted(status)
        << ",\"overload\":" << std::quoted(overload)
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
    for (unsigned i = 0; i < 15; ++i) if (!lives[i].expired()) {
      if (comma) out << ','; comma = true; out << i;
    }
    out << "]}";
  }

  void operate(const std::string& label, unsigned kind) {
    std::string status = "ok";
    try { invoke(kind); } catch (const std::exception& error) { status = error.what(); }
    snapshot(label, status);
  }
};
}

extern "C" __declspec(dllexport) const char* observe_idle_clear(
    unsigned arch, unsigned kind, unsigned failure, unsigned copies, unsigned clears, unsigned mask) {
  static thread_local std::string result;
  try {
    Fixture f(arch, kind, failure);
    for (unsigned k = 0; k < 5; ++k)
      for (unsigned slot = 0; slot < copies; ++slot) f.install(k, slot);
    f.snapshot("installed");
    f.operate("before", kind);
    for (unsigned i = 0; i < clears; ++i) { f.ctx.clearCallbacks(); f.snapshot("clear" + std::to_string(i)); }
    for (unsigned k = 0; k < 5; ++k) f.operate("empty" + std::to_string(k), k);
    for (unsigned k = 0; k < 5; ++k) if (mask & (1u << k)) f.install(k, 2);
    f.snapshot("reinstalled");
    for (unsigned k = 0; k < 5; ++k) f.operate("after" + std::to_string(k), k);
    f.ctx.clearCallbacks(); f.snapshot("released");
    f.out << ']'; result = f.out.str();
  } catch (const std::exception& error) { result = std::string("\"fixture error: ") + error.what() + "\""; }
  return result.c_str();
}
