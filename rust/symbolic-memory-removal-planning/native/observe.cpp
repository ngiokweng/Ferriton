#include <iomanip>
#include <memory>
#include <sstream>
#include <stdexcept>
#include <string>

#include <triton/architecture.hpp>
#include <triton/astContext.hpp>
#include <triton/exceptions.hpp>
#include <triton/symbolicEngine.hpp>

namespace {
using namespace triton;
using namespace triton::engines::symbolic;

struct Fixture {
  arch::Architecture cpu;
  modes::SharedModes settings = std::make_shared<modes::Modes>();
  ast::SharedAstContext ast = std::make_shared<triton::ast::AstContext>(settings);
  std::unique_ptr<SymbolicEngine> engine;
  std::ostringstream out;
  uint64 base;
  bool has_row = false;

  Fixture(arch::architecture_e target, uint64 address) : base(address) {
    cpu.setArchitecture(target);
    engine = std::make_unique<SymbolicEngine>(&cpu, settings, ast);
    out << '[';
  }

  arch::MemoryAccess region() const { return {base, 2}; }
  arch::MemoryAccess first() const { return {base, 1}; }

  SharedSymbolicExpression aligned_owner(const ast::SharedAbstractNode& node) const {
    for (const auto& entry : engine->getSymbolicExpressions()) {
      const auto& expression = entry.second;
      if (expression->getComment() == "Aligned optimization" && expression->getAst() == node)
        return expression;
    }
    throw std::logic_error("missing aligned expression");
  }

  void id(const SharedSymbolicExpression& expression) {
    if (expression) out << expression->getId();
    else out << "null";
  }

  void node(const ast::SharedAbstractNode& value) {
    std::ostringstream printed;
    printed << value;
    out << '[' << static_cast<unsigned>(value->getType()) << ',' << value->evaluate()
        << ',' << (value->isSymbolized() ? "true" : "false") << ','
        << std::quoted(printed.str()) << ']';
  }

  void sample(const char* label, const SharedSymbolicExpression& target,
              const ast::SharedAbstractNode& retained) {
    if (has_row) out << ',';
    has_row = true;
    out << "{\"step\":" << std::quoted(label) << ",\"target\":";
    id(target);
    out << ",\"lookup\":";
    try {
      id(engine->getSymbolicExpression(target->getId()));
    } catch (const exceptions::SymbolicEngine& error) {
      out << std::quoted(error.what());
    }
    out << ",\"byte_ids\":[";
    id(engine->getSymbolicMemory(base));
    out << ',';
    id(engine->getSymbolicMemory(base + 1));
    out << "],\"byte_symbolized\":"
        << (engine->isMemorySymbolized(region()) ? "true" : "false")
        << ",\"concrete\":" << cpu.getConcreteMemoryValue(region()) << ",\"read\":";
    const auto current = engine->getMemoryAst(region());
    node(current);
    out << ",\"retained\":";
    node(retained);
    out << ",\"same_aligned_ast\":"
        << (current == retained ? "true" : "false")
        << '}';
  }
};

std::string observe(arch::architecture_e target, unsigned scenario, uint64 base) {
  Fixture f(target, base);
  auto& engine = *f.engine;
  if (scenario == 2 || scenario == 4) f.settings->setMode(modes::ALIGNED_MEMORY, true);
  if (scenario == 3) f.settings->setMode(modes::MEMORY_ARRAY, true);
  f.cpu.setConcreteMemoryValue(f.region(), 0x2211);
  const auto variable = engine.symbolizeMemory(f.region());
  const auto retained = engine.getMemoryAst(f.region());
  const auto expression = scenario == 2 ? f.aligned_owner(retained)
                                        : engine.getSymbolicMemory(base);
  const auto previous_byte = engine.getSymbolicMemory(base + 1);
  f.cpu.setConcreteMemoryValue(f.region(), 0x4433);
  f.sample("before", expression, retained);

  switch (scenario) {
    case 0:
      engine.removeSymbolicExpression(expression);
      f.sample("after", expression, retained);
      engine.symbolizeMemory(f.first());
      f.sample("replacement", expression, retained);
      engine.removeSymbolicExpression(expression);
      f.sample("repeat", expression, retained);
      break;
    case 1: {
      engine.symbolizeMemory(f.first());
      const auto replacement = engine.getSymbolicMemory(base);
      f.sample("replacement", replacement, retained);
      engine.removeSymbolicExpression(expression);
      f.sample("after", expression, retained);
      f.sample("replacement_lookup", replacement, retained);
      break;
    }
    case 2:
      engine.removeSymbolicExpression(expression);
      f.sample("after", expression, retained);
      f.sample("covered_byte_lookup", previous_byte, retained);
      break;
    case 3:
      engine.removeSymbolicExpression(expression);
      f.sample("after", expression, retained);
      engine.removeSymbolicExpression(previous_byte);
      f.sample("after_previous", previous_byte, retained);
      engine.concretizeMemory(f.first());
      f.sample("explicit_concretization", expression, retained);
      break;
    case 4:
      f.settings->setMode(modes::MEMORY_ARRAY, true);
      engine.removeSymbolicExpression(expression);
      f.settings->setMode(modes::MEMORY_ARRAY, false);
      f.sample("after", expression, retained);
      break;
    case 5:
      expression->setOriginMemory({base + 1, 1});
      engine.removeSymbolicExpression(expression);
      f.sample("after", expression, retained);
      f.sample("erased_byte_lookup", previous_byte, retained);
      break;
    default:
      throw std::invalid_argument("unknown test fixture");
  }
  f.out << ']';
  return f.out.str();
}
}

extern "C" __declspec(dllexport) const char* observe_memory_removal(
    unsigned architecture, unsigned scenario, unsigned long long base) noexcept {
  static thread_local std::string result;
  try {
    result = observe(architecture == 0 ? triton::arch::ARCH_ARM32 : triton::arch::ARCH_AARCH64,
                     scenario, base);
  } catch (const std::exception& error) {
    result = std::string("Native observation failed: ") + error.what();
  }
  return result.c_str();
}
