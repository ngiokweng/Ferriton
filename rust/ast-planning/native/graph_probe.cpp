// Design probes of the unchanged native library, not a Rust implementation.
#include <cstdio>
#include <memory>
#include <stdexcept>
#include <string>

#include <triton/ast.hpp>
#include <triton/astContext.hpp>
#include <triton/context.hpp>
#include <triton/symbolicExpression.hpp>

namespace {
void report(const char* name, bool value) {
  std::printf("%s=%s\n", name, value ? "true" : "false");
  if (!value)
    throw std::runtime_error(name);
}
}

int main() {
  try {
    triton::Context ctx(triton::arch::ARCH_AARCH64);
    auto ast = ctx.getAstContext();
    auto sym = ctx.newSymbolicVariable(8);
    auto var = ast->variable(sym);
    auto same = ast->variable(sym);
    report("variable_factory_aliases", same == var);
    auto parent = ast->bvadd(var, var);
    report("repeated_child_one_parent", var->getParents().size() == 1);
    parent->setChild(0, ast->bv(3, 8));
    ctx.setConcreteVariableValue(sym, 7);
    report("one_repeated_edge_remains", parent->evaluate() == 10);
    std::weak_ptr<triton::ast::AbstractNode> weak_parent = parent;
    parent.reset();
    report("weak_parent_released", weak_parent.expired() && var->getParents().empty());

    auto dead_sym = ctx.newSymbolicVariable(8);
    auto dead_node = ast->variable(dead_sym);
    std::weak_ptr<triton::ast::AbstractNode> weak_dead = dead_node;
    dead_node.reset();
    report("variable_pool_is_weak", weak_dead.expired());
    bool rejected = false;
    try { ast->variable(dead_sym); }
    catch (const std::exception& error) {
      rejected = std::string(error.what()) == "AstContext::variable(): This symbolic variable is dead.";
    }
    report("dead_variable_tombstone", rejected);

    std::weak_ptr<triton::ast::AstContext> weak_context;
    triton::ast::SharedAbstractNode survivor;
    {
      triton::Context temporary(triton::arch::ARCH_AARCH64);
      auto temporary_ast = temporary.getAstContext();
      weak_context = temporary_ast;
      survivor = temporary_ast->bv(7, 8);
    }
    report("node_retains_context", !weak_context.expired() && survivor->evaluate() == 7);
    survivor.reset();
    report("shallow_context_released", weak_context.expired());

    auto old_root = ast->bvadd(var, ast->bv(2, 8));
    auto expression = ctx.newSymbolicExpression(old_root);
    auto reference = ast->reference(expression);
    auto reference_hash = reference->getHash();
    auto reference_level = reference->getLevel();
    // Same concrete/type/symbolized properties; distinct shape/hash/depth.
    auto new_root = ast->bvadd(ast->bvadd(var, ast->bv(1, 8)), ast->bv(1, 8));
    expression->setAst(new_root);
    report("expression_replacement_keeps_cached_hash", reference->getHash() == reference_hash);
    report("expression_replacement_keeps_cached_depth", reference->getLevel() == reference_level);
    report("new_root_links_reference", new_root->getParents().size() == 1);
    report("old_root_retains_reference_parent", old_root->getParents().size() == 1);

    expression->writeBackDisassembly("source-disassembly");
    triton::engines::symbolic::SymbolicExpression copy(*expression);
    report("expression_copy_shares_ast", copy.getAst() == expression->getAst());
    report("expression_copy_omits_disassembly", copy.getDisassembly().empty());
    triton::engines::symbolic::SymbolicExpression assigned(ast->bv(0, 8), 99,
      triton::engines::symbolic::VOLATILE_EXPRESSION);
    assigned.writeBackDisassembly("destination-disassembly");
    assigned = *expression;
    report("expression_assignment_retains_disassembly", assigned.getDisassembly() == "destination-disassembly");
    report("expression_assignment_copies_id", assigned.getId() == expression->getId());
    return 0;
  }
  catch (const std::exception& error) {
    std::fprintf(stderr, "%s\n", error.what());
    return 1;
  }
}
