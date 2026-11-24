// Verification transport only: production Rust must never load this observer.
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

template <class T> std::string printed(const T& value) {
  std::ostringstream text;
  text << value;
  return text.str();
}

std::vector<uint8> bytes(const std::string& hex) {
  std::vector<uint8> result;
  for (size_t i = 0; i < hex.size(); i += 2)
    result.push_back(static_cast<uint8>(std::stoul(hex.substr(i, 2), nullptr, 16)));
  return result;
}

std::vector<std::string> program(unsigned arch, unsigned which) {
  const std::vector<std::vector<std::string>> a64 = {
    {"1f2003d5"}, {"00000014", "1f2003d5"}, {"c0035fd6", "1f2003d5"},
    {"200040f9", "1f2003d5"}, {"200080d2", "", "1f2003d5"},
    {"200040f9", "ffffffff", "1f2003d5"}, {"1f2003d51f2003d5"},
    {"0b02008b", "20003bd5", "20f44f38", "200c044e"},
    {"2080228b", "20c0228b", "007508d5", "000080f9"},
    {"", "00", "ffffffff", "1f2003d5"}
  };
  const std::vector<std::vector<std::string>> arm = {
    {"00f020e3"}, {"000000ea", "00f020e3"}, {"1eff2fe1", "00f020e3"},
    {"04001fe5", "020011e7"}, {"010080e2", "", "00f020e3"},
    {"04001fe5", "ffffffff", "00f020e3"}, {"00f020e300f020e3"},
    {"610020e0", "010080e2"}, {"100a00ee", "ba0f07ee", "00f020e3"},
    {"", "00", "ffffffff", "00f020e3"}
  };
  const std::vector<std::vector<std::string>> thumb = {
    {"00bf"}, {"00e0", "00bf"}, {"00bd", "00bf"},
    {"0048", "0130"}, {"0020", "", "00bf"},
    {"0048", "ffffffff", "00bf"}, {"00bf00bf"},
    {"0cbf", "0020", "0120", "0020"}, {"08bf", "08bf", "0020", "00bf"},
    {"", "00", "ffffffff", "00bf"}
  };
  return arch == 2 ? a64[which] : arch == 1 ? thumb[which] : arm[which];
}

struct Fixture {
  Context ctx;
  Instruction inst;
  unsigned arch, address, callback, entry;
  Register pc, reg;
  ast::SharedAbstractNode anchor;
  engines::symbolic::SharedSymbolicExpression expression;
  std::ostringstream out;
  bool first = true, armed = true;
  int tokens[2] = {};
  unsigned step = 0;

  Fixture(unsigned a, unsigned addr, unsigned seed, unsigned cb, unsigned e)
      : arch(a), address(addr), callback(cb), entry(e) {
    out << '[' << std::boolalpha;
    if (arch != 3) {
      ctx.setArchitecture(arch == 2 ? ARCH_AARCH64 : ARCH_ARM32);
      pc = ctx.getRegister("pc");
      reg = ctx.getRegister(arch == 2 ? "x0" : "r0");
      uint64 maximum = arch == 2 ? ~uint64(0) : uint64(0xffffffff);
      uint64 value = address == 1 || address == 3 ? 0x4000 : address == 2 ? maximum : 0;
      ctx.setConcreteRegisterValue(pc, value, false);
      ctx.setThumb(arch == 1);
      ctx.setConcreteMemoryValue(0x8000, 0x5a, false);
    }
    if (seed) {
      uint8 buffer[16];
      for (unsigned i = 0; i < 16; ++i) buffer[i] = 0xa0 + i;
      inst.setOpcode(buffer, 16);
      inst.setArchitecture(ARCH_AARCH64);
      inst.setThreadId(37);
      inst.setType(123);
      inst.setPrefix(triton::arch::x86::ID_PREFIX_LOCK);
      inst.setCodeCondition(triton::arch::arm::ID_CONDITION_EQ);
      inst.setDisassembly("seed");
      inst.setBranch(true);
      inst.setControlFlow(true);
      inst.setConditionTaken(true);
      inst.setTaint(true);
      inst.setThumb(true);
      inst.setWriteBack(true);
      inst.setUpdateFlag(true);
      inst.operands.push_back(OperandWrapper(Immediate(7, 1)));
      if (arch != 3) {
        anchor = ctx.getAstContext()->bv(7, 8);
        MemoryAccess mem(0x9000, 1);
        inst.setLoadAccess(mem, anchor);
        inst.setStoreAccess(mem, anchor);
        inst.setReadRegister(reg, anchor);
        inst.setWrittenRegister(reg, anchor);
        inst.setReadImmediate(Immediate(7, 1), anchor);
        inst.setUndefinedRegister(reg);
        expression = ctx.newSymbolicExpression(anchor, "keep");
        inst.addSymbolicExpression(expression);
      }
    }
    if (callback && arch != 3) {
      ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, ComparableFunctor<void(Context&, const Register&)>(
        [this](Context& owner, const Register& value) {
          row("register", step, value.getId(), owner.isThumb(), physical());
          if (armed && callback >= 2) {
            armed = false;
            owner.setConcreteRegisterValue(pc, 0x5001, false);
            owner.setThumb(!owner.isThumb());
            row("mutation", step, owner.isThumb(), physical());
            if (callback == 3) throw std::runtime_error("pc-stop");
          }
        }, &tokens[0]));
    }
    if (entry && arch != 3) {
      ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, ComparableFunctor<void(Context&, const MemoryAccess&)>(
        [this](Context&, const MemoryAccess&) {
          row("memory-enter", step);
          attempt();
          row("memory-exit", step);
        }, &tokens[1]));
    }
  }

  uint64 physical() {
    return arch == 3 ? 0 : static_cast<uint64>(ctx.getConcreteRegisterValue(pc, false));
  }

  void comma() {
    if (!first) out << ',';
    first = false;
  }

  template <class... T> void row(const char* label, const T&... values) {
    comma();
    out << '[' << std::quoted(label);
    ((out << ',' << values), ...);
    out << ']';
  }

  void properties(const arm::ArmOperandProperties& value) {
    out << '[' << value.getShiftType() << ',' << value.getShiftImmediate() << ','
        << value.getShiftRegister() << ',' << value.getExtendType() << ','
        << value.getExtendSize() << ',' << value.getVASType() << ','
        << value.getVectorIndex() << ',' << value.isSubtracted() << ']';
  }

  void reg_state(const Register& value) {
    out << '[' << value.getId() << ',' << std::quoted(value.getName()) << ','
        << value.getParent() << ',' << value.getBitSize() << ',' << value.getSize() << ','
        << value.getHigh() << ',' << value.getLow() << ',' << value.isMutable() << ',';
    properties(value);
    out << ',' << std::quoted(printed(value)) << ']';
  }

  void immediate(const Immediate& value) {
    out << '[' << std::quoted(printed(value.getValue())) << ',' << value.getBitSize() << ','
        << value.getSize() << ',' << value.getHigh() << ',' << value.getLow() << ',';
    properties(value);
    out << ',' << std::quoted(printed(value)) << ']';
  }

  void memory(const MemoryAccess& value) {
    out << '[' << std::quoted(printed(value.getAddress())) << ',' << value.getBitSize() << ','
        << value.getSize() << ',' << value.getHigh() << ',' << value.getLow() << ','
        << std::quoted(printed(value.getPcRelative())) << ',';
    reg_state(value.getConstSegmentRegister()); out << ',';
    reg_state(value.getConstBaseRegister()); out << ',';
    reg_state(value.getConstIndexRegister()); out << ',';
    immediate(value.getConstDisplacement()); out << ',';
    immediate(value.getConstScale());
    out << ',' << bool(value.getLeaAst()) << ',' << std::quoted(printed(value)) << ']';
  }

  void operands() {
    out << '[';
    bool start = true;
    for (const auto& value : inst.operands) {
      if (!start) out << ',';
      start = false;
      out << '[' << value.getType() << ',' << value.getBitSize() << ',' << value.getSize() << ','
          << value.getHigh() << ',' << value.getLow() << ',' << std::quoted(printed(value)) << ',';
      immediate(value.getConstImmediate()); out << ',';
      reg_state(value.getConstRegister()); out << ',';
      memory(value.getConstMemory()); out << ']';
    }
    out << ']';
  }

  template <class T, class Emit> void effects(T& values, Emit emit) {
    out << '[';
    bool start = true;
    for (const auto& value : values) {
      if (!start) out << ',';
      start = false;
      out << '['; emit(value.first);
      out << ',' << (value.second == anchor) << ',' << std::quoted(printed(value.second->evaluate())) << ']';
    }
    out << ']';
  }

  void snapshot(const char* label) {
    comma();
    out << '[' << std::quoted(label) << ',' << step << ",{\"address\":"
        << std::quoted(printed(inst.getAddress())) << ",\"next\":" << std::quoted(printed(inst.getNextAddress()))
        << ",\"architecture\":" << inst.getArchitecture() << ",\"thread\":" << inst.getThreadId()
        << ",\"type\":" << inst.getType() << ",\"prefix\":" << inst.getPrefix()
        << ",\"condition\":" << inst.getCodeCondition() << ",\"size\":" << inst.getSize()
        << ",\"text\":" << std::quoted(inst.getDisassembly()) << ",\"printed\":" << std::quoted(printed(inst))
        << ",\"branch\":" << inst.isBranch() << ",\"control\":" << inst.isControlFlow()
        << ",\"taken\":" << inst.isConditionTaken() << ",\"tainted\":" << inst.isTainted()
        << ",\"thumb\":" << inst.isThumb() << ",\"writeback\":" << inst.isWriteBack()
        << ",\"update\":" << inst.isUpdateFlag() << ",\"symbolized\":" << inst.isSymbolized()
        << ",\"cpu_thumb\":" << ctx.isThumb() << ",\"pc\":" << std::quoted(printed(physical()))
        << ",\"buffer\":[";
    for (unsigned i = 0; i < 16; ++i) { if (i) out << ','; out << unsigned(inst.getOpcode()[i]); }
    out << "],\"operands\":"; operands();
    out << ",\"loads\":"; effects(inst.getLoadAccess(), [this](const MemoryAccess& v) { memory(v); });
    out << ",\"stores\":"; effects(inst.getStoreAccess(), [this](const MemoryAccess& v) { memory(v); });
    out << ",\"reads\":"; effects(inst.getReadRegisters(), [this](const Register& v) { reg_state(v); });
    out << ",\"writes\":"; effects(inst.getWrittenRegisters(), [this](const Register& v) { reg_state(v); });
    out << ",\"immediates\":"; effects(inst.getReadImmediates(), [this](const Immediate& v) { immediate(v); });
    out << ",\"undefined\":[";
    bool start = true;
    for (const auto& v : inst.getUndefinedRegisters()) { if (!start) out << ','; start = false; reg_state(v); }
    out << "],\"expressions\":[";
    start = true;
    for (const auto& v : inst.symbolicExpressions) {
      if (!start) out << ','; start = false;
      out << '[' << (v == expression) << ',' << (v->getAst() == anchor) << ','
          << v->getId() << ',' << v->getAddress() << ',' << std::quoted(v->getComment()) << ','
          << std::quoted(v->getDisassembly()) << ',' << std::quoted(printed(v->getAst()->evaluate())) << ']';
    }
    out << "]}]";
  }

  void attempt() {
    try {
      ctx.disassembly(inst);
      row("status", step, true, std::quoted(std::string()));
    } catch (const std::exception& error) {
      row("status", step, false, std::quoted(std::string(error.what())));
    }
  }

  std::string run(unsigned which) {
    for (const auto& code : program(arch, which)) {
      auto data = bytes(code);
      uint8 empty = 0;
      inst.setOpcode(data.empty() ? &empty : data.data(), static_cast<uint32>(data.size()));
      inst.setAddress(address == 3 ? 0x1000 : address == 4 ? ~uint64(0) : 0);
      snapshot("before");
      if (entry && arch != 3) ctx.getConcreteMemoryValue(0x8000);
      else attempt();
      snapshot("after");
      ++step;
    }
    out << ']';
    return out.str();
  }
};
}

extern "C" __declspec(dllexport) const char* observe_context_disassembly(
    unsigned arch, unsigned program, unsigned address, unsigned seed, unsigned callback, unsigned entry) {
  static thread_local std::string result;
  try { result = Fixture(arch, address, seed, callback, entry).run(program); }
  catch (const std::exception& error) { result = "\"observer failure: " + std::string(error.what()) + "\""; }
  return result.c_str();
}
