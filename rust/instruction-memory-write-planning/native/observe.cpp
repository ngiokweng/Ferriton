// Native characterization transport; production Rust never loads this observer.
#include <algorithm>
#include <iomanip>
#include <sstream>
#include <string>
#include <vector>
#include <triton/context.hpp>

namespace {
using namespace triton;
using namespace triton::arch;
using namespace triton::callbacks;
using engines::symbolic::SharedSymbolicExpression;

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

struct Fixture {
  Context ctx;
  Instruction inst;
  std::ostringstream out;
  bool first = true;
  int token = 0;
  MemoryAccess mem;
  ast::SharedAbstractNode input;
  engines::symbolic::SharedSymbolicVariable variable;
  engines::symbolic::SharedSymbolicVariable address_variable;
  std::vector<SharedSymbolicExpression> retained;
  SharedSymbolicExpression result;
  explicit Fixture(unsigned arch) : ctx(arch ? ARCH_AARCH64 : ARCH_ARM32), mem(0x1000, 4) {
    out << '[' << std::boolalpha;
    inst.setAddress(0x400);
    inst.setDisassembly("fixture memory write");
  }
  template <class... T> void row(const char* label, const T&... values) {
    if (!first) out << ',';
    first = false;
    out << '[' << quoted(label);
    ((out << ',' << values), ...);
    out << ']';
  }
  Register base() { return ctx.getRegister(ctx.getArchitecture() == ARCH_ARM32 ? "r1" : "x1"); }
  Register index() { return ctx.getRegister(ctx.getArchitecture() == ARCH_ARM32 ? "r2" : "x2"); }
  void modes(unsigned config) {
    ctx.setMode(modes::ALIGNED_MEMORY, config == 1 || config == 5 || config == 8 || config == 9);
    ctx.setMode(modes::MEMORY_ARRAY, config == 2 || config == 3 || config == 6 || config == 9);
    ctx.setMode(modes::SYMBOLIZE_STORE, config == 3 || config == 6 || config == 9);
    ctx.setMode(modes::AST_OPTIMIZATIONS, config >= 4);
    ctx.setMode(modes::ONLY_ON_SYMBOLIZED, config == 7 || config == 8);
  }
  void setup(unsigned size, unsigned source, bool lea = true) {
    auto ast = ctx.getAstContext();
    mem = MemoryAccess(0x1000, size);
    ctx.setConcreteMemoryValue(mem, 0x11, false);
    ctx.setConcreteRegisterValue(base(), 0x1000, false);
    ctx.setConcreteRegisterValue(index(), 4, false);
    if (lea) {
      mem.setBaseRegister(base());
      mem.setIndexRegister(index());
      address_variable = ctx.newSymbolicVariable(base().getBitSize(), "address");
      mem.setLeaAst(ast->variable(address_variable));
      ctx.setConcreteVariableValue(address_variable, 0x1000);
    }
    unsigned width = size * 8 - (source == 3 ? 1 : 0) + (source >= 4 && size < 64 ? 8 : 0);
    uint512 value = 0;
    for (unsigned n = 0; n < size; ++n) value |= uint512((n * 37 + 0x5a) & 255) << (n * 8);
    value &= (uint512(1) << width) - 1;
    if (source == 5 && size < 64) value |= uint512(1) << (size * 8);
    if (source == 1) {
      variable = ctx.newSymbolicVariable(width, "source");
      input = ast->variable(variable);
      ctx.setConcreteVariableValue(variable, value);
    } else if (source == 2 && size > 1) input = ast->zx(width - 8, ast->bv(0x5a, 8));
    else input = ast->bv(value, width);
    row("request", mem.getAddress(), size, input->evaluate(), input->getBitvectorSize(), input->isSymbolized(), lea);
  }
  void expression(const char* label, const SharedSymbolicExpression& e) {
    auto n = e->getAst();
    row(label, e->getId(), unsigned(e->getType()), e->getOriginMemory().getAddress(), e->getOriginMemory().getSize(),
        quoted(e->getComment()), e->getAddress(), quoted(e->getDisassembly()),
        n->evaluate(), n->getBitvectorSize(), n->isSymbolized(), e->isTainted);
    for (unsigned rep = 0; rep < 3; ++rep) {
      ctx.setAstRepresentationMode(static_cast<ast::representations::mode_e>(rep));
      std::ostringstream text;
      text << n;
      row("print", quoted(label), e->getId(), rep, quoted(text.str()));
    }
    ctx.setAstRepresentationMode(ast::representations::SMT_REPRESENTATION);
  }
  template <class F> void attempt(F operation) {
    try {
      result = operation();
      expression("result", result);
      row("returned-input", result->getAst() == input);
    } catch (const std::exception& e) { row("error", quoted(e.what())); }
  }
  void state() {
    row("state", inst.getLoadAccess().size(), inst.getReadRegisters().size(), inst.getReadImmediates().size(),
        inst.getStoreAccess().size(), inst.getWrittenRegisters().size(), inst.symbolicExpressions.size());
    for (const auto& e : inst.symbolicExpressions) expression("attached", e);
    for (const auto& e : inst.getReadRegisters()) row("read", quoted(e.first.getName()), e.second->evaluate(), e.second->getBitvectorSize());
    auto native_stores = inst.getStoreAccess();
    std::vector<std::pair<MemoryAccess, ast::SharedAbstractNode>> stores(native_stores.begin(), native_stores.end());
    // ADR-029 accepts equivalent-key membership: pointer tie order changes with allocation.
    // The bounded sequence has one old and one current input, so identity orders that tie.
    std::stable_sort(stores.begin(), stores.end(), [&](const auto& left, const auto& right) {
      if (left.first < right.first) return true;
      if (right.first < left.first) return false;
      return (left.second == input) < (right.second == input);
    });
    for (const auto& e : stores) row("store", e.first.getAddress(), e.first.getSize(), e.first.getLeaAst() == mem.getLeaAst(),
                                  e.second == input, e.second->evaluate(), e.second->getBitvectorSize());
    for (const auto& e : inst.getWrittenRegisters()) row("written", quoted(e.first.getName()), e.second == input, e.second->evaluate());
    try { row("physical", ctx.getConcreteMemoryValue(mem, false)); }
    catch (const std::exception& e) { row("physical-error", quoted(e.what())); }
    for (unsigned offset = 0; offset < mem.getSize(); ++offset) {
      auto owner = ctx.getSymbolicMemory(mem.getAddress() + offset);
      if (!owner) { row("cell", offset, -1); continue; }
      auto root = owner->getAst();
      bool array = root->getType() == ast::STORE_NODE;
      auto byte = array ? root->getChildren()[2] : root;
      row("cell", offset, owner->getId(), array, byte->evaluate(), byte->getBitvectorSize(), owner->getOriginMemory().getAddress(),
          owner->getOriginMemory().getSize(), quoted(owner->getComment()));
      if (array) row("store-index", offset, root->getChildren()[1]->evaluate(), root->getChildren()[1]->getBitvectorSize(), root->getChildren()[1]->isSymbolized());
    }
    auto live = ctx.getSymbolicExpressions();
    std::vector<usize> ids;
    for (const auto& e : live) ids.push_back(e.first);
    std::sort(ids.begin(), ids.end());
    for (auto id : ids) row("live", id);
    auto next = ctx.newSymbolicExpression(ctx.getAstContext()->bv(0, 8), "probe");
    row("next-id", next->getId());
  }
  void memory_case(unsigned kind, unsigned config, unsigned source) {
    const unsigned sizes[] = {1, 2, 4, 8, 10, 16, 32, 64};
    modes(config);
    setup(sizes[kind], source);
    attempt([&] { return ctx.createSymbolicMemoryExpression(inst, input, mem, "memory comment"); });
    state();
    auto readback = ctx.getMemoryAst(mem);
    row("readback", readback == input, readback->evaluate(), readback->getBitvectorSize(), readback->isSymbolized());
  }
  void callback_case(unsigned action, unsigned config, unsigned lea) {
    modes(config == 0 ? 0 : config == 1 ? 1 : 3);
    setup(4, 1, lea);
    ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback([&](Context&, const Register& reg) {
      row("get-hook", quoted(reg.getName()), inst.getReadRegisters().size(), inst.getStoreAccess().size(), inst.symbolicExpressions.size());
      if (action == 9) throw std::runtime_error("implicit register read failure");
      if (action == 12) ctx.setConcreteVariableValue(variable, 1);
    }, &token));
    ctx.addCallback(SET_CONCRETE_MEMORY_VALUE, setConcreteMemoryValueCallback([&](Context& owner, const MemoryAccess& m, const uint512& value) {
      row("set-hook", m.getAddress(), m.getSize(), value, owner.getConcreteMemoryValue(m, false),
          owner.getSymbolicMemory().size(), inst.getReadRegisters().size(), inst.getStoreAccess().size(), inst.symbolicExpressions.size());
      if (action == 1) throw std::runtime_error("memory write failure");
      if (action == 2) owner.setConcreteVariableValue(variable, 1);
      if (action == 3) retained.push_back(owner.newSymbolicExpression(owner.getAstContext()->bv(7, 8), "callback"));
      if (action == 4) owner.createSymbolicVolatileExpression(inst, owner.getAstContext()->bv(7, 8), "nested");
      if (action == 5) owner.concretizeMemory(m);
      if (action == 6) { inst.setAddress(0x600); inst.setDisassembly("callback metadata"); }
      if (action == 7) {
        auto entry = owner.getSymbolicMemory(m.getAddress());
        if (entry) owner.removeSymbolicExpression(entry);
      }
      if (action == 8) owner.setConcreteMemoryValue(m, 0x22, false);
      if (action == 10 && address_variable) owner.setConcreteVariableValue(address_variable, 0x2000);
      if (action == 11) { owner.getSymbolicMemory(m.getAddress())->isTainted = true; inst.setTaint(true); }
    }, &token));
    attempt([&] { return ctx.createSymbolicMemoryExpression(inst, input, mem, "outer"); });
    state();
    if (action == 1) {
      try { ctx.setConcreteMemoryValue(mem, 3); row("set-probe", ctx.getConcreteMemoryValue(mem, false)); }
      catch (const std::exception& e) { row("set-probe-error", quoted(e.what())); }
    }
    if (action == 9) {
      try { row("get-probe", ctx.getConcreteRegisterValue(base())); }
      catch (const std::exception& e) { row("get-probe-error", quoted(e.what())); }
    }
    row("lea", mem.getAddress(), mem.getLeaAst() ? mem.getLeaAst()->evaluate() : 0, inst.isTainted());
  }
  void wrapper_case(unsigned tag, unsigned config, unsigned symbolic) {
    modes(config);
    setup(4, symbolic);
    auto reg = ctx.getRegister(ctx.getArchitecture() == ARCH_ARM32 ? "r0" : "w0");
    OperandWrapper dst{Register()};
    if (tag == 0) dst = OperandWrapper(mem);
    if (tag == 1) dst = OperandWrapper(reg);
    if (tag == 2) dst = OperandWrapper(Immediate(7, 4));
    attempt([&] { return ctx.createSymbolicExpression(inst, input, dst, "wrapper"); });
    state();
    if (tag == 1) row("register-physical", ctx.getConcreteRegisterValue(ctx.getParentRegister(reg), false));
  }
  void failure_case(unsigned kind, unsigned config) {
    modes(config);
    setup(4, 0);
    attempt([&]() -> SharedSymbolicExpression {
      if (kind == 0) { Context empty; return empty.createSymbolicMemoryExpression(inst, input, mem, ""); }
      if (kind == 1) { Context empty; return empty.createSymbolicExpression(inst, input, OperandWrapper(mem), ""); }
      if (kind == 2) return ctx.createSymbolicMemoryExpression(inst, ctx.getAstContext()->bv(7, 8), mem, "short");
      if (kind == 3) return ctx.createSymbolicExpression(inst, input, OperandWrapper(Immediate(7, 4)), "");
      if (kind == 4) return ctx.createSymbolicExpression(inst, input, OperandWrapper(Register()), "");
      if (kind == 5) { mem = MemoryAccess(); input = ctx.getAstContext()->bv(0, 8); }
      if (kind == 6) { mem.setBits(23, 0); input = ctx.getAstContext()->bv(0x765432, 24); }
      if (kind == 7) { mem.setBits(23, 3); input = ctx.getAstContext()->bv(0x7654, 16); }
      if (kind == 8) {
        ctx.setMode(modes::MEMORY_ARRAY, true);
        mem.setLeaAst(ctx.getAstContext()->bv(0x1000, 8));
      }
      if (kind == 9) ctx.setMode(modes::MEMORY_ARRAY, true);
      if (kind == 10) mem.setAddress(0xfffffffffffffffeULL);
      if (kind == 11) {
        auto segment = ctx.getRegister(ctx.getArchitecture() == ARCH_ARM32 ? "r3" : "x3");
        ctx.setConcreteRegisterValue(segment, 8, false);
        mem.setSegmentRegister(segment);
      }
      row("custom-memory", mem.getAddress(), mem.getSize(), mem.getBitSize(), input->evaluate(), input->getBitvectorSize());
      return ctx.createSymbolicMemoryExpression(inst, input, mem, "custom");
    });
    state();
  }
  void sequence_case(unsigned kind, unsigned config, unsigned symbolic) {
    modes(config == 0 ? 0 : config == 1 ? 1 : 3);
    setup(4, symbolic, false);
    attempt([&] { return ctx.createSymbolicMemoryExpression(inst, input, mem, "first"); });
    row("first-physical", ctx.getConcreteMemoryValue(mem, false));
    const unsigned sizes[] = {1, 2, 4, 8};
    mem = MemoryAccess(kind & 1 ? 0x1001 : 0x1000, sizes[kind]);
    input = ctx.getAstContext()->bv(0xa5, sizes[kind] * 8);
    inst.setAddress(0x500);
    inst.setDisassembly("overlapping store");
    attempt([&] { return ctx.createSymbolicMemoryExpression(inst, input, mem, "second"); });
    state();
    for (unsigned offset = 0; offset < 10; ++offset) {
      auto e = ctx.getSymbolicMemory(0x1000 + offset);
      row("area", offset, unsigned(ctx.getConcreteMemoryValue(0x1000 + offset, false)), e ? int(e->getId()) : -1);
    }
    auto window = ctx.getMemoryAst(MemoryAccess(0x1000, 4));
    row("window", window->evaluate(), window->getBitvectorSize(), window->isSymbolized());
  }
};
}

extern "C" __declspec(dllexport) const char* observe_instruction_memory_write(unsigned arch, unsigned family, unsigned a, unsigned b, unsigned c) {
  static thread_local std::string result;
  try {
    Fixture f(arch);
    if (family == 0) f.memory_case(a, b, c);
    if (family == 1) f.callback_case(a, b, c);
    if (family == 2) f.wrapper_case(a, b, c);
    if (family == 3) f.failure_case(a, b);
    if (family == 4) f.sequence_case(a, b, c);
    f.out << ']';
    result = f.out.str();
  } catch (const std::exception& e) { result = "[[\"fixture-error\"," + quoted(e.what()) + "]]"; }
  return result.c_str();
}
