// Native observation only; the future production unit must not load this helper.
#include <iomanip>
#include <sstream>
#include <stdexcept>
#include <string>
#include <vector>
#include <triton/context.hpp>
#include <triton/symbolicSimplification.hpp>

namespace {
using namespace triton;
using namespace triton::arch;
using namespace triton::callbacks;
using ast::SharedAbstractNode;

std::string quote(const std::string& value) {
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

const char* tag(const SharedAbstractNode& n) {
  if (!n) return "null";
  switch (n->getType()) {
    case ast::BV_NODE: return "bv";
    case ast::BVADD_NODE: return "add";
    case ast::BVXOR_NODE: return "xor";
    case ast::CONCAT_NODE: return "concat";
    case ast::ZX_NODE: return "zx";
    case ast::EXTRACT_NODE: return "extract";
    case ast::EQUAL_NODE: return "equal";
    case ast::LAND_NODE: return "land";
    case ast::REFERENCE_NODE: return "reference";
    case ast::ARRAY_NODE: return "array";
    case ast::STORE_NODE: return "store";
    case ast::SELECT_NODE: return "select";
    case ast::INTEGER_NODE: return "integer";
    case ast::VARIABLE_NODE: return "variable";
    case ast::STRING_NODE: return "string";
    default: return "other";
  }
}

struct Fixture {
  Context ctx;
  std::ostringstream out;
  bool first = true;
  int tokens[4] = {};
  unsigned calls = 0;
  SharedAbstractNode input, shared, leaf;
  engines::symbolic::SharedSymbolicExpression expression;

  explicit Fixture(unsigned arch) : ctx(arch ? ARCH_AARCH64 : ARCH_ARM32) {
    out << '[' << std::boolalpha;
  }
  template <class... T> void row(const char* label, const T&... values) {
    if (!first) out << ',';
    first = false;
    out << '[' << quote(label);
    ((out << ',' << values), ...);
    out << ']';
  }
  void node(const char* label, const SharedAbstractNode& n, unsigned id = 0) {
    if (!n) { row(label, id, quote("null")); return; }
    row(label, id, quote(tag(n)), n->getBitvectorSize(), n->evaluate(), n->isSymbolized(),
        n == input, n == shared, n == leaf);
  }
  void graph(unsigned shape) {
    auto a = ctx.getAstContext();
    leaf = a->bv(3, 8);
    shared = a->bvadd(leaf, a->bv(5, 8));
    switch (shape) {
      case 0: input = leaf; break;
      case 1: input = shared; break;
      case 2: input = a->bvxor(shared, shared); break;
      case 3: input = a->concat(a->zx(8, leaf), a->extract(3, 0, a->bv(5, 8))); break;
      case 4: input = a->land(a->equal(shared, a->bv(8, 8)), a->equal(leaf, leaf)); break;
      case 5:
        expression = ctx.newSymbolicExpression(shared);
        input = a->reference(expression);
        break;
      case 6: input = a->select(a->store(a->array(8), a->bv(2, 8), leaf), a->bv(2, 8)); break;
      case 7: input = a->array(8); break;
      case 8: input = a->integer(7); break;
      case 9: {
        auto variable = ctx.newSymbolicVariable(8, "source");
        auto v = a->variable(variable);
        ctx.setConcreteVariableValue(variable, 3);
        input = a->bvadd(v, leaf);
        break;
      }
      case 10: input = a->store(a->array(8), a->bv(2, 8), leaf); break;
      case 11: input = a->string("metadata"); break;
      case 12:
        input = leaf;
        for (unsigned i = 0; i < 64; ++i) input = a->bvadd(input, a->bv(1, 8));
        break;
    }
  }
  void caches() {
    for (const auto& item : std::vector<std::pair<const char*, SharedAbstractNode>>{{"input", input}, {"shared", shared}, {"leaf", leaf}}) {
      auto n = item.second;
      row("cache", quote(item.first), n->getHash(), n->getLevel(), n->isLogical(), n->getParents().size());
      for (unsigned i = 0; i < n->getChildren().size(); ++i) {
        auto child = n->getChildren()[i];
        row("edge", quote(item.first), i, quote(tag(child)), child->getBitvectorSize(), child->evaluate(), child == leaf, child == shared);
      }
    }
  }
  SharedAbstractNode invoke(const SharedAbstractNode& n, unsigned path) {
    return path ? ctx.processCallbacks(SYMBOLIC_SIMPLIFICATION, n) : ctx.simplify(n);
  }
  template <class F> void attempt(const char* label, F operation, bool print = true) {
    try {
      auto result = operation();
      node(label, result);
      if (print && result) {
        for (unsigned rep = 0; rep < 3; ++rep) {
          ctx.setAstRepresentationMode(static_cast<ast::representations::mode_e>(rep));
          std::ostringstream text;
          text << result;
          row("print", quote(label), rep, quote(text.str()));
        }
        ctx.setAstRepresentationMode(ast::representations::SMT_REPRESENTATION);
      }
    } catch (const std::exception& e) { row("error", quote(label), quote(e.what())); }
  }
  void add(unsigned identity, unsigned rule) {
    ctx.addCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(
      [this, identity, rule](Context& owner, const SharedAbstractNode& n) {
        ++calls;
        node("visit", n, identity);
        auto a = owner.getAstContext();
        if (rule == 1 && n && n->getType() == ast::BV_NODE)
          return a->bv(n->evaluate() + 1, n->getBitvectorSize());
        if (rule == 2 && n && n->getType() == ast::BVXOR_NODE && n->getChildren()[0] == n->getChildren()[1])
          return a->bv(0, n->getBitvectorSize());
        if (rule == 3 && n == input) return leaf;
        if (rule == 4 && n && n->getType() == ast::BV_NODE)
          return a->bv(n->evaluate() * 2, n->getBitvectorSize());
        if (rule == 5 && n && n->getType() == ast::BV_NODE)
          return a->bv(n->evaluate(), n->getBitvectorSize());
        return n;
      }, &tokens[identity]));
  }
  void walk(unsigned shape, unsigned rule, unsigned path) {
    graph(shape);
    if (rule == 4) { add(0, 1); add(1, 4); }
    else add(0, rule);
    attempt("result", [&] { return invoke(input, path); });
    node("input", input);
    node("shared", shared);
    node("leaf", leaf);
    row("calls", calls);
    caches();
  }
  void failure(unsigned kind, unsigned target, unsigned path) {
    graph(1);
    auto a = ctx.getAstContext();
    input = a->bvadd(shared, a->bv(7, 8));
    bool can_fail = true;
    ctx.addCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(
      [this, kind, target, &can_fail](Context& owner, const SharedAbstractNode& n) {
        node("visit", n, 0);
        const auto ordinal = calls++;
        if (can_fail && ordinal == target) {
          if (kind == 0) throw std::runtime_error("fixture callback failure");
          if (kind == 1) return SharedAbstractNode{};
          return owner.getAstContext()->bv(9, 16);
        }
        if (n->getType() == ast::BV_NODE)
          return owner.getAstContext()->bv(n->evaluate() + 1, n->getBitvectorSize());
        return n;
      }, &tokens[0]));
    attempt("result", [&] { return invoke(input, path); }, false);
    node("input", input);
    node("shared", shared);
    node("leaf", leaf);
    row("calls", calls);
    // A failed symbolic callback has no concrete-kind sticky suppression flag.
    can_fail = false;
    attempt("retry", [&] { return ctx.processCallbacks(SYMBOLIC_SIMPLIFICATION, leaf); }, false);
    caches();
  }
  void nested(unsigned kind, unsigned path) {
    graph(1);
    bool active = false;
    ctx.addCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(
      [this, kind, &active](Context& owner, const SharedAbstractNode& n) {
        ++calls;
        node("visit", n, active ? 1 : 0);
        if (!active && n == input) {
          active = true;
          auto child = owner.getAstContext()->bv(9, 8);
          attempt("nested", [&] { return kind == 0 ? owner.processCallbacks(SYMBOLIC_SIMPLIFICATION, child) : owner.simplify(child); }, false);
          active = false;
        }
        return n;
      }, &tokens[0]));
    attempt("result", [&] { return invoke(input, path); });
    row("calls", calls);
  }
  void management(unsigned kind, unsigned path) {
    graph(0);
    add(0, 1); add(0, 1); add(1, 4);
    if (kind == 1) ctx.removeCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(nullptr, &tokens[0]));
    if (kind == 2) ctx.clearCallbacks();
    attempt("result", [&] { return invoke(input, path); });
    row("calls", calls);
    try { ctx.removeCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(nullptr, &tokens[3])); }
    catch (const std::exception& e) { row("remove-error", quote(e.what())); }
  }
  void boundary(unsigned kind, unsigned unused) {
    graph(0);
    if (kind == 0) attempt("result", [&] { return ctx.simplify(nullptr); });
    if (kind == 1) attempt("result", [&] { return ctx.processCallbacks(SYMBOLIC_SIMPLIFICATION, nullptr); });
    if (kind == 2) { add(0, 0); attempt("result", [&] { return ctx.processCallbacks(SYMBOLIC_SIMPLIFICATION, nullptr); }); }
    if (kind == 3) attempt("result", [&] { return ctx.processCallbacks(GET_CONCRETE_MEMORY_VALUE, leaf); });
    if (kind == 4) { add(0, 0); attempt("result", [&] { return ctx.processCallbacks(GET_CONCRETE_MEMORY_VALUE, leaf); }); }
    if (kind == 5) {
      Context empty;
      attempt("result", [&] { return empty.simplify(nullptr); });
    }
    if (kind == 6) {
      engines::symbolic::SymbolicSimplification bare(nullptr, nullptr);
      attempt("result", [&] { return bare.simplify(leaf); });
      attempt("null", [&] { return bare.simplify(nullptr); });
    }
    if (kind == 7) {
      Context empty;
      empty.addCallback(SYMBOLIC_SIMPLIFICATION, symbolicSimplificationCallback(
        [this](Context&, const SharedAbstractNode& n) { node("visit", n); return n; }, &tokens[0]));
      attempt("result", [&] { return empty.processCallbacks(SYMBOLIC_SIMPLIFICATION, leaf); });
    }
    if (kind == 8 || kind == 9) {
      ctx.addCallback(GET_CONCRETE_REGISTER_VALUE, getConcreteRegisterValueCallback(
        [](Context&, const Register&) {}, &tokens[0]));
      attempt("result", [&] { return ctx.processCallbacks(kind == 8 ? GET_CONCRETE_MEMORY_VALUE : SYMBOLIC_SIMPLIFICATION, kind == 8 ? leaf : nullptr); });
    }
    row("calls", calls);
  }
};
}

extern "C" __declspec(dllexport) const char* observe_symbolic_simplification(unsigned arch, unsigned family, unsigned a, unsigned b, unsigned c) {
  static thread_local std::string result;
  try {
    Fixture f(arch);
    if (family == 0) f.walk(a, b, c);
    if (family == 1) f.failure(a, b, c);
    if (family == 2) f.nested(a, b);
    if (family == 3) f.management(a, b);
    if (family == 4) f.boundary(a, b);
    f.out << ']';
    result = f.out.str();
  } catch (const std::exception& e) { result = "[[\"fixture-error\"," + quote(e.what()) + "]]"; }
  return result.c_str();
}
