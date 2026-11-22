// Isolated native stack/lifetime characterization. No Rust graph is tested.
#include <triton/ast.hpp>
#include <triton/astContext.hpp>
#include <triton/modes.hpp>
#include <triton/symbolicExpression.hpp>
#include <triton/symbolicVariable.hpp>
#include <cstdlib>
#include <iostream>
#include <memory>
#include <sstream>
#include <stdexcept>
#include <string>

int main(int argc,char** argv) {
  try {
    if(argc!=4) throw std::runtime_error("usage: depth LEVEL add|reference drop|duplicate|unroll|print|interior|no-garbage");
    unsigned depth=static_cast<unsigned>(std::stoul(argv[1]));
    std::string shape=argv[2], action=argv[3];
    if(depth<2||depth>40001) throw std::runtime_error("depth outside probe bounds");
    auto ctx=std::make_shared<triton::ast::AstContext>(std::make_shared<triton::modes::Modes>());
    std::weak_ptr<triton::ast::AstContext> weak_ctx=ctx;
    auto sym=std::make_shared<triton::engines::symbolic::SymbolicVariable>(triton::engines::symbolic::UNDEFINED_VARIABLE,0,1,8,"");
    auto root=ctx->variable(sym);
    std::weak_ptr<triton::ast::AbstractNode> leaf=root;
    triton::ast::SharedAbstractNode interior;
    unsigned id=0;
    while(root->getLevel()<depth) {
      if(shape=="reference") root=ctx->reference(std::make_shared<triton::engines::symbolic::SymbolicExpression>(root,id++,triton::engines::symbolic::VOLATILE_EXPRESSION));
      else if(shape=="add") root=ctx->bvadd(root,ctx->bv(1,8));
      else throw std::runtime_error("invalid shape");
      if(action=="interior"&&root->getLevel()==depth/2) interior=root;
    }
    auto snapshot=[&](const char* key,const triton::ast::SharedAbstractNode& n) {
      std::cout<<key<<"="<<n->getLevel()<<","<<n->evaluate()<<","<<n->getHash()<<"\n";
    };
    snapshot("root",root);
    if(action=="duplicate"||action=="unroll") {
      auto copy=action=="duplicate" ? triton::ast::newInstance(root.get()) : triton::ast::unroll(root);
      snapshot("copy",copy);
      std::cout<<"traversal="<<triton::ast::childrenExtraction(copy,true,false).size()<<"\n";
      copy.reset();
    }
    else if(action=="print") {
      for(unsigned i=0;i<3;++i) {
        ctx->setRepresentationMode(static_cast<triton::ast::representations::mode_e>(i));
        std::ostringstream out; out<<root; const auto s=out.str();
        uint64_t hash=14695981039346656037ULL;
        for(unsigned char c:s) { hash^=c; hash*=1099511628211ULL; }
        std::cout<<"print"<<i<<"="<<s.size()<<","<<hash<<"\n";
      }
    }
    std::cout<<std::flush;
    root.reset();
    std::cout<<"leaf_after_drop="<<!leaf.expired()<<"\n";
    if(action=="no-garbage") {
      ctx.reset();
      std::cout<<"context_without_garbage="<<!weak_ctx.expired()<<"\n";
      return 0;
    }
    ctx->garbage();
    std::cout<<"leaf_after_garbage="<<!leaf.expired()<<"\n";
    interior.reset();
    ctx->garbage(); ctx->garbage(); ctx->garbage();
    std::cout<<"leaf_after_release="<<!leaf.expired()<<"\n";
    ctx.reset();
    std::cout<<"context_alive="<<!weak_ctx.expired()<<"\n";
    return 0;
  } catch(const std::exception& e) { std::cerr<<e.what()<<"\n"; return 1; }
}
