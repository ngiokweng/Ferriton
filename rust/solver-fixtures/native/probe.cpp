//! Native-only Solver ownership, model and status observations from the pinned library.
#include <triton/context.hpp>
#include <triton/solverEngine.hpp>
#include <triton/solverModel.hpp>
#include <triton/solverInterface.hpp>
#include <iostream>
#include <iomanip>
#include <sstream>
#include <string>
#include <memory>
#include <vector>

namespace s = triton::engines::solver;
using Node = triton::ast::SharedAbstractNode;
using Model = std::unordered_map<triton::usize, s::SolverModel>;

//! Own a shared trace outside the custom backend so replacement/destruction stay observable.
struct Custom final : s::SolverInterface {
  std::shared_ptr<std::vector<std::string>> trace;
  triton::engines::symbolic::SharedSymbolicVariable variable;
  Custom(std::shared_ptr<std::vector<std::string>> events, decltype(variable) v) : trace(events), variable(v) {}
  ~Custom() override { trace->push_back("drop"); }
  Model getModel(const Node&, s::status_e* status, triton::uint32 timeout, triton::uint32* time) const override {
    trace->push_back("model:" + std::to_string(timeout));
    if (status) *status = s::SAT;
    if (time) *time = 7;
    return {{variable->getId(), s::SolverModel(variable, 42)}};
  }
  std::vector<Model> getModels(const Node& n, triton::uint32 limit, s::status_e* status, triton::uint32 timeout, triton::uint32* time) const override {
    trace->push_back("models:" + std::to_string(limit));
    if (limit) return {getModel(n, status, timeout, time)};
    return {};
  }
  bool isSat(const Node&, s::status_e* status, triton::uint32 timeout, triton::uint32* time) const override {
    trace->push_back("sat:" + std::to_string(timeout));
    if (status) *status = s::UNKNOWN;
    if (time) *time = 11;
    return false;
  }
  std::string getName() const override { return "custom-probe"; }
  void setTimeout(triton::uint32 n) override { trace->push_back("timeout:" + std::to_string(n)); }
  void setMemoryLimit(triton::uint32 n) override { trace->push_back("memory:" + std::to_string(n)); }
};

//! Print all native-only observations as one JSON record; return failure on probe setup errors.
int main() {
  auto events = std::make_shared<std::vector<std::string>>();
  triton::Context context(triton::arch::ARCH_AARCH64);
  auto variable = context.newSymbolicVariable(64, "source");
  s::SolverModel original(variable, 42), copied(original), assigned;
  assigned = original;
  variable->setAlias("changed");
  std::ostringstream text; text << copied;
  std::cout << "{\"model\":[" << copied.getId() << ',' << copied.getSize() << ','
            << copied.getValue() << ',' << (original == assigned) << ','
            << (copied.getVariable() == variable) << ',' << std::quoted(text.str()) << "],\"custom\":[";
  {
    s::SolverEngine engine;
    engine.setCustomSolver(new Custom(events, variable));
    s::status_e status = s::UNSAT; triton::uint32 time = 99;
    engine.setTimeout(17); engine.setMemoryLimit(23);
    auto model = engine.getModel(nullptr, &status, 31, &time);
    std::cout << engine.getSolver() << ',' << engine.isValid() << ',' << std::quoted(engine.getName())
              << ',' << model.at(0).getValue() << ',' << status << ',' << time;
    engine.getModels(nullptr, 0, &status, 0, &time);
    std::cout << ',' << status << ',' << time;
    auto sat = engine.isSat(nullptr, &status, 9, &time);
    std::cout << ',' << sat << ',' << status << ',' << time;
    try { engine.setSolver(s::SOLVER_INVALID); } catch (const std::exception& e) { std::cout << ',' << std::quoted(e.what()); }
    std::cout << ',' << engine.getSolver();
    engine.setSolver(s::SOLVER_Z3);
    std::cout << ',' << engine.getSolver();
  }
  std::cout << "],\"trace\":[";
  for (size_t i = 0; i < events->size(); ++i) { if (i) std::cout << ','; std::cout << std::quoted(events->at(i)); }
  std::cout << "],\"errors\":[";
  s::Z3Solver z3;
  s::BitwuzlaSolver bitwuzla;
  bool first = true;
  auto error = [&](auto action) {
    if (!first) std::cout << ','; first = false;
    try { action(); std::cout << "null"; }
    catch (const std::exception& e) { std::cout << std::quoted(e.what()); }
  };
  error([&] { z3.getModel(nullptr); }); error([&] { z3.getModels(nullptr, 0); });
  error([&] { z3.isSat(nullptr); }); error([&] { z3.evaluate(nullptr); }); error([&] { z3.simplify(nullptr); });
  error([&] { bitwuzla.getModel(nullptr); }); error([&] { bitwuzla.getModels(nullptr, 0); });
  error([&] { bitwuzla.isSat(nullptr); }); error([&] { bitwuzla.evaluate(nullptr); });
  s::SolverEngine engine;
  error([&] { engine.setCustomSolver(nullptr); });
  std::cout << "],\"query\":[";
  for (unsigned b = 0; b < 2; ++b) {
    if (b) std::cout << ',';
    engine.setSolver(b ? s::SOLVER_BITWUZLA : s::SOLVER_Z3);
    auto ast = context.getAstContext(); auto n = ast->equal(ast->bv(1,8), ast->bv(1,8));
    s::status_e status = s::UNKNOWN; triton::uint32 time = 999;
    auto models = engine.getModels(n, 0, &status, 0, &time);
    std::cout << '[' << models.size() << ',' << status << ',' << (time != 999) << ']';
  }
  std::cout << "]}\n";
}
