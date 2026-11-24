// Isolate callback-supplied array sorts without changing either frozen observer.
#include "../../native/observe.cpp"

extern "C" __declspec(dllexport) const char* observe_array_width(
    unsigned arch, unsigned target, unsigned width, unsigned optimized, unsigned address) {
  static thread_local std::string result;
  try {
    Fixture fixture(arch, target, 0, address);
    int token = 0;
    bool fired = false;
    fixture.ctx.addCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(
      [&](Context& owner, const SharedAbstractNode& node) {
        if (!fired && node->isArray()) {
          fired = true;
          return owner.getAstContext()->array(width ? 16 : 8);
        }
        return node;
      }, &token));
    fixture.run(2, optimized, 0);
    auto store = fixture.ctx.getSymbolicMemory(fixture.original)->getAst();
    fixture.row("array-index-width", store->getChildren().at(1)->getBitvectorSize());
    fixture.out << ']';
    result = fixture.out.str();
  } catch (const std::exception& error) {
    result = "[[\"fixture-error\"," + quoted(error.what()) + "]]";
  }
  return result.c_str();
}
