// Verification transport only: reuse the unchanged defined-field serializer.
#include "../../memory-disassembly-planning/native/observe.cpp"

namespace {
const uint64 block_addresses[] = {0x1000, 0, ~uint64(1), 0xffffffff, 0x100000000, ~uint64(0)};
const unsigned block_sizes[] = {0, 1, 2, 4, 16, 17, ~uint32(0)};

struct BlockFixture : MemoryFixture {
  Fixture donor;
  std::vector<Instruction> sources;
  BasicBlock block, other;
  uint64 start;

  BlockFixture(unsigned a, unsigned address, unsigned size, unsigned construction)
      : MemoryFixture(a, 4, 1, 0, 0, 0), donor(a, 0, 1, 0, 0), start(block_addresses[address]) {
    anchor = donor.anchor;
    expression = donor.expression;
    sources.reserve(3);
    const uint64 offsets[] = {0, 0x123, 0x21};
    const std::string texts[] = {"seed-0", u8"種子", "seed-2"};
    for (unsigned i = 0; i < 3; ++i) {
      sources.emplace_back();
      sources.back() = donor.inst;
      sources.back().setAddress(start + offsets[i]);
      sources.back().setSize(block_sizes[(size + i) % 7]);
      sources.back().setDisassembly(texts[i]);
      sources.back().setThumb(i % 2 == 0);
      step = i;
      snapshot_defined("source", sources.back());
    }
    step = 3;
    if (construction == 0) block = BasicBlock(sources);
    else for (const auto& value : sources) block.add(value);
    show("base", block);
  }

  std::string endpoint(BasicBlock& value, bool first) {
    try { return printed(first ? value.getFirstAddress() : value.getLastAddress()); }
    catch (const std::exception& error) { return error.what(); }
  }

  void show(const std::string& tag, BasicBlock& value) {
    std::ostringstream reference, pointer;
    reference << value;
    pointer << &value;
    row("block", step, std::quoted(tag), value.getSize(), std::quoted(endpoint(value, true)),
        std::quoted(endpoint(value, false)), std::quoted(reference.str()), std::quoted(pointer.str()));
    for (const auto& item : value.getInstructions()) snapshot_defined("item", item);
    ++step;
  }

  void thumbs(const std::string& tag, BasicBlock& value, unsigned limit = ~uint32(0)) {
    // Only call after explicitly initializing every slot, with no later copy construction.
    for (unsigned i = 0; i < value.getSize() && i < limit; ++i)
      row("thumb", step, std::quoted(tag), i, value.getInstructions()[i].isThumb());
  }

  void edit(BasicBlock& value) {
    auto& first = value.getInstructions().front();
    first.setAddress(start + 0x55);
    first.setSize(3);
    first.setDisassembly("edited");
    first.operands.front().getImmediate().setValue(9, 1);
  }

  std::string run_block(unsigned operation) {
    switch (operation) {
      case 0:
        show("empty", other);
        break;
      case 1:
        for (auto position : {uint32(1), ~uint32(0), uint32(0), uint32(0), uint32(0)}) {
          row("remove", step, position, block.remove(position));
          show("removed", block);
        }
        break;
      case 2: {
        BasicBlock copied(block);
        edit(block);
        show("edited", block);
        show("copied", copied);
        break;
      }
      case 3:
        other.getInstructions().reserve(8);
        for (unsigned i = 0; i < 4; ++i) {
          other.getInstructions().emplace_back();
          other.getInstructions().back() = sources[i % 3];
          other.getInstructions().back().setThumb(i % 2 != 0);
        }
        thumbs("assignment-before", other);
        other = block;
        thumbs("assignment-after", other);
        show("assigned", other);
        edit(block);
        show("edited", block);
        show("independent", other);
        break;
      case 4:
        edit(block);
        show("edited", block);
        block.getInstructions().erase(block.getInstructions().begin());
        show("erased", block);
        block.getInstructions().insert(block.getInstructions().begin(), sources[2]);
        show("inserted", block);
        block.getInstructions().clear();
        show("cleared", block);
        break;
      case 5:
        // Native add first makes a local copy, so a member remains a valid source.
        block.add(block.getInstructions().front());
        show("alias-front", block);
        block.add(block.getInstructions().back());
        show("alias-back", block);
        break;
      case 6:
        for (unsigned i = 0; i < block.getSize(); ++i)
          block.getInstructions()[i].setThumb(i % 2 == 0);
        thumbs("self-before", block);
        block = block;
        thumbs("self-after", block);
        show("self-assigned", block);
        row("remove", step, 0, block.remove(0));
        thumbs("erase-after", block);
        show("removed", block);
        break;
      case 7:
        other = block;
        expression->setComment(u8"共有");
        show("shared-source", block);
        show("shared-copy", other);
        break;
      case 8:
        other.getInstructions().emplace_back();
        show("default", other);
        thumbs("default", other);
        other.add(sources[0]);
        show("after-default", other);
        break;
      case 9:
      case 10:
      case 11: {
        unsigned count = operation == 9 ? 3 : operation == 10 ? 2 : 1;
        other.getInstructions().reserve(operation == 11 ? 1 : 8);
        for (unsigned i = 0; i < count; ++i) {
          other.getInstructions().emplace_back();
          other.getInstructions().back().setThumb(i % 2 != 0);
        }
        thumbs("assignment-before", other);
        other = block;
        if (operation != 11) thumbs("assignment-after", other, count);
        show("assigned", other);
        break;
      }
      case 12:
        for (unsigned i = 0; i < block.getSize(); ++i)
          block.getInstructions()[i].setThumb(i % 2 == 0);
        for (auto position : {uint32(1), uint32(1), uint32(0)}) {
          row("remove", step, position, block.remove(position));
          thumbs("erase-after", block);
          show("removed", block);
        }
        break;
    }
    out << ']';
    // std::quoted preserves LF; JSON requires escaping block stream separators.
    std::string result;
    for (char c : out.str()) {
      if (c == '\n') result += "\\n";
      else result += c;
    }
    return result;
  }
};
}

extern "C" __declspec(dllexport) const char* observe_basic_block(
    unsigned arch, unsigned address, unsigned size, unsigned construction, unsigned operation) {
  static thread_local std::string result;
  try { result = BlockFixture(arch, address, size, construction).run_block(operation); }
  catch (const std::exception& error) { result = "\"observer failure: " + std::string(error.what()) + "\""; }
  return result.c_str();
}
