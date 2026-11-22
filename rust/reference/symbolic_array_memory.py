"""Observe fixed-address MEMORY_ARRAY behavior in the pinned native Context."""

import hashlib
import json
from pathlib import Path
import sys

_native = Path(__file__).resolve().parents[1] / "oracle-native/triton-507-build/src/libtriton/Release"
_binary = _native / "triton.pyd"
_sha256 = "1be976a3ebda552e0afdf56a2e632f75303bc0ca430ba0dd1cf1e49f062a2044"
assert hashlib.sha256(_binary.read_bytes()).hexdigest() == _sha256
sys.path.insert(0, str(_native))
try:
    import triton
finally:
    sys.path.remove(str(_native))
assert Path(triton.__file__).resolve() == _binary


def _node(node):
    return {
        "kind": node.getType(), "width": node.getBitvectorSize(),
        "array": node.isArray(), "logical": node.isLogical(),
        "symbolized": node.isSymbolized(), "value": hex(node.evaluate()),
        "hash": hex(node.getHash()), "level": node.getLevel(), "text": str(node),
    }


def _expr(expr):
    if expr is None:
        return None
    origin = expr.getOrigin()
    return {
        "id": expr.getId(), "kind": expr.getType(), "comment": expr.getComment(),
        "origin": [origin.getAddress(), origin.getSize()] if expr.isMemory() else None,
        "ast": _node(expr.getAst()),
    }


def _uint(value, bits):
    if type(value) is not int or not 0 <= value < 1 << bits:
        raise ValueError("unsigned integer out of range")
    return value


def _access(op):
    return triton.MemoryAccess(_uint(op["addr"], 64), _uint(op["size"], 32))


def _observe(ctx, ops):
    ast = ctx.getAstContext()
    variables, expressions, nodes = {}, {}, {}
    rows = []
    for op in ops:
        try:
            result = None
            match op["op"]:
                case "mode":
                    mode = getattr(triton.MODE, op["name"])
                    if mode not in (triton.MODE.ALIGNED_MEMORY, triton.MODE.ONLY_ON_SYMBOLIZED,
                                    triton.MODE.AST_OPTIMIZATIONS, triton.MODE.MEMORY_ARRAY,
                                    triton.MODE.SYMBOLIZE_LOAD, triton.MODE.SYMBOLIZE_STORE):
                        raise ValueError("mode out of scope")
                    ctx.setMode(mode, op["enable"])
                case "representation":
                    ctx.setAstRepresentationMode(getattr(triton.AST_REPRESENTATION, op["name"]))
                case "write":
                    ctx.setConcreteMemoryValue(_access(op), _uint(op["value"], 512))
                case "write_byte":
                    ctx.setConcreteMemoryValue(_uint(op["addr"], 64), _uint(op["value"], 8))
                case "write_area":
                    ctx.setConcreteMemoryAreaValue(_uint(op["addr"], 64), bytes.fromhex(op["data"]))
                case "read":
                    result = hex(ctx.getConcreteMemoryValue(_access(op)))
                case "read_area":
                    if _uint(op["size"], 8) > 128:
                        raise ValueError("area too large")
                    result = ctx.getConcreteMemoryAreaValue(_uint(op["addr"], 64), op["size"]).hex()
                case "defined":
                    result = ctx.isConcreteMemoryValueDefined(_access(op))
                case "clear_concrete":
                    ctx.clearConcreteMemoryValue(_access(op))
                case "symbolize":
                    var = ctx.symbolizeMemory(_access(op), op.get("alias", ""))
                    variables[op["as"]] = var
                    result = {
                        "id": var.getId(), "name": var.getName(), "kind": var.getType(),
                        "origin": var.getOrigin(), "width": var.getBitSize(),
                        "alias": var.getAlias(), "value": hex(ctx.getConcreteVariableValue(var)),
                    }
                case "set_variable":
                    ctx.setConcreteVariableValue(variables[op["var"]], _uint(op["value"], 512))
                case "new_expr":
                    node = nodes[op["node"]] if "node" in op else ast.bv(
                        _uint(op["value"], 512), _uint(op["width"], 32))
                    expr = ctx.newSymbolicExpression(node)
                    expressions[op["as"]] = expr
                    result = _expr(expr)
                case "assign":
                    ctx.assignSymbolicExpressionToMemory(expressions[op["expr"]], _access(op))
                case "replace_expr_ast":
                    expr = expressions[op["expr"]]
                    expr.setAst(ast.bv(_uint(op["value"], 512), _uint(op["width"], 32)))
                    result = _expr(expr)
                case "cell":
                    expr = ctx.getSymbolicMemory(_uint(op["addr"], 64))
                    if "as" in op and expr is not None:
                        expressions[op["as"]] = expr
                    result = _expr(expr)
                case "expr":
                    result = _expr(expressions[op["expr"]])
                case "map":
                    result = [[address, _expr(expr)]
                              for address, expr in sorted(ctx.getSymbolicMemory().items())]
                case "expression_ids":
                    result = sorted(ctx.getSymbolicExpressions())
                case "memory_ast":
                    node = ctx.getMemoryAst(_access(op))
                    if "as" in op:
                        nodes[op["as"]] = node
                    result = _node(node)
                case "saved_ast":
                    result = _node(nodes[op["node"]])
                case "value":
                    result = hex(ctx.getSymbolicMemoryValue(_access(op)))
                case "value_byte":
                    result = hex(ctx.getSymbolicMemoryValue(_uint(op["addr"], 64)))
                case "symbolized":
                    result = ctx.isMemorySymbolized(_access(op))
                case "concretize":
                    ctx.concretizeMemory(_access(op))
                case "concretize_byte":
                    ctx.concretizeMemory(_uint(op["addr"], 64))
                case "concretize_all":
                    ctx.concretizeAllMemory()
                case _:
                    raise ValueError("unknown operation")
            rows.append({"ok": result})
        except TypeError as error:
            rows.append({"error": str(error)})
    return rows


def scenario(request: str) -> str:
    """Capture a sequence of native operations on one ARM context."""
    try:
        data = json.loads(request)
        architecture = {"arm32": triton.ARCH.ARM32, "aarch64": triton.ARCH.AARCH64}[
            data["arch"]]
        ops = data["ops"]
        if type(ops) is not list or len(ops) > 256 or any(type(op) is not dict for op in ops):
            return '"invalid request"'
        return json.dumps(_observe(triton.TritonContext(architecture), ops),
                          ensure_ascii=False, sort_keys=True, separators=(",", ":"))
    except (ValueError, TypeError, KeyError, AttributeError, OverflowError, RecursionError):
        return '"invalid request"'
