"""Deterministic native scenarios for array metadata and sparse-byte semantics."""


def workload(name, index_size=8, *, addresses=(), operations=(), representations=(), skip_state=()):
    ops = [
        {"op": "context", "key": "c"},
        {"op": "node", "key": "a", "ctx": "c", "kind": "array", "index_size": index_size},
    ]
    for label, address, node in addresses:
        ops.append({"op": "array_select_direct", "node": node, "value": f"0x{address:x}"})
    ops.extend(operations)
    nodes = ["a"]
    nodes.extend(op["key"] for op in operations
                 if op.get("op") == "node" and op.get("kind") in ("array", "select", "store")
                 and op["key"] not in skip_state)
    for node in nodes:
        ops.append({"op": "node_state", "node": node, "render": True})
    for representation in representations:
        ops.append({"op": "representation", "ctx": "c", "id": representation})
        for node in nodes:
            ops.append({"op": "node_state", "node": node, "render": True})
    return {"name": name, "area": name.split("-")[0], "request": {"ops": ops}}


def workloads():
    for width in (1, 7, 8, 16, 32, 64, 128, 256, 512):
        yield workload(f"metadata-width-{width}", width)
    for width in (0, 513, 0xFFFFFFFF):
        yield workload(f"metadata-boundary-{width}", width)

    for width in (0, 513):
        yield workload(
            f"numeric-index-outside-bitvector-width-{width}",
            width,
            operations=[
                {"op": "node", "key": "select", "ctx": "c", "kind": "select", "array": "a", "index": 0},
            ],
            skip_state=("select",),
        )

    address_patterns = (
        (0, 0, 1),
        (1, 1, 0xFF),
        ("u64-max", (1 << 64) - 1, 0xAB),
        ("u64-high", (1 << 64) - 2, 0xCD),
    )
    for number, (suffix, address, value) in enumerate(address_patterns):
        label = f"direct_{number}"
        yield workload(
            f"sparse-default-and-byte-{suffix}",
            64,
            operations=[
                {"op": "array_select_direct", "node": "a", "value": f"0x{address:x}"},
                {"op": "array_store_direct", "node": "a", "address": address, "value": value},
                {"op": "array_select_direct", "node": "a", "value": f"0x{address:x}"},
                {"op": "array_store_direct", "node": "a", "address": address, "value": value + 0x100},
                {"op": "array_select_direct", "node": "a", "value": f"0x{address:x}"},
            ],
        )

    concrete_indexes = (0, 1, 2, 0xFE, 0xFF, 0x100, 0x1FF)
    for representation in range(3):
        for index in concrete_indexes:
            yield workload(
                f"select-concrete-r{representation}-at-{index:x}",
                8,
                addresses=(("direct", index, "a"),),
                operations=[
                    {"op": "node", "key": "s", "ctx": "c", "kind": "select", "array": "a", "index": index},
                    {"op": "node_state", "node": "s", "render": True},
                    {"op": "node_index_size", "node": "a"},
                ],
                representations=(representation,),
            )

    for representation in range(3):
        yield workload(
            f"load-store-eval-original-test-r{representation}",
            64,
            addresses=(("initial-empty-read", 10, "a"),),
            operations=[
                {"op": "node", "key": "empty", "ctx": "c", "kind": "select", "array": "a", "index": 10},
                {"op": "node_state", "node": "empty", "render": True},
                {"op": "node", "key": "ff", "ctx": "c", "kind": "bv", "value": "0xff", "size": 8},
                {"op": "node", "key": "mem1", "ctx": "c", "kind": "store", "array": "a", "index": 10, "expr": "ff"},
                {"op": "node", "key": "read1", "ctx": "c", "kind": "select", "array": "mem1", "index": 10},
                {"op": "node", "key": "de", "ctx": "c", "kind": "bv", "value": "0xde", "size": 8},
                {"op": "node", "key": "mem2", "ctx": "c", "kind": "store", "array": "mem1", "index": 0x1000, "expr": "de"},
                {"op": "node_state", "node": "empty", "render": True},
                {"op": "node_state", "node": "read1", "render": True},
                {"op": "node_state", "node": "mem1", "render": True},
                {"op": "node_state", "node": "mem2", "render": True},
                {"op": "node_index_size", "node": "mem2"},
            ],
            representations=(representation,),
        )

    yield workload(
        "symbolic-store-index-and-readback",
        64,
        operations=[
            {"op": "variable", "key": "store_meta", "type": 2, "origin": 0, "id": 0, "size": 64, "alias": "store index", "comment": ""},
            {"op": "variable", "key": "read_meta", "type": 2, "origin": 0, "id": 1, "size": 64, "alias": "read index", "comment": ""},
            {"op": "node", "key": "store_index", "ctx": "c", "kind": "variable", "var": "store_meta"},
            {"op": "node", "key": "read_index", "ctx": "c", "kind": "variable", "var": "read_meta"},
            {"op": "node", "key": "cell", "ctx": "c", "kind": "bv", "value": "0xcc", "size": 8},
            {"op": "node", "key": "mem", "ctx": "c", "kind": "store", "array": "a", "index_node": "store_index", "expr": "cell"},
            {"op": "node", "key": "read", "ctx": "c", "kind": "select", "array": "mem", "index_node": "read_index"},
            {"op": "node", "key": "unmapped", "ctx": "c", "kind": "select", "array": "mem", "index": 0xdead},
            {"op": "node_state", "node": "mem", "render": True},
            {"op": "node_state", "node": "read", "render": True},
            {"op": "node_state", "node": "unmapped", "render": True},
            {"op": "variable_update", "ctx": "c", "name": "SymVar_0", "value": "0xdead"},
            {"op": "node_state", "node": "mem", "render": True},
            {"op": "node_state", "node": "read", "render": True},
            {"op": "node_state", "node": "unmapped", "render": True},
            {"op": "variable_update", "ctx": "c", "name": "SymVar_1", "value": "0xdead"},
            {"op": "node_state", "node": "mem", "render": True},
            {"op": "node_state", "node": "read", "render": True},
            {"op": "node_state", "node": "unmapped", "render": True},
        ],
        skip_state=("mem",),
    )

    yield workload(
        "symbolic-stored-byte-propagation",
        64,
        operations=[
            {"op": "variable", "key": "cell_meta", "type": 2, "origin": 0, "id": 0, "size": 8, "alias": "cell var", "comment": ""},
            {"op": "node", "key": "cell", "ctx": "c", "kind": "variable", "var": "cell_meta"},
            {"op": "node", "key": "one", "ctx": "c", "kind": "bv", "value": "0x1", "size": 8},
            {"op": "node", "key": "sum", "ctx": "c", "kind": "add", "left": "cell", "right": "one"},
            {"op": "node", "key": "mem", "ctx": "c", "kind": "store", "array": "a", "index": 0xdead, "expr": "sum"},
            {"op": "node", "key": "read", "ctx": "c", "kind": "select", "array": "mem", "index": 0xdead},
            {"op": "node_state", "node": "mem", "render": True},
            {"op": "node_state", "node": "read", "render": True},
            {"op": "variable_update", "ctx": "c", "name": "SymVar_0", "value": "0xcb"},
            {"op": "node_state", "node": "sum", "render": True},
            {"op": "node_state", "node": "mem", "render": True},
            {"op": "node_state", "node": "read", "render": True},
        ],
        skip_state=("mem",),
    )

    for width in (1, 7, 8, 9, 64, 512):
        for stored_value in (0, 1, 0xAB, 0xFF):
            select_index = 3
            value_label = "payload"
            store_label = "version"
            operations = [
                {"op": "node", "key": value_label, "ctx": "c", "kind": "bv", "value": f"0x{stored_value:x}", "size": width},
                {"op": "node", "key": "try_store", "ctx": "c", "kind": "store", "array": "a", "index": select_index, "expr": value_label},
            ]
            yield workload(
                f"stored-byte-width-{width}-value-{stored_value:x}",
                8,
                addresses=(("base", select_index, "a"),),
                operations=operations + ([{"op": "node_state", "node": "try_store", "render": True}]
                                         if width == 8 else []),
                skip_state=() if width == 8 else ("try_store",),
            )

    for index_width, value in ((8, 0), (8, 1), (8, 0xFF), (8, 0x100), (512, (1 << 64) + 5)):
        operations = [
            {"op": "node", "key": "index_value", "ctx": "c", "kind": "bv", "value": f"0x{value:x}", "size": index_width},
            {"op": "node", "key": "selected", "ctx": "c", "kind": "select", "array": "a", "index_node": "index_value"},
            {"op": "node", "key": "byte", "ctx": "c", "kind": "bv", "value": "0xfe", "size": 8},
            {"op": "node", "key": "updated", "ctx": "c", "kind": "store", "array": "a", "index_node": "index_value", "expr": "byte"},
            {"op": "array_select_direct", "node": "updated", "value": f"0x{value:x}"},
            {"op": "node_state", "node": "selected", "render": True},
            {"op": "node_index_size", "node": "updated"},
        ]
        yield workload(f"symbolic-index-width-{index_width}-value-{value:x}", index_width,
                       operations=operations, skip_state=("selected", "updated"))

    for width, payload in ((1, 0), (7, 0x23), (8, 0xFE), (9, 0x17F), (512, (1 << 300) | 0xAA)):
        yield workload(
            f"store-validation-width-{width}",
            8,
            operations=[
                {"op": "node", "key": "index", "ctx": "c", "kind": "bv", "value": "0x2", "size": 8},
                {"op": "node", "key": "payload", "ctx": "c", "kind": "bv", "value": f"0x{payload:x}", "size": width},
                {"op": "node", "key": "store", "ctx": "c", "kind": "store", "array": "a", "index_node": "index", "expr": "payload"},
            ],
            skip_state=() if width == 8 else ("store",),
        )

    bad_fixtures = (
        ("index-size-mismatch", 8, [{"op": "node", "key": "index", "ctx": "c", "kind": "bv", "value": "0x0", "size": 7}, {"op": "node", "key": "select", "ctx": "c", "kind": "select", "array": "a", "index_node": "index"}]),
        ("select-non-array", 8, [{"op": "node", "key": "scalar", "ctx": "c", "kind": "bv", "value": "0x0", "size": 8}, {"op": "node", "key": "index", "ctx": "c", "kind": "bv", "value": "0x0", "size": 8}, {"op": "node", "key": "select", "ctx": "c", "kind": "select", "array": "scalar", "index_node": "index"}]),
        ("store-non-array", 8, [{"op": "node", "key": "scalar", "ctx": "c", "kind": "bv", "value": "0x0", "size": 8}, {"op": "node", "key": "index", "ctx": "c", "kind": "bv", "value": "0x0", "size": 8}, {"op": "node", "key": "value", "ctx": "c", "kind": "bv", "value": "0x1", "size": 8}, {"op": "node", "key": "store", "ctx": "c", "kind": "store", "array": "scalar", "index_node": "index", "expr": "value"}]),
        ("store-index-mismatch", 8, [{"op": "node", "key": "index", "ctx": "c", "kind": "bv", "value": "0x0", "size": 7}, {"op": "node", "key": "value", "ctx": "c", "kind": "bv", "value": "0x1", "size": 8}, {"op": "node", "key": "store", "ctx": "c", "kind": "store", "array": "a", "index_node": "index", "expr": "value"}]),
    )
    for name, width, operations in bad_fixtures:
        yield workload(f"validation-{name}", width, operations=operations,
                       skip_state=("select", "store"))

    yield workload(
        "index-size-helper-rejects-scalar",
        8,
        operations=[
            {"op": "node", "key": "scalar", "ctx": "c", "kind": "bv", "value": "0x0", "size": 8},
            {"op": "node_index_size", "node": "scalar"},
            {"op": "node_index_size", "node": "a"},
        ],
    )

    for representation in range(3):
        yield workload(
            f"sparse-store-overwrite-zero-r{representation}",
            16,
            addresses=(("base-zero", 0, "a"), ("base-one", 1, "a"), ("base-high", 0x10000, "a")),
            operations=[
                {"op": "node", "key": f"v{number}", "ctx": "c", "kind": "bv", "value": f"0x{value:x}", "size": 8}
                for number, value in enumerate((0x12, 0x34, 0x56, 0, 0xFE))
            ] + [
                {"op": "node", "key": f"s{number}", "ctx": "c", "kind": "store",
                 "array": "a" if number == 0 else f"s{number - 1}", "index": index, "expr": f"v{number}"}
                for number, index in enumerate((0, 1, 0x10000, 0, 1))
            ] + [
                {"op": "node", "key": f"r{number}", "ctx": "c", "kind": "select",
                 "array": f"s{number}", "index": index}
                for number, index in enumerate((0, 1, 0x10000, 1, 0))
            ] + [
                {"op": "node_state", "node": f"r{number}", "render": True} for number in range(5)
            ],
            representations=(representation,),
        )

    for optimized, folded in ((False, False), (False, True), (True, False), (True, True)):
        yield workload(
            f"array-select-store-modes-{int(optimized)}-{int(folded)}",
            8,
            operations=[
                {"op": "mode", "ctx": "c", "id": 1, "enabled": optimized},
                {"op": "mode", "ctx": "c", "id": 3, "enabled": folded},
                {"op": "node", "key": "value", "ctx": "c", "kind": "bv", "value": "0x61", "size": 8},
                {"op": "node", "key": "store", "ctx": "c", "kind": "store", "array": "a", "index": 6, "expr": "value"},
                {"op": "node", "key": "select1", "ctx": "c", "kind": "select", "array": "store", "index": 6},
                {"op": "node_state", "node": "a", "render": True},
                {"op": "node_state", "node": "store", "render": True},
                {"op": "node_state", "node": "select1", "render": True},
            ],
        )

    yield workload(
        "array-index-mutation-keeps-private-width",
        8,
        operations=[
            {"op": "node", "key": "new_metadata", "ctx": "c", "kind": "integer", "value": "0x10"},
            {"op": "set_child", "node": "a", "index": 0, "child": "new_metadata"},
            {"op": "node_index_size", "node": "a"},
            {"op": "node_state", "node": "a", "render": True},
            {"op": "node", "key": "value", "ctx": "c", "kind": "bv", "value": "0x31", "size": 8},
            {"op": "node", "key": "store", "ctx": "c", "kind": "store", "array": "a", "index": 6, "expr": "value"},
        ],
    )

    yield workload(
        "direct-array-write-does-not-refresh-cached-select-or-store-copy",
        8,
        operations=[
            {"op": "node", "key": "old_select", "ctx": "c", "kind": "select", "array": "a", "index": 1},
            {"op": "node", "key": "base_byte", "ctx": "c", "kind": "bv", "value": "0x41", "size": 8},
            {"op": "node", "key": "saved", "ctx": "c", "kind": "store", "array": "a", "index": 1, "expr": "base_byte"},
            {"op": "array_store_direct", "node": "a", "address": 1, "value": 0x92},
            {"op": "array_select_direct", "node": "a", "value": "0x1"},
            {"op": "array_select_direct", "node": "saved", "value": "0x1"},
            {"op": "node_state", "node": "old_select", "render": True},
            {"op": "node", "key": "new_select", "ctx": "c", "kind": "select", "array": "a", "index": 1},
            {"op": "node_state", "node": "new_select", "render": True},
            {"op": "init", "node": "old_select", "parents": False},
            {"op": "node_state", "node": "old_select", "render": True},
            {"op": "node_state", "node": "saved", "render": True},
        ],
    )

    for initial_index in (0x33, 0x22):
        yield workload(
            f"array-partial-error-recovery-{initial_index:x}",
            8,
            operations=[
                {"op": "node", "key": "index", "ctx": "c", "kind": "bv", "value": f"0x{initial_index:x}", "size": 8},
                {"op": "node", "key": "value", "ctx": "c", "kind": "bv", "value": "0xa8", "size": 8},
                {"op": "node", "key": "other_index", "ctx": "c", "kind": "bv", "value": "0x01", "size": 7},
                {"op": "node", "key": "other_value", "ctx": "c", "kind": "bv", "value": "0x19", "size": 8},
                {"op": "node", "key": "store", "ctx": "c", "kind": "store", "array": "a", "index_node": "index", "expr": "value"},
                {"op": "node", "key": "selected", "ctx": "c", "kind": "select", "array": "store", "index_node": "index"},
                {"op": "node_state", "node": "store", "render": False},
                {"op": "set_child", "node": "store", "index": 0, "child": "other_value"},
                {"op": "node_state", "node": "store", "render": False},
                {"op": "set_child", "node": "store", "index": 0, "child": "a"},
                {"op": "node_state", "node": "store", "render": False},
                {"op": "set_child", "node": "store", "index": 1, "child": "other_index"},
                {"op": "node_state", "node": "store", "render": False},
                {"op": "node_state", "node": "selected", "render": False},
                {"op": "set_child", "node": "store", "index": 1, "child": "index"},
                {"op": "node_state", "node": "store", "render": True},
                {"op": "node_state", "node": "selected", "render": True},
                {"op": "node", "key": "store2", "ctx": "c", "kind": "store", "array": "store", "index_node": "index", "expr": "other_value"},
                {"op": "node", "key": "readback", "ctx": "c", "kind": "select", "array": "store2", "index_node": "index"},
                {"op": "node_state", "node": "store2", "render": True},
                {"op": "node_state", "node": "readback", "render": True},
                {"op": "node_state", "node": "selected", "render": True},
            ],
            skip_state=("store",),
        )

    for invalid_count in (0, 1):
        yield workload(
            f"select-mutation-arity-{invalid_count}",
            8,
            operations=[
                {"op": "node", "key": "select", "ctx": "c", "kind": "select", "array": "a", "index": 0},
                {"op": "node_state", "node": "select", "render": True},
                {"op": "resize_children", "node": "select", "count": invalid_count},
                {"op": "init", "node": "select", "parents": False},
                {"op": "node_state", "node": "select", "render": False},
            ],
            skip_state=("select",),
        )

    for invalid_count in (0, 1, 2):
        yield workload(
            f"store-mutation-arity-{invalid_count}",
            8,
            operations=[
                {"op": "node", "key": "value", "ctx": "c", "kind": "bv", "value": "0xa8", "size": 8},
                {"op": "node", "key": "store", "ctx": "c", "kind": "store", "array": "a", "index": 0, "expr": "value"},
                {"op": "node_state", "node": "store", "render": True},
                {"op": "resize_children", "node": "store", "count": invalid_count},
                {"op": "init", "node": "store", "parents": False},
                {"op": "node_state", "node": "store", "render": False},
            ],
            skip_state=("store",),
        )

    yield workload(
        "select-extra-child-error",
        8,
        operations=[
            {"op": "node", "key": "select", "ctx": "c", "kind": "select", "array": "a", "index": 0},
            {"op": "add_child", "node": "select", "child": "a"},
            {"op": "init", "node": "select", "parents": False},
            {"op": "node_state", "node": "select", "render": False},
        ],
        skip_state=("select",),
    )
    yield workload(
        "store-extra-child-error",
        8,
        operations=[
            {"op": "node", "key": "value", "ctx": "c", "kind": "bv", "value": "0xa8", "size": 8},
            {"op": "node", "key": "store", "ctx": "c", "kind": "store", "array": "a", "index": 0, "expr": "value"},
            {"op": "add_child", "node": "store", "child": "a"},
            {"op": "init", "node": "store", "parents": False},
            {"op": "node_state", "node": "store", "render": False},
        ],
        skip_state=("store",),
    )

    yield workload(
        "array-declaration",
        8,
        operations=[
            {"op": "node", "key": "declared", "ctx": "c", "kind": "declare", "node": "a"},
            {"op": "node_state", "node": "declared", "render": True},
            {"op": "search", "node": "a", "type": 257},
            {"op": "extract", "node": "a", "unroll": False, "reverse": False},
        ],
        representations=(0, 1, 2),
    )
    yield workload(
        "declare-rejects-store-node",
        8,
        operations=[
            {"op": "node", "key": "stored", "ctx": "c", "kind": "bv", "value": "0x5a", "size": 8},
            {"op": "node", "key": "write", "ctx": "c", "kind": "store", "array": "a", "index": 1, "expr": "stored"},
            {"op": "node", "key": "declared_store", "ctx": "c", "kind": "declare", "node": "write"},
        ],
        skip_state=("write", "declared_store"),
    )
    yield workload(
        "declare-rejects-array-reference",
        8,
        operations=[
            {"op": "expression", "key": "expression", "type": 0, "id": 1, "comment": "", "node": "a"},
            {"op": "node", "key": "reference", "ctx": "c", "kind": "reference", "expr": "expression"},
            {"op": "node", "key": "declared_reference", "ctx": "c", "kind": "declare", "node": "reference"},
        ],
        skip_state=("reference", "declared_reference"),
    )

    yield workload(
        "array-references-and-index-dispatch",
        16,
        operations=[
            {"op": "expression", "key": "e", "type": 0, "id": 1, "comment": "array", "node": "a"},
            {"op": "node", "key": "ref", "ctx": "c", "kind": "reference", "expr": "e"},
            {"op": "node", "key": "byte", "ctx": "c", "kind": "bv", "value": "0xdc", "size": 8},
            {"op": "node", "key": "written", "ctx": "c", "kind": "store", "array": "ref", "index": 7, "expr": "byte"},
            {"op": "node", "key": "selected", "ctx": "c", "kind": "select", "array": "ref", "index": 7},
            {"op": "node_index_size", "node": "ref"},
            {"op": "node_state", "node": "ref", "render": True},
            {"op": "node_state", "node": "written", "render": True},
            {"op": "node_state", "node": "selected", "render": True},
            {"op": "array_select_direct", "node": "ref", "value": "0x7"},
            {"op": "search", "node": "written", "type": 257},
            {"op": "search", "node": "written", "type": 269},
            {"op": "search", "node": "selected", "type": 257},
            {"op": "search", "node": "selected", "type": 263},
            {"op": "search", "node": "selected", "type": 269},
            {"op": "extract", "node": "selected", "unroll": False, "reverse": False},
        ],
    )

