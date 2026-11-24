// Add finite conversion-error probes without changing the frozen observer or its inputs.
#include <iostream>
#include "../../context-disassembly-planning/native/observe.cpp"

/** Print complete before/error/after rows for two explicit ARM conversion errors. */
int main() {
  for (const auto& code : {"000ab7ee", "ba0f07ee"}) {
    Fixture fixture(0, 3, 0, 0, 0);
    auto data = bytes(code);
    fixture.inst.setOpcode(data.data(), static_cast<triton::uint32>(data.size()));
    fixture.inst.setAddress(0x1000);
    fixture.snapshot("before");
    fixture.attempt();
    fixture.snapshot("after");
    fixture.out << ']';
    std::cout << fixture.out.str() << '\n';
  }
}
