#include <algorithm>

// Verification transport only; reuse the complete defined-field serializer without reading copied Thumb.
#include "../../memory-disassembly-planning/native/observe.cpp"

namespace {
struct FilterFixture;
thread_local FilterFixture* active_filter = nullptr;
bool invoke_filter(std::vector<Instruction>& values);

struct FilterFixture : MemoryFixture {
  bool composition;
  unsigned selected, filter_mode, calls = 0;

  FilterFixture(unsigned a, unsigned p, unsigned addr, unsigned cb, unsigned e, unsigned f, unsigned model)
      : MemoryFixture(a, p < 12 ? p : 4, addr, 0, 0, 0), composition(model != 0), selected(p), filter_mode(f) {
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
    if (action || route == 1 || route == 3) {
      ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, ComparableFunctor<void(Context&, const MemoryAccess&)>(
        [this](Context& owner, const MemoryAccess& memory) {
          if ((route == 1 || route == 3) && memory.getAddress() == 0xb000 && !inside) {
            row("entry", step, std::quoted(std::string("memory")));
            inside = true; attempt_filter(route >= 3); inside = false;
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
                                        : BasicBlock(owner.disassembly(uint64(0xa000), usize(1)));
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
    if (action || route == 2 || route == 4) {
      ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, ComparableFunctor<void(Context&, const Register&)>(
        [this](Context& owner, const Register& value) {
          if ((route == 2 || route == 4) && value.getId() == reg.getId() && !inside) {
            row("entry", step, std::quoted(std::string("register")));
            inside = true; attempt_filter(route >= 3); inside = false;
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

  bool filter(std::vector<Instruction>& values) {
    ++calls;
    row("filter-enter", step, calls, values.size());
    for (const auto& value : values) snapshot_defined("filter-before", value);
    bool stop = false;
    if (filter_mode == 0) stop = true;
    else if (filter_mode == 2) stop = calls >= 2;
    else if (filter_mode == 3) stop = values.back().isControlFlow();
    else if (filter_mode == 4 || filter_mode == 5) {
      values.clear(); stop = filter_mode == 4;
    } else if (filter_mode == 6) {
      if (values.size() > 1) values.erase(values.begin());
      stop = calls >= 3;
    } else if (filter_mode == 7) {
      values.back().setAddress(0x9000 + calls); stop = calls >= 3;
    } else if (filter_mode == 8) {
      values.back().setSize(0); stop = calls >= 3;
    } else if (filter_mode == 9) {
      auto copy = values.back(); values.push_back(copy); stop = true;
    } else if (filter_mode == 10) {
      std::reverse(values.begin(), values.end()); stop = calls >= 3;
    } else if (filter_mode == 11 || (filter_mode == 19 && calls == 2)) {
      if (filter_mode == 19) {
        ctx.setConcreteRegisterValue(pc, 0x6001, false);
        row("filter-pc", step, ctx.isThumb(), physical());
      }
      row("filter-throw", step, calls);
      throw std::runtime_error(filter_mode == 11 ? "filter-stop" : "later-filter-stop");
    } else if (filter_mode == 12) {
      ctx.clearConcreteMemoryValue(start, 32);
      row("filter-clear", step, start, 32);
    } else if (filter_mode == 13) {
      if (calls == 1) {
        ctx.setConcreteRegisterValue(pc, 0x5001, false);
        ctx.setThumb(!ctx.isThumb());
        row("filter-mode", step, ctx.isThumb(), physical());
      }
      stop = calls >= 2;
    } else if (filter_mode == 14 || filter_mode == 15 || filter_mode == 23) {
      if (calls == 1) {
        row("filter-nested-enter", step);
        try {
          auto nested = filter_mode == 14 ? BasicBlock(ctx.disassembly(uint64(0xa000), usize(1)))
                                          : filter_mode == 15 ? ctx.disassembly(uint64(0xa000))
                                          : ctx.disassembly(uint64(0xa000), +[](std::vector<Instruction>&) { return true; });
          row("filter-nested-result", step, true, nested.getSize(), std::quoted(std::string()));
          for (const auto& value : nested.getInstructions()) snapshot_defined("filter-nested-instruction", value);
        } catch (const std::exception& error) {
          row("filter-nested-result", step, false, 0, std::quoted(std::string(error.what())));
        }
        row("filter-nested-exit", step);
      }
      stop = calls >= 2;
    } else if (filter_mode == 17) {
      values.pop_back();
    } else if (filter_mode == 18) {
      Instruction copy(values.back()); copy.setAddress(0x7777); copy.setSize(1);
      values.clear(); values.push_back(copy); stop = true;
    } else if (filter_mode == 21) {
      values.back().setSize(0xffffffff); stop = calls >= 3;
    } else if (filter_mode == 22) {
      values.back().setThumb(true);
      row("filter-thumb-written", step, true); stop = true;
    } else if (filter_mode == 20) {
      stop = values.size() >= 3;
    }
    for (const auto& value : values) snapshot_defined("filter-after", value);
    row("filter-return", step, calls, stop, values.size());
    return stop;
  }

  BasicBlock decode(uint64 cursor) {
    auto previous = active_filter;
    active_filter = this;
    try {
      BasicBlock result;
      auto callback = filter_mode == 16 ? nullptr : invoke_filter;
      if (!composition) result = ctx.disassembly(cursor, callback);
      else {
        if (arch == 3)
          throw std::runtime_error("Context::checkArchitecture(): You must define an architecture.");
        if (!callback)
          throw std::runtime_error("Architecture::disassembly(): Incorrect filterCallback.");
        std::vector<Instruction> values;
        // The independent outer loop keeps the decoded temporary's cursor separate from mutable output.
        while (ctx.isConcreteMemoryValueDefined(cursor)) {
          auto data = ctx.getConcreteMemoryAreaValue(cursor, 16);
          Instruction current(cursor, data.data(), static_cast<uint32>(data.size()));
          ctx.disassembly(current);
          values.push_back(current);
          cursor += current.getSize();
          if (callback(values)) break;
        }
        result = BasicBlock(values);
      }
      active_filter = previous;
      return result;
    } catch (...) {
      active_filter = previous;
      throw;
    }
  }

  void attempt_filter(bool propagate = false) {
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
      if (propagate) throw;
    }
  }

  std::string run_filter() {
    for (step = 0; step < 2; ++step) {
      calls = 0;
      state();
      try {
        if (arch != 3 && (route == 1 || (route == 3 && step == 0))) ctx.getConcreteMemoryValue(0xb000);
        else if (arch != 3 && (route == 2 || (route == 4 && step == 0))) ctx.getConcreteRegisterValue(reg);
        else attempt_filter();
      } catch (const std::exception& error) {
        row("entry-error", step, std::quoted(std::string(error.what())));
      }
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

bool invoke_filter(std::vector<Instruction>& values) { return active_filter->filter(values); }
}

extern "C" __declspec(dllexport) const char* observe_filter_disassembly(
    unsigned arch, unsigned program, unsigned address, unsigned callback, unsigned entry, unsigned filter, unsigned composition) {
  static thread_local std::string result;
  try { result = FilterFixture(arch, program, address, callback, entry, filter, composition).run_filter(); }
  catch (const std::exception& error) { result = "\"observer failure: " + std::string(error.what()) + "\""; }
  return result.c_str();
}
