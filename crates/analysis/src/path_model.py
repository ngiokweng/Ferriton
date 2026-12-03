"""Standalone bitvector path model. Import evaluate() or run with JSON input on stdin."""

import json
import time

MODEL = {}  # Replaced by the host with the immutable, validated formula environment.


class ModelError(ValueError):
    """An explicit model failure with bounded, evidence-bound diagnostic details."""

    def __init__(self, code, node=None, **detail):
        """Build an error from `code`, optional evidence `node` and bounded diagnostic fields."""
        self.detail = {"code": code, **detail}
        if node:
            self.detail.update({"nodeId": node["id"], **{key: node[key] for key in
                ("executionId", "sourceLine", "absoluteAddress", "instanceId", "register") if key in node}})
        super().__init__(code)


def _signed(value, width):
    return value - (1 << width) if value & (1 << (width - 1)) else value


def _operation(op, args, width, widths):
    a = args[0]
    b = args[1] if len(args) > 1 else None
    if op == "BVADD": return a + b
    if op == "BVSUB": return a - b
    if op == "BVMUL": return a * b
    if op == "BVNEG": return -a
    if op == "BVAND": return a & b
    if op == "BVOR": return a | b
    if op == "BVXOR": return a ^ b
    if op == "BVNAND": return ~(a & b)
    if op == "BVNOR": return ~(a | b)
    if op == "BVXNOR": return ~(a ^ b)
    if op == "BVNOT": return ~a
    if op == "BVSHL": return a << b if b < width else 0
    if op == "BVLSHR": return a >> b if b < width else 0
    if op == "BVASHR": return _signed(a, width) >> min(b, width)
    if op in ("BVROL", "BVROR"):
        if widths[0] == 0: a, b = b, a
        b %= width
        return (a << b) | (a >> (width - b)) if op == "BVROL" else (a >> b) | (a << (width - b))
    if op == "EXTRACT": return args[2] >> b
    if op == "ZX": return b
    if op == "SX": return _signed(b, widths[1])
    if op == "CONCAT":
        result = 0
        for value, bits in zip(args, widths): result = (result << bits) | value
        return result
    if op == "BSWAP": return int.from_bytes(a.to_bytes((width + 7) // 8, "little"), "big")
    if op == "EQUAL": return int(a == b)
    if op == "DISTINCT": return int(len(set(args)) == len(args))
    if op == "LAND": return int(all(args))
    if op == "LOR": return int(any(args))
    if op == "LXOR": return sum(args) % 2
    if op == "IFF": return int(len(set(args)) == 1)
    if op == "LNOT": return int(not a)
    if op == "ITE": return b if a else args[2]
    if op in ("BVULT", "BVULE", "BVUGT", "BVUGE", "BVSLT", "BVSLE", "BVSGT", "BVSGE"):
        if op.startswith("BVS"): a, b = _signed(a, widths[0]), _signed(b, widths[1])
        return int({"LT": a < b, "LE": a <= b, "GT": a > b, "GE": a >= b}[op[-2:]])
    if op == "BVUDIV": return a // b if b else (1 << width) - 1
    if op == "BVUREM": return a % b if b else a
    if op in ("BVSDIV", "BVSREM", "BVSMOD"):
        a, b = _signed(a, width), _signed(b, width)
        if not b: return (1 if a < 0 else -1) if op == "BVSDIV" else a
        quotient = (abs(a) // abs(b)) * (-1 if (a < 0) != (b < 0) else 1)
        if op == "BVSDIV": return quotient
        if op == "BVSREM": return a - quotient * b
        return a % b
    raise ModelError("unsupported_operation", op=op)


def _number(value, node):
    if isinstance(value, bool) or not isinstance(value, (int, str)) or isinstance(value, str) and len(value) > 160:
        raise ModelError("invalid_source", node)
    try:
        return int(value, 16 if value.startswith("0x") else 10) if isinstance(value, str) else value
    except ValueError:
        raise ModelError("invalid_source", node) from None


def _source(node):
    return node["kind"] in ("entryRegister", "entryMemory") or (
        node["kind"] == "unknownSource" and node.get("policy") == "frozen"
        and node.get("provenance", {}).get("kind") == "OpaqueCall"
        and node.get("value") is not None)


def evaluate(inputs, check_observed=False, max_nodes=8192, millis=30000, cancellation=None):
    """Compute a report from exact source-ID `inputs`, or raise ModelError with evidence.

    `check_observed` checks recorded producer/target values; `max_nodes` (0..8192)
    and `millis` (1..30000) bound work. The returned report contains computed
    output, model/proof identity, observation status and evaluated/checked/guard counts.
    Optional `cancellation` returns whether a managed caller requested a stop.
    Missing, unknown, invalid, out-of-scope or over-budget data fails explicitly.
    """
    started = time.monotonic()
    if MODEL.get("formulaStatus") != "complete": raise ModelError("unknown_data")
    if not isinstance(inputs, dict): raise ModelError("invalid_inputs")
    if not isinstance(max_nodes, int) or not 0 <= max_nodes <= 8192: raise ModelError("invalid_budget")
    if not isinstance(millis, int) or not 1 <= millis <= 30000: raise ModelError("invalid_budget")
    if len(MODEL["nodes"]) > max_nodes: raise ModelError("node_budget")
    sources = {n["sourceId"]: n for n in MODEL["nodes"] if _source(n)}
    if inputs.keys() - sources.keys(): raise ModelError("extra_source")
    supplied = {}
    for key, source in sources.items():
        if cancellation is not None and cancellation(): raise ModelError("cancelled", source)
        if key not in inputs and source["policy"] != "frozen": raise ModelError("missing_source", source)
        value = _number(inputs.get(key, source["value"]), source)
        if not 0 <= value < (1 << source["bitWidth"]): raise ModelError("source_width", source)
        if source["policy"] == "frozen" and value != int(source["value"], 0):
            raise ModelError("frozen_source_changed", source)
        supplied[key] = value
    values, widths, checked = {}, {}, 0
    for node in MODEL["nodes"]:
        if cancellation is not None and cancellation(): raise ModelError("cancelled", node)
        if (time.monotonic() - started) * 1000 >= millis: raise ModelError("time_budget", node)
        if node["id"] in values or any(key not in values for key in node["inputs"]):
            raise ModelError("invalid_graph", node)
        args = [values[key] for key in node["inputs"]]
        width = node["bitWidth"]
        if not isinstance(width, int) or not 0 <= width <= 512: raise ModelError("invalid_width", node)
        if _source(node):
            value = supplied[node["sourceId"]]
        elif node["kind"] == "constant":
            value = int(node["value"])
        elif node["kind"] in ("producer", "entryDefinition", "memoryRead") and len(args) == 1:
            value = args[0]
        elif node["kind"] == "operation":
            value = _operation(node["op"], args, width, [widths[key] for key in node["inputs"]])
        else:
            raise ModelError("unknown_data", node)
        values[node["id"]] = value & ((1 << width) - 1) if width else value
        widths[node["id"]] = width
        if check_observed and (_source(node) or node["kind"] in ("producer", "entryDefinition", "memoryRead")) and node.get("value") is not None:
            checked += 1
            if values[node["id"]] != int(node["value"], 0):
                raise ModelError("mismatch", node, expected=node["value"], actual=hex(values[node["id"]]))
    for guard in MODEL["guards"]:
        if cancellation is not None and cancellation(): raise ModelError("cancelled")
        if values.get(guard["root"]) != 1:
            raise ModelError("address_guard_failed" if guard["kind"] == "recordedAddress" else "guard_failed", next(n for n in MODEL["nodes"] if n["id"] == guard["root"]), guardKind=guard["kind"])
    output = hex(values[MODEL["root"]])
    if check_observed and MODEL.get("value") is not None and int(output, 16) != int(MODEL["value"], 0):
        raise ModelError("mismatch", next(n for n in MODEL["nodes"] if n["id"] == MODEL["root"]),
                         expected=MODEL["value"], actual=output)
    return {"output": output, "modelId": MODEL["modelId"], "proofStatus": MODEL["proofStatus"],
            "observationStatus": "matched" if check_observed else "notChecked", "checkedNodes": checked,
            "evaluatedNodes": len(values), "guardCount": len(MODEL["guards"])}


def _unique(pairs):
    result = {}
    for key, value in pairs:
        if key in result: raise ModelError("duplicate_key")
        result[key] = value
    return result


def main():
    """Read bounded stdin/CLI assignments; print a JSON report and return 0, or failure/1."""
    import argparse
    import sys
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--observed", action="store_true")
    parser.add_argument("--millis", type=int, default=30000)
    args = parser.parse_args()
    try:
        if args.observed:
            inputs = {n["sourceId"]: n["value"] for n in MODEL["nodes"] if _source(n)}
        else:
            raw = sys.stdin.buffer.read(65537)
            if len(raw) > 65536: raise ModelError("input_budget")
            inputs = json.loads(raw.decode("utf-8"), object_pairs_hook=_unique)
        result = evaluate(inputs, check_observed=args.observed, millis=args.millis)
    except (ModelError, ValueError, KeyError, TypeError, IndexError, OverflowError) as error:
        result = {"modelId": MODEL.get("modelId"), "proofStatus": MODEL.get("proofStatus"),
                  "observationStatus": "failed" if args.observed else "notChecked",
                  "error": error.detail if isinstance(error, ModelError) else {"code": "invalid_model_or_input"}}
    print(json.dumps(result, ensure_ascii=True, separators=(",", ":")))
    return 1 if "error" in result else 0


if __name__ == "__main__":
    raise SystemExit(main())
