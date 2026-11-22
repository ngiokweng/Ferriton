#include <algorithm>
#include <iomanip>
#include <memory>
#include <sstream>
#include <stdexcept>
#include <string>
#include <vector>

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
  ast::SharedAstContext ast = std::make_shared<ast::AstContext>(settings);
  std::unique_ptr<SymbolicEngine> engine;
  std::ostringstream out;
  bool has_row = false;

  explicit Fixture(arch::architecture_e target) {
    cpu.setArchitecture(target);
    engine = std::make_unique<SymbolicEngine>(&cpu, settings, ast);
    out << '[';
  }

  void id(const SharedSymbolicExpression& expression) {
    if (expression) out << expression->getId();
    else out << "null";
  }

  void ids() {
    std::vector<triton::usize> values;
    for (const auto& entry : engine->getSymbolicExpressions()) values.push_back(entry.first);
    std::sort(values.begin(), values.end());
    out << '[';
    for (size_t i = 0; i < values.size(); ++i) {
      if (i) out << ',';
      out << values[i];
    }
    out << ']';
  }

  void node(const ast::SharedAbstractNode& value) {
    std::ostringstream printed;
    printed << value;
    out << '[' << static_cast<unsigned>(value->getType()) << ',' << value->getBitvectorSize()
        << ',' << value->evaluate() << ',' << (value->isSymbolized() ? "true" : "false")
        << ',' << std::quoted(printed.str()) << ']';
  }

  void sample(const char* label, const SharedSymbolicExpression& target,
              const arch::Register& reg, const arch::Register& concrete_reg,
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
    out << ",\"current\":";
    id(engine->getSymbolicRegister(reg));
    out << ",\"concrete\":" << cpu.getConcreteRegisterValue(concrete_reg)
        << ",\"ids\":";
    ids();
    out << ",\"current_ast\":";
    node(engine->getRegisterAst(reg));
    out << ",\"retained_ast\":";
    node(retained);
    out << '}';
  }
};

std::string observe(arch::architecture_e target_arch, unsigned scenario) {
  Fixture f(target_arch);
  auto& engine = *f.engine;
  const bool arm32 = target_arch == arch::ARCH_ARM32;
  const auto& parent = f.cpu.getRegister(arm32 ? "r0" : "x0");
  const auto& other = f.cpu.getRegister(arm32 ? "r1" : "x1");
  const auto& view = (!arm32 && scenario == 5) ? f.cpu.getRegister("w0") : parent;
  const triton::uint512 initial = arm32 ? 0x11223344 : 0x1122334455667788ULL;
  f.cpu.setConcreteRegisterValue(parent, initial);
  f.cpu.setConcreteRegisterValue(other, 0x99);

  SharedSymbolicExpression target;
  if (scenario == 3) {
    target = engine.newSymbolicExpression(f.ast->bv(7, parent.getBitSize()), VOLATILE_EXPRESSION,
                                          "unassigned volatile");
  } else {
    engine.symbolizeRegister(view, "register-removal");
    target = engine.getSymbolicRegister(parent);
  }
  const auto retained = engine.getRegisterAst(view);
  f.sample("before", target, parent, parent, retained);

  switch (scenario) {
    case 0:
      engine.removeSymbolicExpression(target);
      f.sample("after", target, view, parent, retained);
      break;
    case 1: {
      const auto replacement_node = f.ast->bv(0xaabbccdd, parent.getBitSize());
      const auto replacement = engine.newSymbolicExpression(replacement_node, VOLATILE_EXPRESSION,
                                                             "replacement");
      engine.assignSymbolicExpressionToRegister(replacement, parent);
      f.sample("replacement", replacement, parent, parent, retained);
      engine.removeSymbolicExpression(target);
      f.sample("after", target, parent, parent, retained);
      f.sample("replacement_lookup", replacement, parent, parent, retained);
      break;
    }
    case 2:
      target->setOriginRegister(other);
      engine.removeSymbolicExpression(target);
      f.sample("after", target, parent, parent, retained);
      f.sample("other_register", target, other, parent, retained);
      break;
    case 3:
      engine.removeSymbolicExpression(target);
      f.sample("after", target, parent, parent, retained);
      break;
    case 4:
      engine.removeSymbolicExpression(target);
      f.sample("after", target, parent, parent, retained);
      engine.removeSymbolicExpression(target);
      f.sample("repeat", target, parent, parent, retained);
      break;
    case 5:
      engine.removeSymbolicExpression(target);
      f.sample("after", target, view, parent, retained);
      break;
    case 6: {
      auto foreign_settings = std::make_shared<modes::Modes>();
      auto foreign_ast = std::make_shared<ast::AstContext>(foreign_settings);
      SymbolicEngine foreign(&f.cpu, foreign_settings, foreign_ast);
      foreign.symbolizeRegister(other, "foreign-owner");
      const auto foreign_target = foreign.getSymbolicRegister(other);
      if (!foreign_target) throw std::logic_error("missing foreign expression");
      engine.removeSymbolicExpression(foreign_target);
      f.sample("after", foreign_target, parent, parent, retained);
      f.sample("foreign_origin", foreign_target, other, parent, retained);
      break;
    }
    default:
      throw std::invalid_argument("unknown register-removal fixture");
  }
  f.out << ']';
  return f.out.str();
}
}

extern "C" __declspec(dllexport) const char* observe_register_removal(
    unsigned architecture, unsigned scenario) noexcept {
  static thread_local std::string result;
  try {
    result = observe(architecture == 0 ? triton::arch::ARCH_ARM32 : triton::arch::ARCH_AARCH64,
                     scenario);
  } catch (const std::exception& error) {
    result = std::string("Native observation failed: ") + error.what();
  }
  return result.c_str();
}
