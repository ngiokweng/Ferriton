//! Measure native result milliseconds without recording nondeterministic values as expectations.
#include <triton/context.hpp>
#include <chrono>
#include <iostream>
#include <stdexcept>

//! Check nine quantified calls against an independent enclosing monotonic clock.
int main() {
  triton::Context ctx(triton::arch::ARCH_AARCH64);
  auto ast = ctx.getAstContext();
  auto x = ast->variable(ctx.newSymbolicVariable(64, "x"));
  auto input = ast->bvneg(ast->bvnot(x));
  bool nonzero = false;
  std::cout << "{\"samples\":[";
  for (unsigned i = 0; i < 9; ++i) {
    auto start = std::chrono::steady_clock::now();
    auto result = ctx.synthesize(input, true, false, false);
    auto outer = std::chrono::duration_cast<std::chrono::microseconds>(std::chrono::steady_clock::now() - start).count();
    auto ms = result.getTime();
    if (!result.successful() || ms * 1000 > static_cast<unsigned long long>(outer) + 1000)
      throw std::runtime_error("Native synthesis timing is outside its enclosing interval");
    nonzero = nonzero || ms > 0;
    std::cout << (i ? "," : "") << "{\"reported_ms\":" << ms << ",\"enclosing_us\":" << outer << "}";
  }
  if (!nonzero) throw std::runtime_error("Native timing samples did not reach millisecond resolution");
  std::cout << "]}\n";
}
