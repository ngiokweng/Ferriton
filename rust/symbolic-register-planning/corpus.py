"""Deterministic SymbolicEngine register workloads against the pinned native seam."""


def op(action, **fields):
    return {"op": action, **fields}


def session(architecture, operations):
    return [op("context", key="c"),
            op("engine", key="e", ctx="c", arch=architecture), *operations]


def case(name, architecture, operations):
    return {"name": name, "architecture": architecture,
            "ops": session(architecture, operations)}


def workloads():
    yield case("aarch64-default-parent-and-immutable-registers", "aarch64", [
        op("engine_register_state", engine="e", name=name)
        for name in ("x0", "w0", "sp", "wsp", "pc", "xzr", "wzr")
    ] + [op("engine_register_ast", engine="e", name=name)
         for name in ("x0", "w0", "sp", "pc", "xzr", "wzr")] + [
        op("engine_register_symbolized", engine="e", name="xzr"),
        op("engine_registers", engine="e")])

    yield case("aarch64-subregister-symbolize-concretize", "aarch64", [
        op("engine_register_set_concrete", engine="e", name="x0", value="0x1122334455667788"),
        op("engine_register_state", engine="e", name="w0"),
        op("engine_symbolize_register", engine="e", name="w0", alias="entry"),
        op("engine_register_state", engine="e", name="x0"),
        op("engine_register_state", engine="e", name="w0"),
        op("engine_register_ast", engine="e", name="x0"),
        op("engine_register_symbolized", engine="e", name="w0"),
        op("engine_registers", engine="e"),
        op("engine_register_concretize", engine="e", name="w0"),
        op("engine_registers", engine="e"),
        op("engine_register_ast", engine="e", name="x0")])

    yield case("aarch64-vector-register-projection", "aarch64", [
        op("engine_register_set_concrete", engine="e", name="q0",
           value="0x112233445566778899aabbccddeeff00"),
        op("engine_register_state", engine="e", name="v0"),
        op("engine_symbolize_register", engine="e", name="v0", alias="vector"),
        op("engine_register_state", engine="e", name="q0"),
        op("engine_register_ast", engine="e", name="v0"),
        op("engine_registers", engine="e"),
        op("engine_registers_concretize_all", engine="e"),
        op("engine_registers", engine="e")])

    yield case("aarch64-assignment-validation-order", "aarch64", [
        op("node", key="n32", ctx="c", kind="bv", value="0x1234", size=32),
        op("node", key="n64", ctx="c", kind="bv", value="0x1122334455667788", size=64),
        op("engine_new_expression", engine="e", node="n32", key="short", type=2, comment="short"),
        op("engine_new_expression", engine="e", node="n64", key="full", type=2, comment="full"),
        op("engine_assign_register", engine="e", expr="short", name="x0"),
        op("engine_registers", engine="e"),
        op("engine_assign_register", engine="e", expr="full", name="w0"),
        op("engine_assign_register", engine="e", expr="full", name="x0"),
        op("engine_register_state", engine="e", name="x0"),
        op("engine_register_ast", engine="e", name="w0"),
        op("engine_register_symbolized", engine="e", name="x0"),
        op("engine_registers", engine="e"),
        op("engine_register_set_concrete", engine="e", name="x0", value="0x7"),
        op("engine_register_state", engine="e", name="x0"),
        op("engine_register_concretize", engine="e", name="x0"),
        op("engine_registers", engine="e")])

    yield case("aarch64-immutable-and-invalid-register-errors", "aarch64", [
        op("engine_symbolize_register", engine="e", name="xzr", alias="zero"),
        op("engine_symbolize_register", engine="e", name="wzr", alias="zero32"),
        op("engine_registers", engine="e"),
        op("engine_symbolize_register", engine="e", name="x1", alias="valid"),
        op("engine_register_state", engine="e", name="x1"),
        op("engine_register_symbolized", engine="e", name="not_a_register"),
        op("engine_register_state", engine="e", name="not_a_register")])

    yield case("arm32-register-state-and-concretization", "arm32", [
        op("engine_register_state", engine="e", name="r0"),
        op("engine_register_state", engine="e", name="sp"),
        op("engine_register_state", engine="e", name="pc"),
        op("engine_register_set_concrete", engine="e", name="r0", value="0x12345678"),
        op("engine_symbolize_register", engine="e", name="r0", alias="input"),
        op("engine_register_state", engine="e", name="r0"),
        op("engine_register_ast", engine="e", name="r0"),
        op("engine_registers", engine="e"),
        op("engine_registers_concretize_all", engine="e"),
        op("engine_registers", engine="e")])
