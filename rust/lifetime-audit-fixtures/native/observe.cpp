// Independent witnesses for defined exceptional exits and mixed-width array ownership.
#include <algorithm>
#include <iomanip>
#include <memory>
#include <sstream>
#include <stdexcept>
#include <string>
#include <triton/context.hpp>

namespace {
using namespace triton;
using namespace triton::arch;
using namespace triton::callbacks;
using namespace triton::engines::symbolic;

struct Active;
thread_local Active* active = nullptr;

struct Active {
  Context context;
  Register reg;
  unsigned kind, mutation, exit;
  int ids[2] = {};
  bool first = true;
  unsigned inside_alive = 9;
  std::weak_ptr<int> current;
  std::ostringstream output;
  Active(unsigned arch, unsigned kind, unsigned mutation, unsigned exit)
      : context(arch ? ARCH_AARCH64 : ARCH_ARM32), kind(kind), mutation(mutation), exit(exit) {
    reg = context.getRegister(arch ? "x0" : "r0");
    context.setConcreteRegisterValue(reg, 37, false);
    context.setConcreteMemoryValue(uint64(0x1000), uint8(19), false);
    output << '[';
  }
  void separator() { if (!first) output << ','; first = false; }
  void event(const char* text) { separator(); output << std::quoted(text); }
  void install(bool primary) {
    auto life = std::make_shared<int>(primary ? 0 : 1);
    if (primary) current = life;
    auto action = [life, primary]() {
      // After removal the callable has been destroyed; subsequent work uses only
      // the external fixture, never the dead closure's captures.
      (void)life;
      if (!primary) { active->event("tail"); return false; }
      active->event("enter");
      if (active->mutation == 0) active->context.clearCallbacks();
      else active->erase();
      active->inside_alive = unsigned(!active->current.expired());
      if (active->exit == 0) throw std::runtime_error("audit callback failure");
      return true;
    };
    void* id = &ids[primary ? 0 : 1];
    switch (kind) {
      case 0: context.addCallback(GET_CONCRETE_MEMORY_VALUE,
        getConcreteMemoryValueCallback([action](Context&, const MemoryAccess&) { action(); }, id)); break;
      case 1: context.addCallback(GET_CONCRETE_REGISTER_VALUE,
        getConcreteRegisterValueCallback([action](Context&, const Register&) { action(); }, id)); break;
      case 2: context.addCallback(SET_CONCRETE_MEMORY_VALUE,
        setConcreteMemoryValueCallback([action](Context&, const MemoryAccess&, const uint512&) { action(); }, id)); break;
      case 3: context.addCallback(SET_CONCRETE_REGISTER_VALUE,
        setConcreteRegisterValueCallback([action](Context&, const Register&, const uint512&) { action(); }, id)); break;
      case 4: context.addCallback(SYMBOLIC_SIMPLIFICATION,
        symbolicSimplificationCallback([action](Context&, const ast::SharedAbstractNode& node) {
          return action() ? ast::SharedAbstractNode() : node;
        }, id)); break;
    }
  }
  void erase() {
    void* id = &ids[0];
    switch (kind) {
      case 0: context.removeCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback({}, id)); break;
      case 1: context.removeCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback({}, id)); break;
      case 2: context.removeCallback(SET_CONCRETE_MEMORY_VALUE, setConcreteMemoryValueCallback({}, id)); break;
      case 3: context.removeCallback(SET_CONCRETE_REGISTER_VALUE, setConcreteRegisterValueCallback({}, id)); break;
      case 4: context.removeCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback({}, id)); break;
    }
  }
  void invoke() {
    switch (kind) {
      case 0: context.getConcreteMemoryValue(uint64(0x1000)); break;
      case 1: context.getConcreteRegisterValue(reg); break;
      case 2: context.setConcreteMemoryValue(uint64(0x1000), uint8(71)); break;
      case 3: context.setConcreteRegisterValue(reg, 71); break;
      case 4: context.processCallbacks(SYMBOLIC_SIMPLIFICATION, context.getAstContext()->bv(7, 8)); break;
    }
  }
  void attempt() {
    try { invoke(); event("ok"); }
    catch (const std::exception& error) { event(error.what()); }
  }
  std::string run() {
    active = this;
    install(true); install(false);
    attempt();
    separator(); output << '[' << context.getConcreteRegisterValue(reg, false) << ','
      << unsigned(context.getConcreteMemoryValue(uint64(0x1000), false)) << ','
      << unsigned(current.expired()) << ']';
    // A fresh same-kind hook reveals sticky concrete suppression after an error.
    context.clearCallbacks(); install(false);
    attempt(); attempt();
    separator(); output << '[' << context.getConcreteRegisterValue(reg, false) << ','
      << unsigned(context.getConcreteMemoryValue(uint64(0x1000), false)) << ']';
    output << ']'; active = nullptr;
    return output.str();
  }
};

struct Probe : SymbolicEngine {
  using SymbolicEngine::SymbolicEngine;
  const SharedSymbolicExpression& array() const { return memoryArray; }
  void assign(const Probe& source) { SymbolicEngine::operator=(source); }
};

struct Owner {
  Architecture cpu;
  modes::SharedModes modes = std::make_shared<triton::modes::Modes>();
  ast::SharedAstContext ast = std::make_shared<ast::AstContext>(modes);
  std::unique_ptr<Probe> engine;
  explicit Owner(unsigned arch) {
    cpu.setArchitecture(arch ? ARCH_AARCH64 : ARCH_ARM32);
    modes->setMode(triton::modes::MEMORY_ARRAY, true);
    engine = std::make_unique<Probe>(&cpu, modes, ast);
  }
};

std::string cross_array(unsigned arch, unsigned seed) {
  Owner source(arch), target(!arch);
  auto& s = *source.engine;
  auto& d = *target.engine;
  auto memory = MemoryAccess(0x1000, 2);
  source.cpu.setConcreteMemoryValue(memory, 0x2211 + seed);
  target.cpu.setConcreteMemoryValue(memory, 0x8877 + seed);
  auto sv = s.symbolizeMemory(memory, "source");
  d.symbolizeMemory(memory, "destination");
  auto old = d.array();
  std::weak_ptr<SymbolicExpression> source_root = s.array();
  d.assign(s);
  std::ostringstream out;
  out << '[' << unsigned(d.array() == old) << ',' << unsigned(d.array() == s.array())
      << ',' << unsigned(d.getSymbolicMemory(0x1000) == s.getSymbolicMemory(0x1000)) << ',';
  try { out << d.getMemoryAst(memory)->evaluate(); }
  catch (const std::exception& error) { out << std::quoted(error.what()); }
  out << ',' << unsigned(d.array() == old) << ',';
  try {
    auto root = source.ast->bv(0xaa, 8);
    auto expression = d.newSymbolicExpression(root, VOLATILE_EXPRESSION);
    d.assignSymbolicExpressionToMemory(expression, MemoryAccess(0x1000, 1));
    out << '0';
  } catch (const std::exception& error) { out << std::quoted(error.what()); }
  out << ',' << source.cpu.getConcreteMemoryValue(memory) << ',' << target.cpu.getConcreteMemoryValue(memory)
      << ',' << unsigned(d.array() == old);
  source.engine.reset();
  out << ',' << unsigned(source_root.expired()) << ']';
  return out.str();
}
}

extern "C" __declspec(dllexport) const char* observe_lifetime_audit(
    unsigned domain, unsigned arch, unsigned kind, unsigned mutation, unsigned exit) noexcept {
  static thread_local std::string result;
  try {
    result = domain == 0 ? Active(arch, kind, mutation, exit).run() : cross_array(arch, kind);
  } catch (const std::exception& error) { result = std::string("Native failure: ") + error.what(); }
  return result.c_str();
}

extern "C" __declspec(dllexport) const char* observe_lifetime_boundaries(unsigned arch) noexcept {
  static thread_local std::string result;
  try {
    std::ostringstream out;
    out << '[';
    for (unsigned mutation = 0; mutation < 2; ++mutation) {
      Active fixture(arch, 4, mutation, 0);
      fixture.run();
      if (mutation) out << ',';
      out << fixture.inside_alive;
    }
    std::weak_ptr<SymbolicVariable> retired;
    {
      Context owner(arch ? ARCH_AARCH64 : ARCH_ARM32);
      auto variable = owner.symbolizeRegister(owner.getRegister(arch ? "x0" : "r0"));
      retired = variable;
      variable.reset();
      owner.initEngines();
      out << ',' << unsigned(!retired.expired());
    }
    // Native init overwrites raw engine pointers, so the first engine remains
    // leaked even after Context destruction. No dangling engine is dereferenced.
    out << ',' << unsigned(!retired.expired());
    Context explicit_dispatch(arch ? ARCH_AARCH64 : ARCH_ARM32);
    auto root = explicit_dispatch.getAstContext()->bv(7, 8);
    int id = 0;
    explicit_dispatch.addCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(
      [](Context& owner, const ast::SharedAbstractNode& node) {
        owner.removeEngines(); owner.initEngines(); return node;
      }, &id));
    auto returned = explicit_dispatch.processCallbacks(SYMBOLIC_SIMPLIFICATION, root);
    explicit_dispatch.clearCallbacks();
    out << ',' << returned->evaluate() << ','
      << explicit_dispatch.newSymbolicExpression(root)->getId() << ']';
    result = out.str();
  } catch (const std::exception& error) { result = std::string("Native failure: ") + error.what(); }
  return result.c_str();
}
