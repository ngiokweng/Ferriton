//! Observe native-only result ownership, persistent engine maps and mutable oracle failures.
#include <triton/context.hpp>
#include <triton/synthesizer.hpp>
#include <iostream>
#include <stdexcept>
#include <string>

namespace s = triton::engines::synthesis;

//! Count independent native contract assertions and stop on the first discrepancy.
void check(bool value, unsigned& count) {
  if (!value) throw std::runtime_error("Native Synthesis contract assertion failed");
  ++count;
}

//! Emit deterministic native-only witnesses; wall-clock timing is checked as a live field.
int main() {
  unsigned checks = 0;
  triton::Context ctx(triton::arch::ARCH_AARCH64);
  auto ast = ctx.getAstContext();
  auto vx = ctx.newSymbolicVariable(8, "x");
  auto vy = ctx.newSymbolicVariable(8, "y");
  auto vz = ctx.newSymbolicVariable(8, "z");
  auto x = ast->variable(vx), y = ast->variable(vy), z = ast->variable(vz);
  auto input = ast->bvadd(x, ast->bv(0, 8));
  s::SynthesisResult empty;
  check(!empty.getInput() && !empty.getOutput() && !empty.successful() && empty.getTime() == 0, checks);
  empty.setInput(input); empty.setOutput(x); empty.setTime(73); empty.setSuccess(true);
  s::SynthesisResult copy(empty), assigned;
  assigned = copy;
  check(copy.getInput() == input && assigned.getOutput() == x && copy.getTime() == 73 && assigned.successful(), checks);
  empty.setTime(9); empty.setSuccess(false); empty.setOutput(y);
  check(copy.getTime() == 73 && copy.successful() && copy.getOutput() == x, checks);
  vx->setAlias("changed");
  check(static_cast<triton::ast::VariableNode*>(copy.getOutput().get())->getSymbolicVariable()->getAlias() == "changed", checks);
  vx->setAlias("x");
  auto obfuscated = ast->bvor(ast->bvand(x, ast->bvnot(y)), ast->bvand(ast->bvnot(x), y));
  auto children = ast->bvadd(obfuscated, z);
  s::Synthesizer engine(ctx.getSymbolicEngine());
  auto first = engine.synthesize(children, false, true, false);
  check(first.successful() && first.getInput() == children && first.getOutput() != children, checks);
  auto first_id = ctx.newSymbolicVariable(8)->getId();
  auto second = engine.synthesize(children, false, true, false);
  auto second_id = ctx.newSymbolicVariable(8)->getId();
  check(second.successful() && first.getOutput()->equalTo(second.getOutput()), checks);
  check(second_id == first_id + 1, checks);
  auto fresh = ctx.synthesize(children, false, true, false);
  auto fresh_id = ctx.newSymbolicVariable(8)->getId();
  check(fresh.successful() && fresh_id == second_id + 2, checks);
  auto failed = ctx.synthesize(ast->bv(42, 8), false, false, false);
  check(!failed.successful() && failed.getInput() && !failed.getOutput(), checks);
  auto unary = s::oracles::unopTable;
  auto binary = s::oracles::binopTable;
  check(unary.size() == 3 && binary.size() == 16 && unary.begin()->first == triton::ast::BSWAP_NODE, checks);
  s::oracles::unopTable.clear();
  s::oracles::unopTable.emplace(triton::ast::INTEGER_NODE, unary.at(triton::ast::BVNEG_NODE));
  std::string unary_error;
  ctx.setConcreteVariableValue(vx, 18);
  try { s::Synthesizer direct(ctx.getSymbolicEngine()); direct.synthesize(ast->bvneg(input), false, false, false); }
  catch (const triton::exceptions::Exception& error) { unary_error = error.what(); }
  check(unary_error == "Synthesizer::unaryOperatorSynthesis(): Invalid type of operator.", checks);
  auto unary_partial = ctx.getConcreteVariableValue(vx);
  check(unary_partial == unary.at(triton::ast::BVNEG_NODE).at(36).x, checks);
  s::oracles::unopTable = unary;
  s::oracles::binopTable.clear();
  s::oracles::binopTable.emplace(triton::ast::INTEGER_NODE, binary.at(triton::ast::BVADD_NODE));
  std::string binary_error;
  try { s::Synthesizer direct(ctx.getSymbolicEngine()); direct.synthesize(ast->bvadd(input, y), false, false, false); }
  catch (const triton::exceptions::Exception& error) { binary_error = error.what(); }
  check(binary_error == "Synthesizer::binaryOperatorSynthesis(): Invalid type of operator.", checks);
  check(ctx.getConcreteVariableValue(vx) == binary.at(triton::ast::BVADD_NODE).at(36).x, checks);
  check(ctx.getConcreteVariableValue(vy) == binary.at(triton::ast::BVADD_NODE).at(36).y, checks);
  s::oracles::binopTable = binary;
  std::cout << "{\"checks\":" << checks << ",\"first_next_id\":" << first_id
            << ",\"second_next_id\":" << second_id << ",\"fresh_next_id\":" << fresh_id
            << ",\"failed_output_null\":true,\"unary_partial\":\"" << unary_partial
            << "\",\"unary_error\":\"" << unary_error << "\",\"binary_error\":\"" << binary_error << "\"}\n";
}
