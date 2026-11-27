"""Observe pinned native DOT graphs with independently identified allocation names."""

from functools import cache
import json
import os
from pathlib import Path
import re
import sys

INVALID = '"invalid request"'


@cache
def _native():
    """Load the retained reference runtime and its independent identity observer."""
    from aarch64_dataflow import _native as triton_native
    t, directory = triton_native()
    folder = Path(__file__).resolve().parents[1] / "dot-fixtures/native-build/Release"
    sys.path.insert(0, str(folder))
    handle = os.add_dll_directory(str(folder))
    import _dot_oracle
    return t, _dot_oracle, directory, handle


def _canonical(text, identities):
    """Rename only DOT identifiers, preserving labels, cluster contents and edge identity."""
    def name(value):
        number = int(value)
        if number in identities:
            return identities[number]
        if number < 100000:
            return "v" + str(number)
        raise ValueError("DOT output contains an unobserved AST identity")
    lines = text.splitlines(keepends=True)
    records = []
    index = 0
    while index < len(lines):
        line = lines[index]
        if line.startswith("legend ["):
            block = [line]
            index += 1
            while lines[index] != '\"];\n':
                block.append(lines[index])
                index += 1
            records.append("".join(block) + lines[index])
            index += 1
            continue
        match = re.match(r"subgraph cluster_(\d+) \{\n$", line)
        if match:
            block = ["subgraph cluster_" + name(match[1]) + " {\n"]
            index += 1
            while lines[index] != "}\n":
                item = lines[index]
                member = re.match(r"  (\d+);\n$", item)
                block.append("  " + name(member[1]) + ";\n" if member else item)
                index += 1
            records.append("".join(block) + "}\n")
        else:
            edge = re.match(r"(\d+) -> (\d+)(.*)\n$", line)
            node = re.match(r"(\d+)( \[.*)\n$", line)
            legend = re.match(r"legend -> (\d+)(.*)\n$", line)
            if edge:
                line = name(edge[1]) + " -> " + name(edge[2]) + edge[3] + "\n"
            elif node:
                line = name(node[1]) + node[2] + "\n"
                while not line.endswith("];\n"):
                    index += 1
                    line += lines[index]
            elif legend:
                line = "legend -> " + name(legend[1]) + legend[2] + "\n"
            records.append(line)
        index += 1
    return sorted(records)


def _extra(case, t):
    """Build statement, raw-leaf and metadata fixtures absent from earlier export inputs."""
    ctx = t.TritonContext(t.ARCH.AARCH64)
    ast = ctx.getAstContext()
    x = ast.variable(ctx.newSymbolicVariable(8, "資料🙂"))
    one = ast.bv(1, 8)
    predicate = ast.equal(x, one)
    if case in (8, 9):
        sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "symbolic-export-fixtures/native-build/Release"))
        import _symbolic_export_oracle as metadata
        first = ctx.newSymbolicExpression(one, "shared-first")
        second = ctx.newSymbolicExpression(one, "shared-second")
        metadata.metadata(first, "", "FIRST")
        metadata.metadata(second, "", "SECOND")
        refs = [ast.reference(first), ast.reference(second)]
        root = ast.bvadd(*(refs if case == 8 else refs[::-1]))
        expression = ctx.newSymbolicExpression(root, "shared-root")
        return ctx, expression, (x, first, second)
    if case >= 10:
        size, stride = ((2, 8), (4, 8), (72, 1), (300, 1), (16, 8), (72, 1))[(case - 10) // 2]
        sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "symbolic-export-fixtures/native-build/Release"))
        import _symbolic_export_oracle as metadata
        values = [ast.bv(0, 1), ast.bv(1, 1)]
        expressions = []
        for index in range((size - 1) * stride + 1):
            owner = ctx.newSymbolicExpression(values[index % 2] if case >= 20 else values[0])
            metadata.metadata(owner, "", "SOURCE" + str(index))
            expressions.append(owner)
        ids = list(range(0, len(expressions), stride))
        if case % 2: ids.reverse()
        root = ast.concat([ast.reference(expressions[index]) for index in ids])
        target = ctx.newSymbolicExpression(root, "bucket-collision")
        return ctx, target, (values, expressions)
    root = (lambda: x, lambda: one.getChildren()[0], lambda: ast.string('alias"\\raw\nnext'),
            lambda: ast.assert_(predicate), lambda: ast.declare(x),
            lambda: ast.compound([ast.declare(x), ast.assert_(predicate)]),
            lambda: getattr(ast, "let")("binding", one, x),
            lambda: ast.bvadd(x, one))[case]()
    expression = ctx.newSymbolicExpression(root, "extra")
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "symbolic-export-fixtures/native-build/Release"))
    import _symbolic_export_oracle as metadata
    metadata.metadata(expression, "comment\x00尾", '0x4000: custom "資料"\nnext\x00tail')
    return ctx, expression, (x, one, predicate)


def scenario(request: str) -> str:
    """Return repeated AST/expression exports, metadata and native guard errors."""
    try:
        arg = json.loads(request)
        if not isinstance(arg, dict) or set(arg) != {"case", "representation", "sequence"}:
            return INVALID
        if type(arg["case"]) is not int or not 0 <= arg["case"] < 121: return INVALID
        if type(arg["representation"]) is not int or not 0 <= arg["representation"] < 3: return INVALID
        if type(arg["sequence"]) is not int or not 0 <= arg["sequence"] < 3: return INVALID
    except (ValueError, TypeError):
        return INVALID
    from symbolic_export import _build, _programs
    t, observer, *_handles = _native()
    fixtures = _programs()
    if arg["case"] >= len(fixtures) + 24:
        return INVALID
    if arg["case"] < len(fixtures):
        ctx, expression, owners = _build(fixtures[arg["case"]], t)
        root = expression.getAst()
        identities = {value: "n" + str(index) for index, value in enumerate(observer.identities(root))}
    elif arg["case"] >= len(fixtures) + 2:
        ctx, expression, owners = _extra(arg["case"] - len(fixtures) - 2, t)
        root = expression.getAst()
        identities = {value: "n" + str(index) for index, value in enumerate(observer.identities(root))}
    else:
        ctx = t.TritonContext(t.ARCH.AARCH64) if arg["case"] == len(fixtures) else t.TritonContext()
        expression, root, identities = None, None, {}
    ctx.setAstRepresentationMode(arg["representation"])
    result = []
    for entry in (("ast", "expression", "ast", "expression"), ("expression", "ast", "expression"), ("null-ast", "null-expression", "ast"))[arg["sequence"]]:
        try:
            if entry == "null-ast" or (entry == "ast" and root is None):
                text = observer.null_ast(ctx)
            elif entry == "null-expression" or (entry == "expression" and expression is None):
                text = observer.null_expression(ctx)
            else:
                text = observer.export_dot(ctx, root if entry == "ast" else expression, entry == "expression")
            row = {"dot": _canonical(text, identities)}
        except Exception as error:
            row = {"error": str(error)}
        row["mode"] = ctx.getAstRepresentationMode()
        result.append(row)
    return json.dumps(result, ensure_ascii=False, separators=(",", ":"))
