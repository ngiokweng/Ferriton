//! Measure native status and elapsed-time update ordering for resource termination.
#include <triton/context.hpp>
#include <iostream>
#include <iomanip>
#include <sstream>
#include <vector>

int main() {
  namespace s = triton::engines::solver;
  triton::Context ctx(triton::arch::ARCH_AARCH64);
  auto ast=ctx.getAstContext();
  auto x=ast->variable(ctx.newSymbolicVariable(128));
  auto y=ast->variable(ctx.newSymbolicVariable(128));
  auto hard=ast->land(std::vector<triton::ast::SharedAbstractNode>{ast->equal(ast->bvmul(x,y),ast->bv(triton::uint512("4951760154835678088235319297"),128)),ast->bvugt(x,ast->bv(1,128)),ast->bvugt(y,ast->bv(1,128))});
  auto easy=ast->equal(x,ast->bv(42,128));
  std::cout << '[';
  for (unsigned backend=0;backend<2;++backend) {
    if (backend) std::cout << ',';
    ctx.setSolver(backend?s::SOLVER_BITWUZLA:s::SOLVER_Z3);
    ctx.setSolverTimeout(1);
    s::status_e status=s::UNKNOWN;triton::uint32 elapsed=999;
    auto model=ctx.getModel(hard,&status,0,&elapsed);
    std::cout << '[' << model.size() << ',' << status << ',' << elapsed;
    ctx.setSolverTimeout(0);ctx.setSolverMemoryLimit(1);elapsed=999;status=s::UNKNOWN;
    model=ctx.getModel(easy,&status,0,&elapsed);
    std::cout << ',' << model.size() << ',' << status << ',' << elapsed << ']';
  }
  std::cout << ",[";
  for (unsigned backend=0;backend<2;++backend) {
    if (backend) std::cout << ',';
    ctx.setSolver(backend?s::SOLVER_BITWUZLA:s::SOLVER_Z3);
    try { std::ostringstream value; value << ctx.evaluateAstViaSolver(ast->integer(123)); std::cout << std::quoted(value.str()); }
    catch (const std::exception& e) { std::cout << std::quoted(e.what()); }
  }
  std::cout << "]]\n";
}
