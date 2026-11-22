"""Extend the pinned SymbolicEngine observer with register-state operations."""
import importlib.util
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
BASE_GENERATOR = HERE.parent / "symbolic-registry-planning/generate_native.py"


def generated_source():
    spec = importlib.util.spec_from_file_location("_register_registry_base", BASE_GENERATOR)
    base = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = base
    spec.loader.exec_module(base)
    source = base.generated_source()

    anchor = "  std::map<std::string, RegistryEngine> engines;"
    assert source.count(anchor) == 1
    source = source.replace(anchor, anchor +
        "\n  std::map<std::string, arch::Architecture*> engine_architectures;")

    anchor = "  PyObject* variable_state(const SharedSymbolicVariable& variable) {"
    helper = r'''  arch::Architecture& engine_architecture(PyObject* op) {
    auto* result = get(engine_architectures, op, "engine");
    if (!result) throw TransportError("engine has no architecture");
    return *result;
  }

  const arch::Register& register_operand(PyObject* op) {
    auto& native = engine_architecture(op);
    if (has(op, "name")) return native.getRegister(text(op, "name"));
    return native.getRegister(static_cast<arch::register_e>(small(op, "id")));
  }

  PyObject* register_state(PyObject* op) {
    const auto& reg = register_operand(op);
    auto& symbolic = engine(op);
    Object result(PyDict_New());
    put(result.get(), "id", PyLong_FromUnsignedLong(reg.getId()));
    put(result.get(), "parent", PyLong_FromUnsignedLong(reg.getParent()));
    put(result.get(), "name", string(reg.getName()));
    put(result.get(), "bits", PyLong_FromUnsignedLong(reg.getBitSize()));
    put(result.get(), "size", PyLong_FromUnsignedLong(reg.getSize()));
    put(result.get(), "low", PyLong_FromUnsignedLong(reg.getLow()));
    put(result.get(), "high", PyLong_FromUnsignedLong(reg.getHigh()));
    put(result.get(), "mutable", PyBool_FromLong(reg.isMutable()));
    put(result.get(), "concrete", hex(engine_architecture(op).getConcreteRegisterValue(reg)));
    const auto& expr = symbolic.getSymbolicRegister(reg);
    if (expr) {
      put(result.get(), "expression_id", PyLong_FromSize_t(expr->getId()));
      put(result.get(), "symbolized", PyBool_FromLong(expr->isSymbolized()));
      put(result.get(), "expression", expression(expr));
    }
    else {
      put(result.get(), "expression_id", Py_NewRef(Py_None));
      put(result.get(), "symbolized", PyBool_FromLong(0));
      put(result.get(), "expression", Py_NewRef(Py_None));
    }
    return result.release();
  }

'''
    assert source.count(anchor) == 1
    source = source.replace(anchor, helper + anchor)

    anchor = ('      auto object = std::make_unique<SymbolicEngine>(native, mode, get(contexts, op, "ctx"));\n'
              '      engines[text(op, "key")] = {mode, std::move(object)};')
    assert source.count(anchor) == 1
    source = source.replace(anchor, anchor +
        '\n      engine_architectures[text(op, "key")] = native;')
    anchor = ('      auto object = std::make_unique<SymbolicEngine>(engine(op));\n'
              '      engines[text(op, "key")] = {mode, std::move(object)};')
    assert source.count(anchor) == 1
    source = source.replace(anchor, anchor +
        '\n      engine_architectures[text(op, "key")] = engine_architectures[text(op, "engine")];')

    anchor = '      get(engines, op, "engine").settings = source.settings;'
    assert source.count(anchor) == 1
    source = source.replace(anchor, anchor +
        '\n      engine_architectures[text(op,"engine")] = engine_architectures[text(op,"source")];')
    anchor = '    else if (action == "engine_drop")\n      engines.erase(text(op, "key"));'
    assert source.count(anchor) == 1
    source = source.replace(anchor,
        '    else if (action == "engine_drop") {\n'
        '      engines.erase(text(op, "key"));\n'
        '      engine_architectures.erase(text(op, "key"));\n'
        '    }')

    anchor = '    else throw TransportError("unknown symbolic registry operation");'
    actions = r'''    else if (action == "engine_register_state")
      return register_state(op);
    else if (action == "engine_register_ast") {
      auto root = engine(op).getRegisterAst(register_operand(op));
      return node(root, true);
    }
    else if (action == "engine_registers") {
      const auto values = engine(op).getSymbolicRegisters();
      return registry_ids(values);
    }
    else if (action == "engine_register_symbolized")
      return PyBool_FromLong(engine(op).isRegisterSymbolized(register_operand(op)));
    else if (action == "engine_register_concretize")
      engine(op).concretizeRegister(register_operand(op));
    else if (action == "engine_registers_concretize_all")
      engine(op).concretizeAllRegister();
    else if (action == "engine_symbolize_register") {
      auto value = engine(op).symbolizeRegister(register_operand(op), text(op, "alias"));
      if (has(op, "key")) vars[text(op, "key")] = value;
      return variable_state(value);
    }
    else if (action == "engine_assign_register")
      engine(op).assignSymbolicExpressionToRegister(get(expressions, op, "expr"), register_operand(op));
    else if (action == "engine_remove_expression")
      engine(op).removeSymbolicExpression(get(expressions, op, "expr"));
    else if (action == "engine_register_set_concrete")
      engine_architecture(op).setConcreteRegisterValue(register_operand(op), big(op, "value"));
    else if (action == "engine_register_get_concrete")
      return hex(engine_architecture(op).getConcreteRegisterValue(register_operand(op)));
'''
    assert source.count(anchor) == 1
    source = source.replace(anchor, actions + anchor)
    return source.replace("_symbolic_registry_oracle", "_symbolic_register_oracle")


if __name__ == "__main__":
    Path(sys.argv[1]).write_text(generated_source(), encoding="utf-8")
