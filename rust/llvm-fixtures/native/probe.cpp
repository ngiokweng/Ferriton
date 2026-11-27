//! Observe original converter state and direct APIs without Python binding limitations.
#include <triton/context.hpp>
#include <triton/llvmToTriton.hpp>
#include <triton/tritonToLLVM.hpp>
#include <triton/liftingToLLVM.hpp>
#include <llvm/IRReader/IRReader.h>
#include <llvm/Support/SourceMgr.h>
#include <llvm/Support/raw_ostream.h>
#include <iostream>
#include <sstream>
#include <vector>

//! Emit every graph cache and variable traversal identity used by the differential probe.
void snapshot(const triton::ast::SharedAbstractNode& node) {
  if (!node) { std::cout << "null\n"; return; }
  std::cout << node << '\n' << node->evaluate() << '\n' << node->getHash() << '\n'
            << node->getLevel() << ',' << node->getBitvectorSize() << ',' << node->getType()
            << ',' << node->isSymbolized() << ',' << node->isLogical() << '\n';
  for (const auto& n : triton::ast::search(node, triton::ast::VARIABLE_NODE))
    std::cout << reinterpret_cast<triton::ast::VariableNode*>(n.get())->getSymbolicVariable()->getId() << ',';
  std::cout << '\n';
}

//! Convert each requested entry or direct value with one persistent converter.
int main(int argc, char** argv) {
  if (argc < 4) return 2;
  triton::Context ctx(triton::arch::ARCH_AARCH64);
  auto ast = ctx.getAstContext();
  llvm::LLVMContext llvm;
  std::string mode = argv[1];
  std::vector<triton::ast::SharedAbstractNode> owners;
  if (mode == "forward" || mode == "stream") {
    auto x = ast->variable(ctx.newSymbolicVariable(8, "x"));
    auto y = ast->variable(ctx.newSymbolicVariable(8, "y"));
    auto node = ast->bvadd(y, x);
    if (mode == "forward") {
      triton::ast::TritonToLLVM converter(llvm);
      for (int i = 3; i < argc; ++i) converter.convert(node, argv[i], std::string(argv[2]) == "1");
      auto module = converter.convert(ast->bvsub(x, y), "tail", false);
      std::string text; llvm::raw_string_ostream out(text); module->print(out, nullptr);
      std::cout << text;
    } else {
      triton::engines::lifters::LiftingToLLVM lifter;
      std::ostringstream out; out << "prefix\n";
      auto expression = ctx.newSymbolicExpression(node);
      auto& first = lifter.liftToLLVM(out, node, argv[3], false);
      auto& second = lifter.liftToLLVM(out, expression, argv[3], true);
      std::cout << (&first == &out && &second == &out) << '\n' << out.str();
    }
    return 0;
  }
  if (mode == "ast") {
    owners.push_back(ast->variable(ctx.newSymbolicVariable(8, "existing")));
    ctx.setConcreteVariableValue(reinterpret_cast<triton::ast::VariableNode*>(owners.back().get())->getSymbolicVariable(), 37);
  }
  llvm::SMDiagnostic diagnostic;
  auto module = llvm::parseIRFile(argv[2], diagnostic, llvm);
  if (!module) { diagnostic.print("probe", llvm::errs()); return 3; }
  auto converter = mode == "ast" ? std::make_unique<triton::ast::LLVMToTriton>(ast)
                                : std::make_unique<triton::ast::LLVMToTriton>(ctx);
  for (int i = 3; i < argc; ++i) {
    try {
      std::string name = argv[i];
      auto separator = name.find(':');
      auto functionName = name.substr(0, separator);
      triton::ast::SharedAbstractNode node;
      if (mode == "value" || mode == "instruction") {
        auto function = module->getFunction(functionName);
        if (!function) throw std::runtime_error("missing probe function");
        auto terminator = function->getEntryBlock().getTerminator();
        llvm::Value* value = mode == "value" ? terminator->getOperand(0) : terminator;
        if (separator != std::string::npos) {
          auto selected = name.substr(separator + 1);
          for (auto& block : *function) for (auto& instruction : block)
            if (instruction.getName() == selected) value = &instruction;
          for (auto& argument : function->args()) if (argument.getName() == selected) value = &argument;
        }
        node = converter->convert(value);
      } else node = converter->convert(module.get(), functionName.c_str());
      owners.push_back(node); snapshot(node);
    } catch (const triton::exceptions::Exception& error) { std::cout << "error:" << error.what() << '\n'; }
  }
  for (const auto& pair : ctx.getSymbolicVariables()) std::cout << pair.first << ',';
  std::cout << '\n' << ctx.newSymbolicVariable(8)->getId() << '\n';
}
