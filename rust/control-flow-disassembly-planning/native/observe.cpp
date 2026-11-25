// Verification transport only; reuse the complete defined-field serializer without reading copied Thumb.
#include "../../memory-disassembly-planning/native/observe.cpp"

namespace {
struct StopFixture : MemoryFixture {
  bool composition;
  unsigned selected;

  StopFixture(unsigned a, unsigned p, unsigned addr, unsigned cb, unsigned e, unsigned model)
      : MemoryFixture(a, p < 12 ? p : 4, addr, 0, 0, 0), composition(model != 0), selected(p) {
    action = cb;
    route = e;
    if (arch == 3) return;
    const std::string nop = arch == 2 ? "1f2003d5" : arch == 1 ? "00bf" : "00f020e3";
    const std::string branch = arch == 2 ? "00000014" : arch == 1 ? "00e0" : "000000ea";
    const std::string ret = arch == 2 ? "c0035fd6" : arch == 1 ? "00bd" : "1eff2fe1";
    if (p >= 12) {
      const std::string programs[] = {
        nop + branch + "ffffffff", nop + ret + "ffffffff",
        arch == 1 ? "0cbf00bd002000bf" : nop + ret + nop,
        arch == 1 ? "0cbf00e0002000bf" : nop + branch + nop,
        arch == 2 ? "00000094ffffffff" : arch == 1 ? "00f000f8ffffffff" : "000000ebffffffff"
      };
      ctx.setConcreteMemoryAreaValue(start, bytes(programs[p - 12]), false);
    }
    ctx.setConcreteMemoryAreaValue(0xa000, bytes(ret + "ffffffff"), false);
    if (action || route == 1) {
      ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, ComparableFunctor<void(Context&, const MemoryAccess&)>(
        [this](Context& owner, const MemoryAccess& memory) {
          if (route == 1 && memory.getAddress() == 0xb000 && !inside) {
            row("entry", step, std::quoted(std::string("memory")));
            inside = true; attempt_stop(); inside = false;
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
          } else if (action == 7 || action == 12) {
            changed = true;
            row("nested-enter", step);
            try {
              auto nested = action == 7 ? BasicBlock(owner.disassembly(uint64(0xa000), usize(1)))
                                        : decode(0xa000);
              row("nested-result", step, true, nested.getSize(), std::quoted(std::string()));
              for (const auto& value : nested.getInstructions()) snapshot_defined("nested-instruction", value);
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
            inside = true; attempt_stop(); inside = false;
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

  BasicBlock decode(uint64 cursor) {
    if (!composition) return ctx.disassembly(cursor);
    if (arch == 3)
      throw std::runtime_error("Context::checkArchitecture(): You must define an architecture.");
    std::vector<Instruction> values;
    // Only the outer orchestration is modeled; decoding still uses the actual native CPU.
    while (ctx.isConcreteMemoryValueDefined(cursor)) {
      auto data = ctx.getConcreteMemoryAreaValue(cursor, 16);
      Instruction current(cursor, data.data(), static_cast<uint32>(data.size()));
      ctx.disassembly(current);
      values.push_back(current);
      cursor += current.getSize();
      if (values.back().isControlFlow()) break;
    }
    return BasicBlock(values);
  }

  void attempt_stop() {
    try {
      auto block = decode(start);
      row("result", step, true, block.getSize(), std::quoted(std::string()));
      std::ostringstream display;
      display << block;
      row("block", step, block.getSize(), std::quoted(display.str()));
      try { row("first", step, true, block.getFirstAddress(), std::quoted(std::string())); }
      catch (const std::exception& error) { row("first", step, false, 0, std::quoted(std::string(error.what()))); }
      try { row("last", step, true, block.getLastAddress(), std::quoted(std::string())); }
      catch (const std::exception& error) { row("last", step, false, 0, std::quoted(std::string(error.what()))); }
      for (const auto& value : block.getInstructions()) snapshot_defined("instruction", value);
    } catch (const std::exception& error) {
      row("result", step, false, 0, std::quoted(std::string(error.what())));
    }
  }

  std::string run_stop() {
    for (step = 0; step < 2; ++step) {
      state();
      if (arch != 3 && route == 1) ctx.getConcreteMemoryValue(0xb000);
      else if (arch != 3 && route == 2) ctx.getConcreteRegisterValue(reg);
      else attempt_stop();
      if (arch != 3) {
        const auto code = bytes(arch == 2 ? "1f2003d5" : ctx.isThumb() ? "0020" : "00f020e3");
        Instruction probe(0xc000, code.data(), static_cast<uint32>(code.size()));
        try {
          ctx.disassembly(probe);
          row("probe-status", step, true, std::quoted(std::string()));
        } catch (const std::exception& error) {
          row("probe-status", step, false, std::quoted(std::string(error.what())));
        }
        snapshot_defined("probe", probe);
      }
      state();
    }
    out << ']';
    std::string result;
    for (char c : out.str()) {
      if (c == '\n') result += "\\n";
      else result += c;
    }
    return result;
  }
};
}

extern "C" __declspec(dllexport) const char* observe_control_flow_disassembly(
    unsigned arch, unsigned program, unsigned address, unsigned callback, unsigned entry, unsigned composition) {
  static thread_local std::string result;
  try { result = StopFixture(arch, program, address, callback, entry, composition).run_stop(); }
  catch (const std::exception& error) { result = "\"observer failure: " + std::string(error.what()) + "\""; }
  return result.c_str();
}
