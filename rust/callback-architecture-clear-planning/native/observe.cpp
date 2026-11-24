// CPU clear keeps the CPU, engine owners and callback traversal anchors alive.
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
  ast::SharedAbstractNode held_node, held_lea;
  Register r0, r1;
  MemoryAccess memory{0x1000, 1};
  unsigned kind, failure, clears, position, nesting, lea;
  bool armed = true, refresh_fail = false, first = true;
  int identities[5] = {};
  std::weak_ptr<int> lives[10];
  std::ostringstream out;

  Fixture(unsigned arch, unsigned kind, unsigned failure, unsigned clears,
          unsigned position, unsigned nesting, unsigned thumb, unsigned lea)
      : kind(kind), failure(failure), clears(clears), position(position), nesting(nesting), lea(lea) {
    if (arch != 2) {
      ctx.setArchitecture(arch ? ARCH_AARCH64 : ARCH_ARM32);
      ctx.setThumb(thumb != 0);
      r0 = ctx.getRegister(arch ? "x0" : "r0");
      r1 = ctx.getRegister(arch ? "x1" : "r1");
      ctx.setConcreteRegisterValue(r0, 19, false);
      ctx.setConcreteRegisterValue(r1, 23, false);
      ctx.setConcreteMemoryValue(uint64(0x1000), uint8(48), false);
      ctx.setConcreteMemoryValue(uint64(27), uint8(77), false);
      ctx.symbolizeRegister(r0, "seed-register");
      ctx.symbolizeMemory(MemoryAccess(0x1000, 1), "seed-memory");
      ctx.taintRegister(r0);
      ctx.taintMemory(0x1000);
      ctx.getCpuInstance()->setMemoryExclusiveTag(MemoryAccess(0x1000, 2), true);
      if (lea) {
        memory.setAddress(0);
        memory.setBaseRegister(r1);
        memory.setDisplacement(Immediate(4, r1.getSize()));
        ctx.getSymbolicEngine()->initLeaAst(memory);
        held_lea = memory.getLeaAst();
      }
    }
    held_ast = ctx.getAstContext();
    held_node = held_ast->bv(7, 8);
    out << '[';
  }

  void separator() { if (!first) out << ','; first = false; }

  void snapshot(const std::string& label, const std::string& status = "ok", const std::string& value = "-") {
    separator();
    out << "{\"label\":" << std::quoted(label) << ",\"status\":" << std::quoted(status)
        << ",\"value\":" << std::quoted(value) << ",\"same_ast\":" << (held_ast == ctx.getAstContext())
        << ",\"held\":" << held_node->evaluate() << ",\"mask\":";
    unsigned mask = 0;
    for (unsigned i = 0; i < 12; ++i)
      if (ctx.isModeEnabled(static_cast<modes::mode_e>(i))) mask |= 1u << i;
    out << mask << ",\"thumb\":" << ctx.isThumb() << ",\"physical\":[";
    if (ctx.getArchitecture() != ARCH_INVALID)
      out << ctx.getConcreteRegisterValue(r0, false) << ',' << ctx.getConcreteRegisterValue(r1, false)
          << ',' << unsigned(ctx.getConcreteMemoryValue(uint64(0x1000), false))
          << ',' << unsigned(ctx.getConcreteMemoryValue(uint64(0x2000), false))
          << ',' << unsigned(ctx.getConcreteMemoryValue(uint64(27), false));
    out << "],\"seeds\":[";
    if (ctx.getArchitecture() != ARCH_INVALID) {
      auto reg = ctx.getSymbolicRegister(r0), mem = ctx.getSymbolicMemory(uint64(0x1000));
      out << reg->getId() << ',' << reg->getAst()->evaluate() << ',' << mem->getId() << ',' << mem->getAst()->evaluate();
    }
    out << "],\"taint\":[";
    if (ctx.getArchitecture() != ARCH_INVALID)
      out << ctx.isRegisterTainted(r0) << ',' << ctx.isMemoryTainted(uint64(0x1000));
    out << "],\"next\":[";
    if (ctx.getArchitecture() != ARCH_INVALID) { Probe probe(*ctx.getSymbolicEngine()); probe.counters(out); }
    out << "],\"exclusive\":[";
    if (ctx.getArchitecture() != ARCH_INVALID)
      out << ctx.getCpuInstance()->isMemoryExclusive(MemoryAccess(0x1000, 2));
    out << "],\"lea\":[";
    if (lea)
      out << memory.getAddress() << ',' << memory.getLeaAst()->evaluate() << ',' << held_lea->evaluate()
          << ',' << (memory.getLeaAst() == held_lea);
    out << "],\"live\":[";
    bool comma = false;
    for (unsigned i = 0; i < 10; ++i) if (!lives[i].expired()) {
      if (comma) out << ','; comma = true; out << i;
    }
    out << "]}";
  }

  bool callback(unsigned current, unsigned slot) {
    separator(); out << "[\"visit\"," << current << ',' << slot << ']';
    if (current == 1 && slot == 0 && refresh_fail) {
      refresh_fail = false;
      throw std::runtime_error("clear architecture refresh failure");
    }
    if (!armed || current != kind || slot != position) return false;
    armed = false;
    for (unsigned i = 0; i < clears; ++i) {
      try { ctx.clearArchitecture(); }
      catch (const std::exception& error) { snapshot("clear" + std::to_string(i), error.what()); throw; }
      snapshot("clear" + std::to_string(i));
    }
    if (nesting) operate("nested", nesting == 1 ? kind : (kind == 4 ? 1 : (kind + 1) % 4));
    refresh_fail = lea == 2;
    if (failure == 1) throw std::runtime_error("clear architecture callback failure");
    return failure == 2;
  }

  void install(unsigned current, unsigned slot) {
    unsigned token = current * 2 + slot;
    auto life = std::make_shared<int>(token);
    lives[token] = life;
    auto id = &identities[current];
    switch (current) {
      case 0: ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback(
          [this, current, slot, life](Context&, const MemoryAccess&) { (void)life; callback(current, slot); }, id)); break;
      case 1: ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback(
          [this, current, slot, life](Context&, const Register&) { (void)life; callback(current, slot); }, id)); break;
      case 2: ctx.addCallback(SET_CONCRETE_MEMORY_VALUE, setConcreteMemoryValueCallback(
          [this, current, slot, life](Context&, const MemoryAccess&, const uint512&) { (void)life; callback(current, slot); }, id)); break;
      case 3: ctx.addCallback(SET_CONCRETE_REGISTER_VALUE, setConcreteRegisterValueCallback(
          [this, current, slot, life](Context&, const Register&, const uint512&) { (void)life; callback(current, slot); }, id)); break;
      case 4: ctx.addCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(
          [this, current, slot, life](Context&, const ast::SharedAbstractNode& node) {
            (void)life; return callback(current, slot) ? nullptr : node;
          }, id)); break;
    }
  }

  void operate(const std::string& label, unsigned current) {
    std::string status = "ok", value = "-";
    std::ostringstream scalar;
    try {
      switch (current) {
        case 0: scalar << ctx.getConcreteMemoryValue(memory); break;
        case 1: scalar << ctx.getConcreteRegisterValue(r0); break;
        case 2: ctx.setConcreteMemoryValue(uint64(0x2000), uint8(71)); break;
        case 3: ctx.setConcreteRegisterValue(r1, 71); break;
        case 4:
          if (ctx.processCallbacks(SYMBOLIC_SIMPLIFICATION, held_node) != held_node)
            throw std::runtime_error("unexpected symbolic replacement");
          scalar << held_node->evaluate(); break;
      }
      if (!scalar.str().empty()) value = scalar.str();
    } catch (const std::exception& error) { status = error.what(); }
    snapshot(label, status, value);
  }
};
}

extern "C" __declspec(dllexport) const char* observe_architecture_clear(
    unsigned arch, unsigned kind, unsigned failure, unsigned clears,
    unsigned position, unsigned nesting, unsigned thumb, unsigned lea) {
  static thread_local std::string result;
  try {
    Fixture f(arch, kind, failure, clears, position, nesting, thumb, lea);
    for (unsigned k = 0; k < 5; ++k)
      for (unsigned slot = 0; slot < 2; ++slot) f.install(k, slot);
    f.snapshot("installed");
    f.operate("outer", kind);
    f.operate("retry", kind);
    for (unsigned k = 0; k < 5; ++k) f.operate("after" + std::to_string(k), k);
    f.ctx.clearCallbacks(); f.snapshot("released");
    f.out << ']'; result = f.out.str();
  } catch (const std::exception& error) { result = std::string("\"fixture error: ") + error.what() + "\""; }
  return result.c_str();
}
