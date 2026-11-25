// Verification transport only; production Rust must never load this observer.
#include "../../context-disassembly-planning/native/observe.cpp"

namespace {
const unsigned counts[] = {0, 1, 2, 5};

struct MemoryFixture : Fixture {
  unsigned which, count_index, action, route;
  uint64 start;
  unsigned reads = 0;
  bool changed = false, inside = false;
  int memory_token = 0, register_token = 0;

  MemoryFixture(unsigned a, unsigned p, unsigned addr, unsigned n, unsigned cb, unsigned e)
      : Fixture(a, 0, 0, 0, 0), which(p), count_index(n), action(cb), route(e) {
    const uint64 addresses[] = {0x1000, 0, ~uint64(1), 0xffffffff, 0x100000000};
    start = addresses[addr];
    if (arch == 3) return;
    ctx.setConcreteRegisterValue(pc, 0x4000, false);
    ctx.setThumb(arch == 1);
    const std::string nop = arch == 2 ? "1f2003d5" : arch == 1 ? "00bf" : "00f020e3";
    const std::string branch = arch == 2 ? "00000014" : arch == 1 ? "00e0" : "000000ea";
    const std::string ret = arch == 2 ? "c0035fd6" : arch == 1 ? "00bd" : "1eff2fe1";
    std::string code;
    switch (which) {
      case 0: code = nop + nop + nop; break;
      case 1: code = branch + nop + ret; break;
      case 2: code = "ffffffff"; break;
      case 3: code = nop + "ffffffff"; break;
      case 4: break;
      case 5: code = nop.substr(0, 2); break;
      case 6: code = nop; break;
      case 7: code = nop.substr(0, nop.size() - 2); break;
      case 8: code = arch == 1 ? "0cbf002001200020" : arch == 2 ? "200040f91f2003d5" : "04001fe500f020e3"; break;
      case 9: code = arch == 1 ? "08bf08bf002000bf" : arch == 2 ? "000080f91f2003d5" : "100a00ee00f020e3"; break;
      case 10: code = ret + nop; break;
      case 11: code = nop + nop + nop + nop + nop + nop; break;
    }
    auto data = bytes(code);
    if (!data.empty()) ctx.setConcreteMemoryAreaValue(start, data, false);
    if (which == 6) ctx.setConcreteMemoryAreaValue(start + 2 * bytes(nop).size(), bytes(nop), false);
    ctx.setConcreteMemoryAreaValue(0xa000, bytes(nop), false);
    ctx.setConcreteMemoryValue(0xb000, 0x5a, false);
    if (action || route == 1) {
      ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, ComparableFunctor<void(Context&, const MemoryAccess&)>(
        [this](Context& owner, const MemoryAccess& memory) {
          if (route == 1 && memory.getAddress() == 0xb000 && !inside) {
            row("entry", step, std::quoted(std::string("memory")));
            inside = true; attempt_memory(); inside = false;
            row("exit", step); return;
          }
          row("memory", step, memory.getAddress(), memory.getSize(), owner.isThumb(), physical());
          ++reads;
          if (action == 3 && reads == 3) throw std::runtime_error("fetch-stop");
          if (action == 9 && reads == 17) throw std::runtime_error("later-fetch-stop");
          if (action == 11 && reads == 3) {
            changed = true;
            owner.setConcreteMemoryValue(start, 0xff, false);
            owner.setConcreteMemoryValue(start + 3, 0xff, false);
            row("mid-patch", step, start, start + 3);
          }
          if (changed) return;
          if (action == 2) {
            changed = true;
            owner.setConcreteMemoryValue(memory.getAddress(), 0xff, false);
            row("patch", step, memory.getAddress(), 255);
          } else if (action == 4) {
            changed = true;
            owner.setConcreteRegisterValue(pc, 0x5001, false);
            owner.setThumb(!owner.isThumb());
            row("mode", step, owner.isThumb(), physical());
          } else if (action == 7) {
            changed = true;
            row("nested-enter", step);
            try {
              auto nested = owner.disassembly(uint64(0xa000), usize(1));
              row("nested-result", step, true, nested.size(), std::quoted(std::string()));
              for (const auto& value : nested) snapshot_defined("nested-instruction", value);
            } catch (const std::exception& error) {
              row("nested-result", step, false, 0, std::quoted(std::string(error.what())));
            }
            row("nested-exit", step);
          } else if (action == 8) {
            changed = true;
            owner.clearConcreteMemoryValue(start, 32);
            row("clear", step, start, 32);
          } else if (action == 10) {
            changed = true;
            const_cast<MemoryAccess&>(memory).setAddress(0xa000);
            row("descriptor", step, memory.getAddress(), memory.getSize());
          }
        }, &memory_token));
    }
    if (action || route == 2) {
      ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, ComparableFunctor<void(Context&, const Register&)>(
        [this](Context& owner, const Register& value) {
          if (route == 2 && value.getId() == reg.getId() && !inside) {
            row("entry", step, std::quoted(std::string("register")));
            inside = true; attempt_memory(); inside = false;
            row("exit", step); return;
          }
          row("register", step, value.getId(), owner.isThumb(), physical());
          if (!changed && (action == 5 || action == 6)) {
            changed = true;
            owner.setConcreteRegisterValue(pc, 0x5001, false);
            owner.setThumb(!owner.isThumb());
            row("mode", step, owner.isThumb(), physical());
            if (action == 6) throw std::runtime_error("pc-stop");
          }
        }, &register_token));
    }
  }

  void snapshot_defined(const char* label, const Instruction& value);

  void attempt_memory() {
    try {
      auto result = ctx.disassembly(start, usize(counts[count_index]));
      row("result", step, true, result.size(), std::quoted(std::string()));
      for (const auto& value : result) snapshot_defined("instruction", value);
    } catch (const std::exception& error) {
      row("result", step, false, 0, std::quoted(std::string(error.what())));
    }
  }

  void state() {
    row("state", step, arch != 3 && ctx.isThumb(), physical());
    if (arch == 3) return;
    comma(); out << "[\"memory-state\"," << step << ",[";
    for (unsigned i = 0; i < 32; ++i) {
      if (i) out << ',';
      auto at = start + i;
      out << '[' << at << ',' << ctx.isConcreteMemoryValueDefined(at) << ','
          << unsigned(ctx.getConcreteMemoryValue(at, false)) << ']';
    }
    out << "]]";
  }

  std::string run_memory() {
    for (step = 0; step < 2; ++step) {
      state();
      if (arch != 3 && route == 1) ctx.getConcreteMemoryValue(0xb000);
      else if (arch != 3 && route == 2) ctx.getConcreteRegisterValue(reg);
      else attempt_memory();
      state();
    }
    out << ']';
    return out.str();
  }
};

void MemoryFixture::snapshot_defined(const char* label, const Instruction& value) {
    // Native copy omits Thumb; serialize only initialized fields, never isThumb().
    inst = value;
    comma();
    out << '[' << std::quoted(label) << ',' << step << ",{\"address\":"
        << std::quoted(printed(inst.getAddress())) << ",\"next\":" << std::quoted(printed(inst.getNextAddress()))
        << ",\"architecture\":" << inst.getArchitecture() << ",\"thread\":" << inst.getThreadId()
        << ",\"type\":" << inst.getType() << ",\"prefix\":" << inst.getPrefix()
        << ",\"condition\":" << inst.getCodeCondition() << ",\"size\":" << inst.getSize()
        << ",\"text\":" << std::quoted(inst.getDisassembly()) << ",\"printed\":" << std::quoted(printed(inst))
        << ",\"branch\":" << inst.isBranch() << ",\"control\":" << inst.isControlFlow()
        << ",\"taken\":" << inst.isConditionTaken() << ",\"tainted\":" << inst.isTainted()
        << ",\"writeback\":" << inst.isWriteBack()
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

}

extern "C" __declspec(dllexport) const char* observe_memory_disassembly(
    unsigned arch, unsigned program, unsigned address, unsigned count, unsigned callback, unsigned entry) {
  static thread_local std::string result;
  try { result = MemoryFixture(arch, program, address, count, callback, entry).run_memory(); }
  catch (const std::exception& error) { result = "\"observer failure: " + std::string(error.what()) + "\""; }
  return result.c_str();
}
