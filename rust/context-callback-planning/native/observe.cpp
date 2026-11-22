#include <iomanip>
#include <limits>
#include <sstream>
#include <stdexcept>
#include <string>
#include <vector>

#include <triton/context.hpp>

namespace {
using namespace triton;
using namespace triton::arch;
using namespace triton::callbacks;

constexpr uint64 BASE = 0x1000;
constexpr auto MR = GET_CONCRETE_MEMORY_VALUE;
constexpr auto RR = GET_CONCRETE_REGISTER_VALUE;
constexpr auto MW = SET_CONCRETE_MEMORY_VALUE;
constexpr auto RW = SET_CONCRETE_REGISTER_VALUE;

struct Fixture {
  Context ctx;
  architecture_e arch;
  std::ostream& out;
  bool first = true;
  int tokens[5] = {};

  Fixture(unsigned architecture, std::ostream& output)
      : arch(architecture ? ARCH_AARCH64 : ARCH_ARM32), out(output) {
    out << '[' << std::boolalpha;
  }

  void start(const char* label) {
    if (!first) out << ',';
    first = false;
    out << '[' << std::quoted(label);
  }

  template <class... T>
  void row(const char* label, const T&... values) {
    start(label);
    ((out << ',' << values), ...);
    out << ']';
  }

  template <class F>
  void attempt(const char* label, F operation) {
    try {
      const auto result = operation();
      row(label, result);
    }
    catch (const std::exception& error) {
      row(label, std::quoted(error.what()));
    }
  }

  const Register& reg(unsigned slot = 0) {
    if (ctx.getArchitecture() == ARCH_AARCH64)
      return ctx.getRegister(slot == 0 ? "w0" : "x1");
    return ctx.getRegister(slot == 0 ? "r0" : "r1");
  }

  uint512 operate(Context& owner, callback_e kind, unsigned offset = 0, bool callbacks = true) {
    switch (kind) {
      case MR: return owner.getConcreteMemoryValue(BASE + offset, callbacks);
      case RR: return owner.getConcreteRegisterValue(reg(offset), callbacks);
      case MW: owner.setConcreteMemoryValue(BASE + offset, uint8(19 + offset), callbacks); break;
      case RW: owner.setConcreteRegisterValue(reg(offset), 19 + offset, callbacks); break;
      default: throw std::logic_error("unexpected fixture kind");
    }
    return 0;
  }

  using Hook = std::function<void(Context&, uint64)>;
  void add(callback_e kind, unsigned token, const char* name, Hook hook = {}) {
    const auto report = [this, kind, name, hook](Context& owner, uint64 address,
                                                const Register* r, uint32 size, uint512 value) {
      if (r) row(name, unsigned(kind), std::quoted(r->getName()), value);
      else row(name, unsigned(kind), address, size, value);
      if (hook) hook(owner, address);
    };
    switch (kind) {
      case MR: ctx.addCallback(kind, getConcreteMemoryValueCallback(
          [report](Context& owner, const MemoryAccess& mem) {
            report(owner, mem.getAddress(), nullptr, mem.getSize(), 0);
          }, &tokens[token])); break;
      case RR: ctx.addCallback(kind, getConcreteRegisterValueCallback(
          [report](Context& owner, const Register& r) { report(owner, 0, &r, 0, 0); },
          &tokens[token])); break;
      case MW: ctx.addCallback(kind, setConcreteMemoryValueCallback(
          [report](Context& owner, const MemoryAccess& mem, const uint512& value) {
            report(owner, mem.getAddress(), nullptr, mem.getSize(), value);
          }, &tokens[token])); break;
      case RW: ctx.addCallback(kind, setConcreteRegisterValueCallback(
          [report](Context& owner, const Register& r, const uint512& value) {
            report(owner, 0, &r, 0, value);
          }, &tokens[token])); break;
      default: throw std::logic_error("unexpected fixture kind");
    }
  }

  void remove(callback_e kind, unsigned token) {
    switch (kind) {
      case MR: ctx.removeCallback(kind, getConcreteMemoryValueCallback(nullptr, &tokens[token])); break;
      case RR: ctx.removeCallback(kind, getConcreteRegisterValueCallback(nullptr, &tokens[token])); break;
      case MW: ctx.removeCallback(kind, setConcreteMemoryValueCallback(nullptr, &tokens[token])); break;
      case RW: ctx.removeCallback(kind, setConcreteRegisterValueCallback(nullptr, &tokens[token])); break;
      default: throw std::logic_error("unexpected fixture kind");
    }
  }

  void ordering(callback_e kind, bool duplicates) {
    add(kind, 0, "a");
    if (duplicates) add(kind, 0, "duplicate");
    add(kind, 1, "b");
    row("disabled", operate(ctx, kind, 0, false));
    row("first", operate(ctx, kind));
    remove(kind, 0);
    row("removed", operate(ctx, kind));
    attempt("missing", [&] { remove(kind, 2); return 0; });
    ctx.clearCallbacks();
    row("cleared", operate(ctx, kind));
  }

  void reentry(callback_e outer, callback_e inner, bool recursively) {
    ctx.setConcreteMemoryValue(BASE + 1, uint8(7), false);
    ctx.setConcreteRegisterValue(reg(1), 11, false);
    add(outer, 0, "outer-hook", [&](Context& owner, uint64) {
      row("nested", operate(owner, inner, 1));
    });
    if (outer != inner) {
      add(inner, 1, "inner-hook", [&](Context& owner, uint64) {
        if (recursively) row("back", operate(owner, outer, 1));
      });
    }
    add(outer, 2, "after-hook");
    row("outer", operate(ctx, outer));
    row("state", ctx.getConcreteMemoryValue(BASE, false) + 0,
        ctx.getConcreteMemoryValue(BASE + 1, false) + 0,
        ctx.getConcreteRegisterValue(reg(), false), ctx.getConcreteRegisterValue(reg(1), false));
  }

  void error(callback_e kind, unsigned recovery) {
    add(kind, 0, "before-hook");
    add(kind, 1, "throwing-hook", [](Context&, uint64) { throw std::runtime_error("fixture error"); });
    add(kind, 2, "skipped-hook");
    attempt("failure", [&] { return operate(ctx, kind); });
    row("uncommitted", ctx.getConcreteMemoryValue(BASE, false) + 0,
        ctx.getConcreteRegisterValue(reg(), false));
    remove(kind, 1);
    if (recovery == 1) ctx.clearCallbacks();
    if (recovery == 2) ctx.reset();
    if (recovery == 3) ctx.setArchitecture(arch);
    add(kind, 3, "replacement");
    add(kind == RR ? MR : RR, 4, "other-kind");
    row("retry", operate(ctx, kind));
    row("other", operate(ctx, kind == RR ? MR : RR));
    row("state", ctx.getConcreteMemoryValue(BASE, false) + 0,
        ctx.getConcreteRegisterValue(reg(), false));
  }

  void memory(unsigned size, bool wrapping, bool pointer) {
    const auto address = wrapping ? std::numeric_limits<uint64>::max() : BASE;
    const MemoryAccess access(address, size);
    const uint512 value = (uint512(1) << (8 * size - 1)) | 0x25;
    add(MW, 0, "write", [&](Context& owner, uint64 at) {
      row("prior", owner.getConcreteMemoryValue(at, false) + 0);
    });
    add(MR, 1, "read");
    ctx.setConcreteMemoryValue(access, value);
    row("scalar", ctx.getConcreteMemoryValue(access));
    ctx.clearConcreteMemoryValue(access);
    row("undefined", ctx.isConcreteMemoryValueDefined(access));
    const std::vector<uint8> bytes = {0x12, 0x34, 0x56};
    if (pointer) ctx.setConcreteMemoryAreaValue(address, bytes.data(), bytes.size());
    else ctx.setConcreteMemoryAreaValue(address, bytes);
    const auto area = ctx.getConcreteMemoryAreaValue(address, bytes.size());
    row("area", area.at(0) + 0, area.at(1) + 0, area.at(2) + 0);
    ctx.setConcreteMemoryAreaValue(address, std::vector<uint8>{});
    row("empty", ctx.getConcreteMemoryAreaValue(address, 0).size());
    if (size < 64) {
      attempt("too-big", [&] {
        ctx.setConcreteMemoryValue(access, uint512(1) << (8 * size));
        return 0;
      });
    }
  }

  void register_write(bool invalid) {
    ctx.setConcreteRegisterValue(reg(), 7, false);
    const auto variable = ctx.symbolizeRegister(reg());
    const auto& parent = ctx.getParentRegister(reg());
    const auto saved = ctx.getSymbolicRegister(parent);
    add(RW, 0, "write", [&](Context& owner, uint64) {
      row("prior", owner.getConcreteRegisterValue(reg(), false), owner.isRegisterSymbolized(parent));
      owner.setConcreteRegisterValue(reg(1), 31);
    });
    add(RR, 1, "read", [&](Context& owner, uint64) {
      owner.setConcreteRegisterValue(reg(), 23, false);
    });
    const auto v = invalid ? uint512(1) << reg().getBitSize() : uint512(19);
    attempt("set", [&] { ctx.setConcreteRegisterValue(reg(), v); return 0; });
    row("committed", ctx.getConcreteRegisterValue(reg(), false),
        ctx.getConcreteRegisterValue(reg(1), false), ctx.isRegisterSymbolized(parent));
    row("observed", ctx.getConcreteRegisterValue(reg()));
    row("retained", ctx.getConcreteVariableValue(variable), saved->getAst()->evaluate(),
        ctx.isRegisterSymbolized(parent));
  }

  void lifecycle(unsigned transition) {
    add(MR, 0, "read");
    attempt("unconfigured", [&] { return operate(ctx, MR); });
    ctx.reset();
    ctx.setArchitecture(arch);
    row("installed", operate(ctx, MR));
    ctx.setMode(modes::ALIGNED_MEMORY, true);
    ctx.setThumb(true);
    ctx.setAstRepresentationMode(ast::representations::PYTHON_REPRESENTATION);
    const auto old_ast = ctx.getAstContext();
    const auto retained = old_ast->bv(7, 8);
    const MemoryAccess mem(BASE, 1);
    ctx.setConcreteMemoryValue(mem, 42, false);
    ctx.symbolizeMemory(mem, "retained");
    ctx.taintMemory(mem);
    if (transition == 0) ctx.clearArchitecture();
    if (transition == 1) ctx.reset();
    if (transition == 2) ctx.setArchitecture(arch);
    if (transition == 3) ctx.setArchitecture(arch == ARCH_ARM32 ? ARCH_AARCH64 : ARCH_ARM32);
    if (transition == 4)
      attempt("invalid-arch", [&] { ctx.setArchitecture(ARCH_INVALID); return 0; });
    row("state", ctx.getGprBitSize(), ctx.getAstContext() == old_ast,
        ctx.isModeEnabled(modes::ALIGNED_MEMORY), ctx.isModeEnabled(modes::PC_TRACKING_SYMBOLIC),
        ctx.isMemorySymbolized(mem), ctx.isMemoryTainted(mem),
        ctx.isConcreteMemoryValueDefined(mem), retained->evaluate(),
        ctx.getAstRepresentationMode() == ast::representations::PYTHON_REPRESENTATION,
        ctx.isThumb());
    row("after", operate(ctx, MR));
  }

  void area_failure(unsigned graph, bool wrapping) {
    const auto base = wrapping ? std::numeric_limits<uint64>::max() : BASE;
    const MemoryAccess one(base, 1), two(base + 1, 1), three(base + 2, 1);
    ctx.setMode(modes::ALIGNED_MEMORY, graph == 1);
    ctx.setMode(modes::MEMORY_ARRAY, graph == 2);
    ctx.setConcreteMemoryAreaValue(base, std::vector<uint8>{7, 8, 9}, false);
    for (const auto* cell : {&one, &two, &three}) ctx.symbolizeMemory(*cell);
    add(MW, 0, "write", [&](Context&, uint64 addr) {
      if (addr == base + 1) throw std::runtime_error("fixture area error");
    });
    attempt("failure", [&] {
      ctx.setConcreteMemoryAreaValue(base, std::vector<uint8>{0x12, 0x34, 0x56});
      return 0;
    });
    snapshot("partial", one, two, three);
    ctx.setConcreteMemoryAreaValue(base, std::vector<uint8>{0x65, 0x43, 0x21}, false);
    snapshot("success", one, two, three);
  }

  void memory_sync(unsigned graph, bool callbacks, bool throws) {
    const MemoryAccess one(BASE, 1), two(BASE + 1, 1), three(BASE + 2, 1);
    ctx.setMode(modes::ALIGNED_MEMORY, graph == 1);
    ctx.setMode(modes::MEMORY_ARRAY, graph == 2);
    ctx.setConcreteMemoryAreaValue(BASE, std::vector<uint8>{7, 8, 9}, false);
    for (const auto* cell : {&one, &two, &three}) ctx.symbolizeMemory(*cell);
    add(MW, 0, "write");
    add(MR, 1, "sync-read", [&](Context& owner, uint64 addr) {
      row("during", owner.getConcreteMemoryValue(one, false),
          owner.getConcreteMemoryValue(two, false), owner.getConcreteMemoryValue(three, false),
          owner.isMemorySymbolized(one), owner.isMemorySymbolized(two), owner.isMemorySymbolized(three));
      if (throws && addr == BASE + 1) throw std::runtime_error("fixture sync error");
      owner.getCpuInstance()->setConcreteMemoryValue(addr, uint8(0x40 + addr - BASE), false);
    });
    attempt("write-result", [&] {
      ctx.setConcreteMemoryAreaValue(BASE, std::vector<uint8>{0x12, 0x34, 0x56}, callbacks);
      return 0;
    });
    snapshot("state", one, two, three);
  }

  void snapshot(const char* step, const MemoryAccess& one, const MemoryAccess& two,
                const MemoryAccess& three) {
    row(step, ctx.getConcreteMemoryValue(one, false), ctx.getConcreteMemoryValue(two, false),
        ctx.getConcreteMemoryValue(three, false), ctx.isMemorySymbolized(one),
        ctx.isMemorySymbolized(two), ctx.isMemorySymbolized(three));
  }
};
}

extern "C" __declspec(dllexport) const char* observe_context_callback(
    unsigned arch, unsigned family, unsigned a, unsigned b, unsigned c) {
  static thread_local std::string result;
  std::ostringstream out;
  try {
    Fixture f(arch, out);
    if (family != 5) f.ctx.setArchitecture(f.arch);
    switch (family) {
      case 0: f.ordering(static_cast<callback_e>(a), b != 0); break;
      case 1: f.reentry(static_cast<callback_e>(a), static_cast<callback_e>(b), c != 0); break;
      case 2: f.error(static_cast<callback_e>(a), b); break;
      case 3: f.memory(a, b != 0, c != 0); break;
      case 4: f.register_write(a != 0); break;
      case 5: f.lifecycle(a); break;
      case 6: f.area_failure(a, b != 0); break;
      case 7: f.memory_sync(a, b != 0, c != 0); break;
      default: throw std::logic_error("unexpected fixture family");
    }
    out << ']';
    result = out.str();
  }
  catch (const std::exception& error) {
    std::ostringstream failure;
    failure << "{\"error\":" << std::quoted(error.what()) << '}';
    result = failure.str();
  }
  return result.c_str();
}
