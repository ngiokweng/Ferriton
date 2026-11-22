"""Native data/effect workloads. No disassembler or instruction execution."""
from itertools import product


def op(action, **fields):
    return {"op": "instruction_" + action, "instruction": "i", **fields}


def state(key="i"):
    return op("state", instruction=key)


def reg(identifier=288, high=63, low=0, parent=288, **fields):
    return {"id": identifier, "name": f"arm-{identifier}", "parent": parent,
            "high": high, "low": low, "mutable": True, **fields}


def imm(value=7, size=1, **fields):
    return {"value": value, "size": size, **fields}


def node(key, kind, **fields):
    return {"op": "node", "key": key, "ctx": "c", "kind": kind, **fields}


def expression(key="e", root="x", **fields):
    return {"op": "expression", "key": key, "node": root, "id": 7, "type": 2, "comment": "shared", **fields}


def effect(slot, root="x", **fields):
    if slot in ("load", "store"):
        fields = {"memory": "m", **fields}
    else:
        fields = {"value": imm() if slot == "immediate" else reg(), **fields}
    return op("effect", slot=slot, node=root, **fields)


def case(name, operations, prefix=True):
    initial = [{"op": "context", "key": "c"}, node("x", "bv", value="0x1", size=8),
               node("y", "bv", value="0x2", size=8), {"op": "memory", "key": "m", "address": 0x1000, "size": 8},
               {"op": "instruction", "key": "i"}] if prefix else []
    return {"name": name, "area": name.split("-")[0], "request": {"ops": initial + operations}}


def workloads():
    yield case("default-and-three-constructors", [state(),
        {"op": "instruction", "key": "i", "value": [1, 2, 3]}, state(),
        {"op": "instruction", "key": "i", "value": [255], "address": (1 << 64) - 1}, state()])
    for size in range(17):
        yield case(f"opcode-{size}", [op("opcode", value=list(range(16))), op("opcode", value=[255] * size), state(),
            op("opcode", value=[]), state(), op("opcode", value=[17] * 17), state(),
            {"op": "instruction", "key": "bad", "value": [17] * 17}])
    for slot in ("size", "thread", "type"):
        for value in (0, 1, 15, 16, 17, 255, (1 << 31) - 1, 1 << 31, (1 << 32) - 1):
            yield case(f"number-{slot}-{value}", [op("number", slot=slot, value=value), state()])
    for address, size in product((0, 1, (1 << 32) - 1, 1 << 32, (1 << 63), (1 << 64) - 1), (0, 1, 16, (1 << 32) - 1)):
        yield case(f"address-{address:x}-{size}", [op("number", slot="address", value=address), op("number", slot="size", value=size), state()])
    for slot, limit in (("architecture", 6), ("condition", 15), ("prefix", 4)):
        for value in range(limit + 1):
            yield case(f"enum-{slot}-{value}", [op("number", slot=slot, value=value), state(), op("clear"), state()])
    flag_names = ("thumb", "branch", "control_flow", "condition_taken", "tainted", "write_back", "update_flag")
    for flags in product((False, True), repeat=len(flag_names)):
        yield case("flags-" + "".join(str(int(x)) for x in flags),
                   [op("flag", slot=slot, value=value) for slot, value in zip(flag_names, flags)] + [state(), op("clear"), state()])
    for index, text in enumerate(("", "mov x0, x1", "指令🙂", "before\x00after", "\n\r\t", "long" * 1000)):
        yield case(f"disassembly-{index}", [op("disassembly", value=text), state(), expression(),
            op("expression", expr="e"), {"op": "expression_state", "expr": "e"},
            op("copy", key="q", thumb=True), state("q"), op("clear"), state()])
    for source_thumb, destination_thumb in product((False, True), repeat=2):
        yield case(f"assignment-thumb-{int(source_thumb)}-{int(destination_thumb)}", [
            {"op": "instruction", "key": "q"}, op("flag", slot="thumb", value=source_thumb),
            op("flag", instruction="q", slot="thumb", value=destination_thumb),
            op("number", slot="architecture", value=2), op("disassembly", value="source"),
            op("undefined", value=reg()), op("assign", instruction="q", source="i"), state("q"),
            op("assign", instruction="q", source="q"), state("q"), op("clear", instruction="q"), state("q")])

    for slot in ("load", "store", "read", "write", "immediate"):
        fields = {"memory": "m"} if slot in ("load", "store") else {"value": imm() if slot == "immediate" else reg()}
        yield case(f"effects-{slot}-dedup-and-null", [effect(slot), effect(slot), state(), effect(slot, "y"), state(),
            effect(slot, None), state(), op("remove", slot=slot, **fields), state()])
        # First insertion preserves the first value snapshot even for equivalent
        # native ordering keys with different metadata; node identity dedups.
        if slot in ("read", "write"):
            different = {"value": reg(name="different", high=31, shift=1, shift_value=3)}
        elif slot == "immediate":
            different = {"value": imm(shift=1, shift_value=3)}
        else:
            different = {"memory": "other"}
        yield case(f"effects-{slot}-equivalent-key-snapshot", [
            {"op": "memory_copy", "memory": "m", "key": "other"},
            {"op": "memory_pc", "memory": "other", "value": 0x1234},
            effect(slot), effect(slot, **different), state(), effect(slot, "y", **different), state(),
            op("copy", key="q", thumb=False), op("clear"), state("q"), state()])
        unique = []
        for value in (9, 3, 7, 1):
            unique += [{"op": "memory", "key": "m", "address": value, "size": 1},
                       effect(slot, value=imm(value)) if slot == "immediate" else
                       effect(slot, value=reg(288 + value)) if slot in ("read", "write") else effect(slot)]
        yield case(f"effects-{slot}-unique-key-order", unique + [state()])

    for slot in ("load", "store"):
        yield case(f"removal-{slot}-address-only", [effect(slot),
            {"op": "memory", "key": "narrow", "address": 0x1000, "size": 1}, effect(slot, "y", memory="narrow"),
            {"op": "memory", "key": "other", "address": 0x1001, "size": 8}, effect(slot, memory="other"), state(),
            op("remove", slot=slot, memory="narrow"), state()])
    yield case("removal-immediate-value-only", [effect("immediate", value=imm(7, 1)), effect("immediate", "y", value=imm(7, 8)),
        effect("immediate", value=imm(8, 1)), state(), op("remove", slot="immediate", value=imm(7, 2)), state()])
    for slot in ("read", "write"):
        yield case(f"removal-{slot}-id-only", [effect(slot), effect(slot, "y", value=reg(high=7, low=0)),
            effect(slot, value=reg(289)), state(), op("remove", slot=slot, value=reg(name="erase", high=31)), state()])
    yield case("undefined-dedup-clear-assignment", [op("undefined", value=reg()), op("undefined", value=reg(name="ignored")),
        op("undefined", value=reg(289)), state(), op("clear"), state(), op("remove", slot="undefined", value=reg(high=7)), state(),
        {"op": "instruction", "key": "q"}, op("assign", source="q"), state()])

    for width in range(1, 513):
        yield case(f"width-{width}", [node("wide", "bv", value=hex((1 << width) - 1), size=width),
            effect("read", "wide"), expression(root="wide"), op("expression", expr="e"), state(),
            op("copy", key="q", thumb=False), state("q"), op("clear"), state()])
    for slot in ("load", "store", "immediate"):
        initial = [{"op": "memory", "key": "left", "address": 1, "size": 64},
                   {"op": "memory", "key": "right", "address": 2, "size": 1}]
        left = {"value": imm(1, 64)} if slot == "immediate" else {"memory": "left"}
        right = {"value": imm(2, 1)} if slot == "immediate" else {"memory": "right"}
        yield case(f"collision-{slot}-different-primary-values", initial + [
            effect(slot, **left), effect(slot, **right), state(), effect(slot, "y", **right), state(),
            op("remove", slot=slot, **left), state(), op("remove", slot=slot, **right), state()])

    yield case("mutation-shared-node-independent-values", [node("sum", "add", left="x", right="y"),
        {"op": "memory_lea", "memory": "m", "node": "sum"}, effect("load", "sum"),
        op("copy", key="q", thumb=False), {"op": "memory_address", "memory": "m", "value": 17},
        {"op": "node_state", "node": "sum"}, state(),
        {"op": "set_child", "node": "sum", "index": 0, "child": "y"}, state(), state("q"),
        {"op": "node_state", "node": "sum"}])

    for kind in ("immediate", "memory", "register"):
        payload = {"memory": "m"} if kind == "memory" else {"value": imm() if kind == "immediate" else reg()}
        yield case(f"operand-{kind}-inactive-payload-copy", [
            {"op": "operand", "key": "o", "kind": kind, **payload}, {"op": "operand_state", "operand": "o"},
            {"op": "memory_lea", "memory": "m", "node": "x"},
            {"op": "operand_set", "operand": "o", "kind": "memory", "memory": "m"},
            {"op": "operand_set", "operand": "o", "kind": "immediate", "value": imm(123, 2)},
            {"op": "operand_set", "operand": "o", "kind": "register", "value": reg(290, high=31)},
            {"op": "operand_state", "operand": "o"}, {"op": "operand_copy", "operand": "o", "key": "p"},
            op("operand", operand="o"), {"op": "operand_set", "operand": "o", "kind": "immediate", "value": imm(99)},
            op("get_operand", index=0, key="returned"), {"op": "operand_state", "operand": "returned"},
            {"op": "operand_assign", "operand": "o", "source": "p"}, {"op": "operand_assign", "operand": "o", "source": "o"},
            {"op": "operand_compare", "left": "o", "right": "p"}, state()])
    operands = [("immediate", {"value": imm(7, 1)}), ("immediate", {"value": imm(7, 2)}),
                ("memory", {"memory": "m"}), ("register", {"value": reg()}), ("register", {"value": reg(289)})]
    for left, right in product(range(len(operands)), repeat=2):
        a, b = operands[left], operands[right]
        yield case(f"compare-{left}-{right}", [{"op": "operand", "key": "a", "kind": a[0], **a[1]},
            {"op": "operand", "key": "b", "kind": b[0], **b[1]}, {"op": "operand_compare", "left": "a", "right": "b"}])

    for address in (0, 0x1000, (1 << 64) - 8, (1 << 64) - 1):
        for delta in (0, 1, 7, 8, 9):
            yield case(f"overlap-memory-{address:x}-{delta}", [
                {"op": "memory_address", "memory": "m", "value": address}, effect("load"), effect("store"),
                {"op": "memory", "key": "target", "address": (address + delta) % (1 << 64), "size": 1},
                {"op": "operand", "key": "o", "kind": "memory", "memory": "target"}, op("query", operand="o")])
    for high, low, parent in ((63, 0, 288), (31, 0, 288), (15, 8, 288), (95, 64, 288), (63, 0, 289)):
        yield case(f"overlap-register-{high}-{low}-{parent}", [effect("read"), effect("write"),
            {"op": "operand", "key": "o", "kind": "register", "value": reg(289, high, low, parent)}, op("query", operand="o")])
    for value, size in ((7, 1), (7, 2), (8, 1)):
        yield case(f"overlap-immediate-{value}-{size}", [effect("immediate"),
            {"op": "operand", "key": "o", "kind": "immediate", "value": imm(value, size)}, op("query", operand="o")])

    yield case("expressions-shared-writeback-sticky-taint", [expression(), op("number", slot="address", value=0x1000),
        op("disassembly", value="first"), op("expression", expr="e"), op("expression", expr="e"), state(),
        {"op": "instruction", "key": "q", "address": 0x2000}, op("disassembly", instruction="q", value="second"),
        op("expression", instruction="q", expr="e"), state(), state("q"),
        {"op": "expression_tainted", "expr": "e", "value": True}, state(), op("taint"), state(),
        {"op": "expression_tainted", "expr": "e", "value": False}, op("taint"), state(),
        op("flag", slot="tainted", value=False), op("taint"), state(),
        op("expression", expr=None), state(), op("get_expression", index=0, key="returned"),
        {"op": "expression_state", "expr": "returned"}])
    yield case("expressions-live-symbolization-and-null-root", [
        {"op": "variable", "key": "v", "id": 0, "type": 2, "origin": 0, "size": 8, "alias": "input", "comment": ""},
        node("symbol", "variable", var="v"), expression(root="x"), effect("read", "symbol"), state(),
        op("expression", expr="e"), state(), {"op": "expression_ast", "expr": "e", "node": "symbol"}, state(),
        {"op": "expression_ast", "expr": "e", "node": "y"}, state(), expression("null", None),
        op("expression", expr="null"), state()])
    for slot in ("load", "store", "read", "write", "immediate"):
        yield case(f"lifetime-{slot}-copies-and-clear", [
            {"op": "watch_node", "node": "x", "key": "w"}, effect(slot), op("copy", key="q", thumb=False),
            {"op": "drop_node", "key": "x"}, {"op": "alive_node", "key": "w"}, op("clear"),
            {"op": "alive_node", "key": "w"}, {"op": "drop_instruction", "key": "q"}, {"op": "alive_node", "key": "w"}])
    yield case("lifetime-inactive-operand-lea", [
        {"op": "watch_node", "node": "x", "key": "w"}, {"op": "memory_lea", "memory": "m", "node": "x"},
        {"op": "operand", "key": "o", "kind": "immediate", "value": imm()},
        {"op": "operand_set", "operand": "o", "kind": "memory", "memory": "m"}, op("operand", operand="o"),
        {"op": "drop_node", "key": "x"}, {"op": "drop_memory", "key": "m"}, {"op": "drop_operand", "key": "o"},
        {"op": "alive_node", "key": "w"}, op("get_operand", index=0, key="returned"), op("clear"),
        {"op": "alive_node", "key": "w"}, {"op": "drop_operand", "key": "returned"}, {"op": "alive_node", "key": "w"}])
    yield case("lifetime-expression-getter-assignment", [
        {"op": "watch_node", "node": "x", "key": "w"}, expression(), op("expression", expr="e"),
        op("copy", key="q", thumb=False), op("get_expression", index=0, key="returned"),
        {"op": "drop_node", "key": "x"}, {"op": "drop_expression", "key": "e"},
        {"op": "alive_node", "key": "w"}, op("clear"), op("clear", instruction="q"),
        {"op": "alive_node", "key": "w"}, {"op": "drop_expression", "key": "returned"},
        {"op": "alive_node", "key": "w"}])
    yield case("lifetime-assignment-releases-replaced-effects", [
        {"op": "watch_node", "node": "x", "key": "w"}, effect("read"),
        {"op": "drop_node", "key": "x"}, {"op": "alive_node", "key": "w"},
        {"op": "instruction", "key": "empty"}, op("assign", source="empty"),
        {"op": "alive_node", "key": "w"}])
    # Reuse the actual 55-kind builder without modifying historical workloads.
    import importlib.util
    from pathlib import Path
    spec = importlib.util.spec_from_file_location("_instruction_all_kinds", Path(__file__).resolve().parents[1] / "path-constraint-planning/corpus.py")
    retained = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(retained)
    for mode in (0, 1, 2):
        initial, roots = retained.all_kinds()
        for index, root in enumerate(roots):
            yield case(f"kinds-{mode}-{index}", initial + [
                {"op": "representation", "ctx": "c", "id": mode}, {"op": "instruction", "key": "i"},
                {"op": "memory", "key": "m", "address": 0, "size": 1},
                effect("read", root), expression(root=root), op("expression", expr="e"), state(),
                op("copy", key="q", thumb=False), op("clear"), state("q")], prefix=False)
