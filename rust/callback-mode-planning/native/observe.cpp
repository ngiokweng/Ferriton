// Verification transport: mode mutation must share the existing Context/AST modes owner.
#include <iomanip>
#include <sstream>
#include <stdexcept>
#include <triton/context.hpp>

namespace {
using namespace triton;
using namespace triton::arch;
using namespace triton::callbacks;

// The temporary copy is destroyed within each snapshot, before any mode edit.
struct Probe : engines::symbolic::SymbolicEngine {
  Probe(const engines::symbolic::SymbolicEngine& source) : SymbolicEngine(source) {}
  void counters(std::ostream& out) const {
    out << uniqueSymExprId << ',' << uniqueSymVarId;
  }
};

struct Fixture {
  Context ctx;
  ast::SharedAstContext held_ast;
  ast::SharedAbstractNode held_node;
  Register r0, r1;
  unsigned action, mode, trigger, failure;
  unsigned counts[5] = {};
  int tokens[2] = {};
  bool armed = true, first = true;
  std::ostringstream out;

  Fixture(unsigned architecture, unsigned action, unsigned mode, unsigned trigger, unsigned failure)
      : action(action), mode(mode), trigger(trigger), failure(failure) {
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
    held_node = held_ast->bvor(held_ast->bv(7, 8), held_ast->bv(0, 8));
    out << '[';
  }

  void begin(const char* label) {
    if (!first) out << ',';
    first = false;
    out << "{\"label\":" << std::quoted(label);
  }

  void snapshot(const char* label) {
    begin(label);
    unsigned mask = 0;
    for (unsigned i = 0; i < 12; ++i)
      if (ctx.isModeEnabled(static_cast<modes::mode_e>(i))) mask |= 1u << i;
    const auto left = held_ast->bv(7, 8);
    const auto probe = held_ast->bvor(left, held_ast->bv(0, 8));
    out << ",\"mask\":" << mask
        << ",\"same_ast\":" << (held_ast == ctx.getAstContext())
        << ",\"held\":[" << (held_node->getType() == ast::BVOR_NODE) << ',' << held_node->evaluate() << ']'
        << ",\"factory\":[" << (probe->getType() == ast::BV_NODE) << ',' << (probe == left)
        << ',' << probe->evaluate() << "]"
        << ",\"callbacks\":[";
    for (unsigned i = 0; i < 5; ++i) { if (i) out << ','; out << counts[i]; }
    out << "],\"physical\":[";
    if (ctx.getArchitecture() != ARCH_INVALID)
      out << ctx.getConcreteRegisterValue(r0, false) << ',' << ctx.getConcreteRegisterValue(r1, false)
          << ',' << unsigned(ctx.getConcreteMemoryValue(uint64(0x1000), false));
    out << "],\"seeds\":[";
    if (ctx.getArchitecture() != ARCH_INVALID)
      out << ctx.getSymbolicRegister(r0)->getId() << ',' << ctx.getSymbolicMemory(uint64(0x1000))->getId();
    out << "],\"taint\":[";
    if (ctx.getArchitecture() != ARCH_INVALID)
      out << ctx.isRegisterTainted(r0) << ',' << ctx.isMemoryTainted(uint64(0x1000));
    out << "],\"next\":[";
    if (ctx.getArchitecture() != ARCH_INVALID) {
      Probe probe(*ctx.getSymbolicEngine());
      probe.counters(out);
    }
    out << "]}";
  }

  void control() {
    snapshot("before-control");
    if (action == 2) ctx.clearModes();
    else ctx.setMode(static_cast<modes::mode_e>(mode), action == 0);
    snapshot("after-control");
  }

  void callback(unsigned token) {
    ++counts[trigger - 1];
    snapshot(token ? "second-callback" : "first-callback");
    if (token == 0 && armed) {
      armed = false;
      control();
      if (failure) throw std::runtime_error("mode callback failure");
    }
  }

  void install() {
    for (unsigned token = 0; token < 2; ++token) {
      switch (trigger) {
        case 1: ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback(
            [this, token](Context&, const MemoryAccess&) { callback(token); }, &tokens[token])); break;
        case 2: ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback(
            [this, token](Context&, const Register&) { callback(token); }, &tokens[token])); break;
        case 3: ctx.addCallback(SET_CONCRETE_MEMORY_VALUE, setConcreteMemoryValueCallback(
            [this, token](Context&, const MemoryAccess&, const uint512&) { callback(token); }, &tokens[token])); break;
        case 4: ctx.addCallback(SET_CONCRETE_REGISTER_VALUE, setConcreteRegisterValueCallback(
            [this, token](Context&, const Register&, const uint512&) { callback(token); }, &tokens[token])); break;
        case 5: ctx.addCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(
            [this, token](Context&, const ast::SharedAbstractNode& node) { callback(token); return node; }, &tokens[token])); break;
      }
    }
  }

  void operate(const char* label) {
    std::string status = "ok";
    try {
      switch (trigger) {
        case 0: control(); break;
        case 1: ctx.getConcreteMemoryValue(uint64(0x1000)); break;
        case 2: ctx.getConcreteRegisterValue(r0); break;
        case 3: ctx.setConcreteMemoryValue(uint64(0x2000), uint8(19)); break;
        case 4: ctx.setConcreteRegisterValue(r1, 23); break;
        case 5: ctx.processCallbacks(SYMBOLIC_SIMPLIFICATION, held_node); break;
      }
    } catch (const std::exception& error) { status = error.what(); }
    begin(label);
    out << ",\"status\":" << std::quoted(status) << '}';
  }
};
}

/// Return JSON observations for bounded arch/action/mode/mask/trigger/failure selectors.
extern "C" __declspec(dllexport) const char* observe_callback_mode(
    unsigned architecture, unsigned action, unsigned mode, unsigned mask, unsigned trigger, unsigned failure) {
  static thread_local std::string result;
  try {
    Fixture fixture(architecture, action, mode, trigger, failure);
    fixture.snapshot("default");
    fixture.ctx.clearModes();
    for (unsigned i = 0; i < 12; ++i)
      fixture.ctx.setMode(static_cast<triton::modes::mode_e>(i), (mask & (1u << i)) != 0);
    fixture.install();
    fixture.snapshot("initial");
    fixture.operate("operation");
    fixture.snapshot("after-operation");
    fixture.operate("retry");
    fixture.snapshot("after-retry");
    fixture.out << ']';
    result = fixture.out.str();
  } catch (const std::exception& error) {
    result = "[{\"label\":\"unexpected-error\",\"status\":";
    std::ostringstream out;
    out << std::quoted(error.what());
    result += out.str() + "}]";
  }
  return result.c_str();
}
