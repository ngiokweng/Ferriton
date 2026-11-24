// Verification transport only; production Rust never loads this observer.
#include <algorithm>
#include <iomanip>
#include <sstream>
#include <stdexcept>
#include <string>
#include <vector>
#include <triton/context.hpp>

namespace {
using namespace triton;
using namespace triton::arch;
using namespace triton::callbacks;
using ast::SharedAbstractNode;
using engines::symbolic::SharedSymbolicExpression;

// Copy only while observing: leaving a snapshot alive across a clear would
// itself retain every owner whose expiry the fixture is meant to measure.
struct Probe : engines::symbolic::SymbolicEngine {
  Probe(const engines::symbolic::SymbolicEngine& other) : SymbolicEngine(other) {}
  void fields(std::ostream& out) const {
    out << ",\"next\":[" << uniqueSymExprId << ',' << uniqueSymVarId << ']';
    out << ",\"array\":" << (memoryArray ? static_cast<long long>(memoryArray->getId()) : -1LL);
    out << ",\"aligned\":[";
    bool first = true;
    for (const auto& item : alignedBitvectorMemory) {
      if (!first) out << ',';
      first = false;
      out << '[' << item.first.first << ',' << item.first.second << ',' << item.second->getId() << ']';
    }
    out << ']';
  }
};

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

template<class Map> void keys(std::ostream& out, const Map& map) {
  std::vector<uint64> ids;
  for (const auto& item : map) ids.push_back(item.first);
  std::sort(ids.begin(), ids.end());
  out << '[';
  for (usize i = 0; i < ids.size(); ++i) { if (i) out << ','; out << ids[i]; }
  out << ']';
}

template<class Map> void owners(std::ostream& out, const Map& map) {
  std::vector<uint64> ids;
  for (const auto& item : map) ids.push_back(item.first);
  std::sort(ids.begin(), ids.end());
  out << '[';
  for (usize i = 0; i < ids.size(); ++i) {
    if (i) out << ',';
    out << '[' << ids[i] << ',' << map.at(static_cast<typename Map::key_type>(ids[i]))->getId() << ']';
  }
  out << ']';
}

struct Fixture {
  Context ctx;
  Register r0, r1, target;
  unsigned operation, trigger, failure;
  bool active = true, first = true;
  unsigned counts[5] = {};
  int tokens[5] = {};
  std::vector<SharedSymbolicExpression> kept;
  std::vector<SharedAbstractNode> references;
  std::ostringstream out;

  Fixture(unsigned arch, unsigned operation, unsigned selected, unsigned storage,
          unsigned retention, unsigned trigger, unsigned failure)
      : ctx(arch ? ARCH_AARCH64 : ARCH_ARM32), operation(operation), trigger(trigger), failure(failure) {
    r0 = ctx.getRegister(arch ? "x0" : "r0");
    r1 = ctx.getRegister(arch ? "x1" : "r1");
    if (selected == 4) target = Register();
    else if (selected == 5) {
      Context other(arch ? ARCH_ARM32 : ARCH_AARCH64);
      target = other.getRegister(arch ? "r0" : "x0");
    } else {
      const char* a64[] = {"x0", "w0", "x1", "c", "x0", "x0", "b0", "xzr"};
      const char* arm[] = {"r0", "r0", "r1", "c", "r0", "r0", "r1", "r0"};
      target = ctx.getRegister(arch ? a64[selected] : arm[selected]);
    }
    ctx.setConcreteRegisterValue(r0, 19, false);
    ctx.setConcreteRegisterValue(r1, 23, false);
    ctx.setConcreteRegisterValue(ctx.getRegister("c"), 1, false);
    for (unsigned i = 0; i < 4; ++i) ctx.setConcreteMemoryValue(uint64(0x1000 + i), uint8(0x30 + i), false);
    ctx.setMode(modes::ALIGNED_MEMORY, storage == 1 || storage == 3);
    ctx.setMode(modes::MEMORY_ARRAY, storage >= 2);
    ctx.symbolizeRegister(r0, "first");
    ctx.symbolizeRegister(r1, "second");
    ctx.symbolizeRegister(ctx.getRegister("c"), "flag");
    if (arch) ctx.symbolizeRegister(ctx.getRegister("q0"), "vector");
    ctx.symbolizeMemory(MemoryAccess(0x1000, 4), "bytes");
    ctx.taintRegister(r0);
    ctx.taintMemory(0x1000);
    if (retention) {
      for (const auto& item : ctx.getSymbolicExpressions()) {
        if (retention == 1) kept.push_back(item.second);
        else references.push_back(ctx.getAstContext()->reference(item.second));
      }
    }
    out << '[';
    install();
  }

  void begin(const char* label) {
    if (!first) out << ',';
    first = false;
    out << "{\"label\":" << quoted(label);
  }

  void snapshot(const char* label) {
    begin(label);
    out << ",\"physical\":[" << ctx.getConcreteRegisterValue(r0, false) << ',' << ctx.getConcreteRegisterValue(r1, false)
        << ',' << ctx.getConcreteRegisterValue(ctx.getRegister("c"), false);
    for (unsigned i = 0; i < 4; ++i) out << ',' << unsigned(ctx.getConcreteMemoryValue(uint64(0x1000 + i), false));
    out << "],\"registers\":"; owners(out, ctx.getSymbolicRegisters());
    out << ",\"bytes\":"; owners(out, ctx.getSymbolicMemory());
    out << ",\"expressions\":"; keys(out, ctx.getSymbolicExpressions());
    out << ",\"variables\":"; keys(out, ctx.getSymbolicVariables());
    { Probe probe(*ctx.getSymbolicEngine()); probe.fields(out); }
    out << ",\"callbacks\":[";
    for (unsigned i = 0; i < 5; ++i) { if (i) out << ','; out << counts[i]; }
    out << "],\"taint\":[" << ctx.isRegisterTainted(r0) << ',' << ctx.isRegisterTainted(r1)
        << ',' << ctx.isMemoryTainted(uint64(0x1000)) << ']';
    out << ",\"modes\":[" << ctx.isModeEnabled(modes::ALIGNED_MEMORY)
        << ',' << ctx.isModeEnabled(modes::MEMORY_ARRAY) << "]}";
  }

  void control() {
    snapshot("before-control");
    if (operation == 0) ctx.concretizeRegister(target);
    if (operation == 1) ctx.concretizeAllRegister();
    if (operation == 2) ctx.concretizeAllMemory();
    snapshot("after-control");
  }

  void callback(unsigned kind) {
    ++counts[kind];
    snapshot("callback");
    if (active && ((trigger < 4 && trigger == kind + 1) || (trigger == 4 && kind == 4))) {
      control();
      if (failure) throw std::runtime_error("controls callback failure");
    }
  }

  void install() {
    ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback(
      [this](Context&, const Register&) { callback(0); }, &tokens[0]));
    ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, getConcreteMemoryValueCallback(
      [this](Context&, const MemoryAccess&) { callback(1); }, &tokens[1]));
    ctx.addCallback(SET_CONCRETE_REGISTER_VALUE, setConcreteRegisterValueCallback(
      [this](Context&, const Register&, const uint512&) { callback(2); }, &tokens[2]));
    ctx.addCallback(SET_CONCRETE_MEMORY_VALUE, setConcreteMemoryValueCallback(
      [this](Context&, const MemoryAccess&, const uint512&) { callback(3); }, &tokens[3]));
    ctx.addCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(
      [this](Context&, const SharedAbstractNode& node) { callback(4); return node; }, &tokens[4]));
  }

  void invoke() {
    try {
      if (trigger == 0) control();
      if (trigger == 1) ctx.getConcreteRegisterValue(r1);
      if (trigger == 2) ctx.getConcreteMemoryValue(uint64(0x1000));
      if (trigger == 3) ctx.setConcreteRegisterValue(r1, 7);
      if (trigger == 4) {
        auto expression = ctx.newSymbolicExpression(ctx.getAstContext()->bv(5, 8), "outer");
        begin("allocated"); out << ",\"id\":" << expression->getId() << '}';
      }
    } catch (const std::exception& error) {
      begin("error"); out << ",\"message\":" << quoted(error.what()) << '}';
    }
  }

  std::string run() {
    begin("target"); out << ",\"parent\":" << unsigned(target.getParent())
        << ",\"valid\":" << ctx.isRegisterValid(target.getParent()) << '}';
    snapshot("initial");
    invoke();
    snapshot("after");
    if (failure) { invoke(); snapshot("retry"); }
    else if (!trigger) { control(); snapshot("repeat"); }
    active = false;
    kept.clear(); references.clear();
    snapshot("released");
    auto sentinel = ctx.newSymbolicExpression(ctx.getAstContext()->bv(9, 8), "sentinel");
    begin("sentinel"); out << ",\"id\":" << sentinel->getId() << '}';
    snapshot("final");
    return out.str() + ']';
  }
};
}

/// Return native trace JSON for the seven bounded selectors; no pointer escapes the call.
extern "C" __declspec(dllexport) const char* observe_concretization_controls(
    unsigned arch, unsigned operation, unsigned target, unsigned storage,
    unsigned retention, unsigned trigger, unsigned failure) {
  static thread_local std::string result;
  try {
    if (arch == 2) {
      Context ctx;
      try {
        if (operation == 0) ctx.concretizeRegister(Register());
        if (operation == 1) ctx.concretizeAllRegister();
        if (operation == 2) ctx.concretizeAllMemory();
        result = "[]";
      } catch (const std::exception& error) {
        result = "[{\"label\":\"error\",\"message\":" + quoted(error.what()) + "}]";
      }
    } else {
      Fixture fixture(arch, operation, target, storage, retention, trigger, failure);
      result = fixture.run();
    }
  } catch (const std::exception& error) {
    result = "[{\"label\":\"fixture-error\",\"message\":" + quoted(error.what()) + "}]";
  }
  return result.c_str();
}
