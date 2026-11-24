// Characterization transport only; production Rust never loads this helper.
#include <algorithm>
#include <iomanip>
#include <sstream>
#include <string>
#include <vector>
#include <triton/context.hpp>
#include <triton/instruction.hpp>

namespace {
using namespace triton;
using namespace triton::arch;
using namespace triton::callbacks;
using ast::SharedAbstractNode;
using engines::symbolic::SharedSymbolicExpression;

std::string quoted(const std::string& value) {
  std::ostringstream out;
  out << '"';
  for (unsigned char ch : value) {
    if (ch == '"' || ch == '\\') out << '\\' << ch;
    else if (ch < 32) out << "\\u" << std::hex << std::setw(4) << std::setfill('0') << unsigned(ch) << std::dec;
    else out << ch;
  }
  out << '"';
  return out.str();
}

const char* tag(const SharedAbstractNode& node) {
  if (!node) return "null";
  switch (node->getType()) {
    case ast::BV_NODE: return "bv";
    case ast::ZX_NODE: return "zx";
    case ast::SX_NODE: return "sx";
    case ast::REFERENCE_NODE: return "reference";
    default: return "other";
  }
}

struct Fixture {
  Context ctx;
  arch::Instruction instruction;
  std::ostringstream out;
  bool first = true;
  int token = 0;
  bool nested_active = false;
  unsigned mode;
  unsigned operation;
  unsigned first_id;
  SharedAbstractNode input;
  SharedSymbolicExpression result;
  std::vector<SharedSymbolicExpression> retained;

  Fixture(unsigned arch, unsigned operation, unsigned mode, unsigned prepopulate)
      : ctx(arch ? ARCH_AARCH64 : ARCH_ARM32), operation(operation), mode(mode), first_id(prepopulate) {
    out << '[' << std::boolalpha;
    instruction.setAddress(0x400);
    instruction.setDisassembly("allocation fixture");
  }

  template <class... T> void row(const char* label, const T&... values) {
    if (!first) out << ',';
    first = false;
    out << '[' << quoted(label);
    ((out << ',' << values), ...);
    out << ']';
  }

  void describe(const char* label, const SharedAbstractNode& node, unsigned id = 0) {
    if (!node) {
      row(label, id, quoted("null"));
      return;
    }
    row(label, id, quoted(tag(node)), node->getBitvectorSize(), node->evaluate(), node->isSymbolized());
  }

  void expression(const char* label, const SharedSymbolicExpression& expr) {
    if (!expr) {
      row(label, -1);
      return;
    }
    const auto& node = expr->getAst();
    row(label, expr->getId(), unsigned(expr->getType()), quoted(expr->getComment()), expr->getAddress(),
        quoted(expr->getDisassembly()), node->getBitvectorSize(), node->evaluate(), quoted(tag(node)));
  }

  void install_callback() {
    ctx.addCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(
      [this](Context& owner, const SharedAbstractNode& node) {
        describe("visit", node);
        if (mode == 2 && !nested_active) {
          try {
            owner.getSymbolicExpression(first_id);
            row("lookup", first_id, true);
          } catch (const std::exception& error) {
            row("lookup-error", quoted(error.what()));
          }
        }
        if (mode == 8 && !nested_active) {
          instruction.setAddress(0x500);
          instruction.setDisassembly("callback allocation");
        }
        if (!nested_active && (mode == 1 || mode == 2 || mode == 3)) {
          nested_active = true;
          auto nested = owner.getAstContext()->bv(9, 8);
          try {
            if (operation == 0) {
              auto nested_expr = owner.newSymbolicExpression(nested, "nested allocation");
              expression("nested-result", nested_expr);
            } else {
              auto nested_expr = owner.createSymbolicVolatileExpression(instruction, nested, "nested allocation");
              expression("nested-result", nested_expr);
            }
          } catch (const std::exception& error) {
            row("nested-error", quoted(error.what()));
          }
          nested_active = false;
        }
        if (mode == 3 && !nested_active) throw std::runtime_error("allocation callback failure");
        return node;
      }, &token));
  }

  void run(unsigned, unsigned prepopulate) {
    auto ast = ctx.getAstContext();
    if (mode == 7) {
      Context empty;
      try {
        if (operation) empty.createSymbolicVolatileExpression(instruction, ast->bv(7, 8), "missing engine");
        else empty.newSymbolicExpression(ast->bv(7, 8), "missing engine");
      } catch (const std::exception& error) {
        row("error", quoted(error.what()));
      }
      row("next-id", -1);
      return;
    }
    if (prepopulate) {
      auto prior_node = ast->bv(3, 8);
      auto prior = operation ? ctx.createSymbolicVolatileExpression(instruction, prior_node, "prior allocation")
                             : ctx.newSymbolicExpression(prior_node, "prior allocation");
      retained.push_back(prior);
    }
    row("start", prepopulate);
    if (prepopulate) {
      // Keep the prepopulation probe out of the expression ID stream used by the witness.
      row("prepopulate", retained.front()->getId());
    }
    // The observer's initial ID is exactly the number of retained prepopulation owners.
    first_id = prepopulate;
    install_callback();
    if (mode == 6) {
      input = nullptr;
    } else if (mode == 4 || mode == 5) {
      ctx.setMode(modes::AST_OPTIMIZATIONS, true);
      auto child = ast->bv(7, 8);
      input = mode == 4 ? ast->zx(8, child) : ast->sx(8, child);
    } else {
      input = ast->bv(7, 8);
    }
    describe("input", input);
    try {
      result = operation ? ctx.createSymbolicVolatileExpression(instruction, input, "outer allocation")
                         : ctx.newSymbolicExpression(input, "outer allocation");
      expression("result", result);
    } catch (const std::exception& error) {
      row("error", quoted(error.what()));
    }
    if (operation) {
      for (const auto& expr : instruction.symbolicExpressions) expression("attached", expr);
      row("returned", instruction.symbolicExpressions.empty() ? -1 : instruction.symbolicExpressions.back()->getId());
    }
    if (mode == 1 || mode == 2 || mode == 3)
      row("nested-live", ctx.isSymbolicExpressionExists(first_id + 1));
    auto live = ctx.getSymbolicExpressions();
    std::vector<usize> ids;
    for (const auto& item : live) ids.push_back(item.first);
    std::sort(ids.begin(), ids.end());
    for (auto id : ids) row("live", id);
    ctx.removeCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(nullptr, &token));
    auto probe = ctx.newSymbolicExpression(ast->bv(0, 8), "next ID probe");
    row("next-id", probe->getId());
  }
};
}

extern "C" __declspec(dllexport) const char* observe_symbolic_allocation(
    unsigned arch, unsigned operation, unsigned mode, unsigned prepopulate) {
  static thread_local std::string result;
  try {
    Fixture fixture(arch, operation, mode, prepopulate);
    fixture.run(arch, prepopulate);
    fixture.out << ']';
    result = fixture.out.str();
  } catch (const std::exception& error) {
    result = "[[\"fixture-error\"," + quoted(error.what()) + "]]";
  }
  return result.c_str();
}
