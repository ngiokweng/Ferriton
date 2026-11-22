"""Extend a fingerprinted observation transport; do not alter its source.

Only dispatch and malformed-printer guards change. All graph operations still
call the pinned Triton DLL. Generated C++ lives in the native build directory.
"""
import hashlib
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
SOURCE = HERE.parent / "ast-foundation-planning/native/foundation.cpp"
SOURCE_SHA256 = "f1c324acf1d6afcfe969a6c55726cec6deb986d59a9e16b6b9f8a7e384e71bbd"
BINARY = ("and", "ashr", "lshr", "mul", "nand", "nor", "or", "sdiv", "shl",
          "smod", "srem", "sub", "udiv", "urem", "xnor")
UNARY = ("neg", "not")


def generated_source():
    assert hashlib.sha256(SOURCE.read_bytes()).hexdigest() == SOURCE_SHA256
    source = SOURCE.read_text(encoding="utf-8")
    anchor = '      else throw TransportError("unsupported node kind");'
    assert source.count(anchor) == 1
    additions = [f'      else if(kind=="{kind}") n=ctx->bv{kind}(get(nodes,op,"left"),get(nodes,op,"right"));'
                 for kind in BINARY]
    additions += [f'      else if(kind=="{kind}") n=ctx->bv{kind}(get(nodes,op,"node"));'
                  for kind in UNARY]
    source = source.replace(anchor, "\n".join(additions) + "\n" + anchor)
    guard = '      if((n->getType()==BV_NODE||n->getType()==BVADD_NODE||n->getType()==BVXOR_NODE)&&n->getChildren().size()<2)'
    assert source.count(guard) == 1
    binary = "||".join(f"n->getType()==BV{k.upper()}_NODE" for k in (*BINARY, "add", "xor"))
    unary = "||".join(f"n->getType()==BV{k.upper()}_NODE" for k in UNARY)
    source = source.replace(guard, f"      if(((n->getType()==BV_NODE||{binary})&&n->getChildren().size()<2)||(({unary})&&n->getChildren().empty()))")
    assert source.count("_ast_foundation_oracle") == 2
    return source.replace("_ast_foundation_oracle", "_ast_bitvector_oracle")


if __name__ == "__main__":
    Path(sys.argv[1]).write_text(generated_source(), encoding="utf-8")
