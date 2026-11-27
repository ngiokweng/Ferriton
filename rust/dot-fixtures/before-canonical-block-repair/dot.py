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
            elif legend:
                line = "legend -> " + name(legend[1]) + legend[2] + "\n"
            records.append(line)
        index += 1
    return sorted(records)


def scenario(request: str) -> str:
    """Return repeated AST/expression exports, metadata and native guard errors."""
    try:
        arg = json.loads(request)
        if not isinstance(arg, dict) or set(arg) != {"case", "representation", "sequence"}:
            return INVALID
        if type(arg["case"]) is not int or not 0 <= arg["case"] < 99: return INVALID
        if type(arg["representation"]) is not int or not 0 <= arg["representation"] < 3: return INVALID
        if type(arg["sequence"]) is not int or not 0 <= arg["sequence"] < 3: return INVALID
    except (ValueError, TypeError):
        return INVALID
    from symbolic_export import _build, _programs
    t, observer, *_handles = _native()
    fixtures = _programs()
    if arg["case"] >= len(fixtures) + 2:
        return INVALID
    if arg["case"] < len(fixtures):
        ctx, expression, owners = _build(fixtures[arg["case"]], t)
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
                text = ctx.liftToDot(root if entry == "ast" else expression)
            row = {"dot": _canonical(text, identities)}
        except Exception as error:
            row = {"error": str(error)}
        row["mode"] = ctx.getAstRepresentationMode()
        result.append(row)
    return json.dumps(result, ensure_ascii=False, separators=(",", ":"))
