// Verification transport only: retain the prior complete defined-field serializer.
#include "../../memory-disassembly-planning/native/observe.cpp"

namespace {
const uint64 block_starts[] = {0, 0x1000, ~uint64(1), 0xffffffff, 0x100000000, ~uint64(0)};

struct DecodeBlockFixture : MemoryFixture {
  Fixture donor;
  BasicBlock block;
  unsigned action, entry_route;
  bool explicit_address, composition, fired = false, entering = false;
  uint64 base;
  int entry_memory_token = 0, entry_register_token = 0;

  DecodeBlockFixture(unsigned a, unsigned p, unsigned addr, unsigned cb, unsigned entry,
                     unsigned seed, unsigned explicit_addr, unsigned model)
      : MemoryFixture(a, 4, 0, 0, 0, 0), donor(a, 0, seed, 0, 0),
        action(cb), entry_route(entry), explicit_address(explicit_addr != 0),
        composition(model != 0), base(block_starts[addr]) {
    anchor = donor.anchor;
    expression = donor.expression;
    const auto codes = p == 0 ? std::vector<std::string>{} : program(a, p - 1);
    auto& slots = block.getInstructions();
    // Finish all vector growth before initializing or reading any per-slot Thumb.
    slots.resize(codes.size());
    for (unsigned i = 0; i < slots.size(); ++i) {
      slots[i] = donor.inst;
      auto data = bytes(codes[i]);
      uint8 empty = 0;
      slots[i].setOpcode(data.empty() ? &empty : data.data(), static_cast<uint32>(data.size()));
      slots[i].setAddress(0x9000 + i * 0x123);
      slots[i].setThumb(i % 2 == 0);
    }
    if (arch == 3) return;
    ctx.setConcreteRegisterValue(pc, 0x4000, false);
    ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, ComparableFunctor<void(Context&, const Register&)>(
      [this](Context& owner, const Register& value) {
        if (entry_route == 2 && value.getId() == reg.getId() && !entering) {
          row("entry", step, std::quoted(std::string("register")));
          entering = true; attempt_block(); entering = false;
          row("exit", step); return;
        }
        if (!action) return;
        row("register", step, value.getId(), owner.isThumb(), physical());
        if (action == 1 || fired) return;
        fired = true;
        if (action == 2 || action == 3) {
          owner.setConcreteRegisterValue(pc, 0x5001, false);
          owner.setThumb(!owner.isThumb());
          row("mutation", step, owner.isThumb(), physical());
          if (action == 3) throw std::runtime_error("pc-stop");
        } else {
          BasicBlock nested;
          auto& nested_slots = nested.getInstructions();
          nested_slots.resize(1);
          const auto code = bytes(arch == 2 ? "1f2003d5" : owner.isThumb() ? "00bf" : "00f020e3");
          nested_slots[0].setOpcode(code.data(), static_cast<uint32>(code.size()));
          row("nested-enter", step);
          try { decode(nested, 0x6000); row("nested-status", step, true, std::quoted(std::string())); }
          catch (const std::exception& error) { row("nested-status", step, false, std::quoted(std::string(error.what()))); }
          snapshot_defined("nested", nested_slots[0]);
          row("nested-thumb", step, nested_slots[0].isThumb());
          row("nested-exit", step);
        }
      }, &entry_register_token));
    if (entry_route == 1) {
      ctx.addCallback(GET_CONCRETE_MEMORY_VALUE, ComparableFunctor<void(Context&, const MemoryAccess&)>(
        [this](Context&, const MemoryAccess&) {
          row("entry", step, std::quoted(std::string("memory")));
          attempt_block();
          row("exit", step);
        }, &entry_memory_token));
    }
  }

  void decode(BasicBlock& value, uint64 address) {
    if (!composition) { ctx.disassembly(value, address); return; }
    // Decompose only the outer loop; the native single-instruction decoder remains the oracle.
    if (arch == 3)
      throw std::runtime_error("Context::checkArchitecture(): You must define an architecture.");
    for (auto& item : value.getInstructions()) {
      item.setAddress(address);
      ctx.disassembly(item);
      address += item.getSize();
    }
  }

  void attempt_block() {
    try {
      if (composition || explicit_address) decode(block, explicit_address ? base : 0);
      else ctx.disassembly(block);
      row("status", step, true, std::quoted(std::string()));
    } catch (const std::exception& error) {
      row("status", step, false, std::quoted(std::string(error.what())));
    }
  }

  void show(const char* label) {
    std::ostringstream text;
    text << block;
    row("block", step, std::quoted(std::string(label)), block.getSize(),
        std::quoted(text.str()), ctx.isThumb(), physical());
    unsigned index = 0;
    for (const auto& value : block.getInstructions()) {
      snapshot_defined("item", value);
      // These live slots were initialized after growth and never copied or reallocated.
      row("slot-thumb", step, index++, value.isThumb());
    }
  }

  std::string run_block() {
    for (step = 0; step < 2; ++step) {
      show("before");
      if (arch != 3 && entry_route == 1) ctx.getConcreteMemoryValue(0x8000);
      else if (arch != 3 && entry_route == 2) ctx.getConcreteRegisterValue(reg);
      else attempt_block();
      show("after");
    }
    out << ']';
    // std::quoted leaves block display's LF separators literal; JSON must escape them.
    std::string result;
    for (char c : out.str()) {
      if (c == '\n') result += "\\n";
      else result += c;
    }
    return result;
  }
};
}

extern "C" __declspec(dllexport) const char* observe_block_disassembly(
    unsigned arch, unsigned program_id, unsigned address, unsigned callback, unsigned entry,
    unsigned seed, unsigned explicit_address, unsigned composition) {
  static thread_local std::string result;
  try {
    result = DecodeBlockFixture(arch, program_id, address, callback, entry, seed,
                               explicit_address, composition).run_block();
  } catch (const std::exception& error) {
    result = "\"observer failure: " + std::string(error.what()) + "\"";
  }
  return result.c_str();
}
