// Reuse the frozen fixture without changing its evidence or observation code.
#include "../../native/observe.cpp"

extern "C" __declspec(dllexport) const char* observe_memory_supplement(
    unsigned arch, unsigned target, unsigned family, unsigned storage,
    unsigned optimized, unsigned prepopulate, unsigned address) {
  static thread_local std::string result;
  try {
    Fixture fixture(arch, target, family == 0 ? 1 : 0, address);
    if (family == 0) {
      fixture.ctx.setMode(modes::ONLY_ON_SYMBOLIZED, true);
    } else {
      const auto& base = fixture.ctx.getRegister(arch ? "x1" : "r1");
      fixture.ctx.setConcreteRegisterValue(base, 0x4000, false);
      fixture.memory.setBaseRegister(base);
      fixture.memory.setScale(Immediate(1, base.getSize()));
      fixture.memory.setDisplacement(Immediate(0, base.getSize()));
      fixture.memory.setLeaAst(fixture.ctx.getAstContext()->bv(fixture.original, base.getBitSize()));
    }
    fixture.run(storage, optimized, prepopulate);
    auto lea = fixture.memory.getLeaAst();
    fixture.row("supplement", family, fixture.memory.getAddress(),
                lea ? lea->evaluate() : uint512(0), lea ? lea->getBitvectorSize() : 0u);
    fixture.out << ']';
    result = fixture.out.str();
  } catch (const std::exception& error) {
    result = "[[\"fixture-error\"," + quoted(error.what()) + "]]";
  }
  return result.c_str();
}
