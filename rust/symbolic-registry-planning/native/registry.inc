  // Keep borrowed architectures alive through engine copies and assignment.
  std::vector<std::unique_ptr<arch::Architecture>> architectures;
  struct RegistryEngine {
    modes::SharedModes settings;
    std::unique_ptr<SymbolicEngine> object;
  };
  std::map<std::string, RegistryEngine> engines;
  std::map<std::string, std::map<usize, SharedSymbolicVariable>> variable_snapshots;
  std::map<std::string, std::unordered_map<usize, SharedSymbolicExpression>> expression_snapshots;

  SymbolicEngine& engine(PyObject* op) {
    return *get(engines, op, "engine").object;
  }

  PyObject* variable_state(const SharedSymbolicVariable& variable) {
    Object result(PyDict_New());
    put(result.get(), "id", PyLong_FromSize_t(variable->getId()));
    put(result.get(), "kind", PyLong_FromUnsignedLong(variable->getType()));
    put(result.get(), "origin", PyLong_FromUnsignedLongLong(variable->getOrigin()));
    put(result.get(), "size", PyLong_FromUnsignedLong(variable->getSize()));
    put(result.get(), "name", string(variable->getName()));
    put(result.get(), "alias", string(variable->getAlias()));
    put(result.get(), "comment", string(variable->getComment()));
    put(result.get(), "text", printed(variable));
    return result.release();
  }

  template<class Collection>
  PyObject* registry_ids(const Collection& values, bool ordered = false) {
    std::vector<usize> ids;
    for (const auto& entry : values) ids.push_back(entry.first);
    if (!ordered) std::sort(ids.begin(), ids.end());
    Object result(PyList_New(0));
    for (auto id : ids) append(result.get(), PyLong_FromSize_t(id));
    return result.release();
  }

  PyObject* execute_registry(PyObject* op, const std::string& action) {
    if (action == "engine") {
      const auto architecture = text(op, "arch");
      arch::Architecture* native = nullptr;
      if (architecture != "null") {
        auto owner = std::make_unique<arch::Architecture>();
        if (architecture == "arm32") owner->setArchitecture(arch::ARCH_ARM32);
        else if (architecture == "aarch64") owner->setArchitecture(arch::ARCH_AARCH64);
        else throw TransportError("invalid architecture");
        native = owner.get();
        architectures.push_back(std::move(owner));
      }
      auto mode = get(settings, op, "ctx");
      auto object = std::make_unique<SymbolicEngine>(native, mode, get(contexts, op, "ctx"));
      engines[text(op, "key")] = {mode, std::move(object)};
    }
    else if (action == "engine_copy") {
      auto mode = get(engines, op, "engine").settings;
      auto object = std::make_unique<SymbolicEngine>(engine(op));
      engines[text(op, "key")] = {mode, std::move(object)};
    }
    else if (action == "engine_assign") {
      auto& source = get(engines, op, "source");
      engine(op) = *source.object;
      get(engines, op, "engine").settings = source.settings;
    }
    else if (action == "engine_drop")
      engines.erase(text(op, "key"));
    else if (action == "engine_new_variable") {
      const auto kind = small(op, "kind");
      if (kind > UNDEFINED_VARIABLE) throw TransportError("invalid variable kind");
      vars[text(op, "key")] = engine(op).newSymbolicVariable(
          static_cast<variable_e>(kind), number(op, "origin"), small(op, "size"), text(op, "alias"));
    }
    else if (action == "engine_get_variable") {
      const auto value = has(op, "name") ? engine(op).getSymbolicVariable(text(op, "name"))
                                         : engine(op).getSymbolicVariable(number(op, "id"));
      if (has(op, "key")) vars[text(op, "key")] = value;
      return variable_state(value);
    }
    else if (action == "engine_variable_state")
      return variable_state(get(vars, op, "var"));
    else if (action == "engine_same_variable")
      return PyBool_FromLong(get(vars, op, "var") == get(vars, op, "other"));
    else if (action == "engine_variables") {
      auto values = engine(op).getSymbolicVariables();
      Object ids(registry_ids(values, true));
      if (has(op, "key")) variable_snapshots[text(op, "key")] = std::move(values);
      return ids.release();
    }
    else if (action == "engine_concrete_get") {
      const auto value = get(vars, op, "var");
      if (value->getType() != UNDEFINED_VARIABLE) throw TransportError("concrete synchronization outside domain");
      return hex(engine(op).getConcreteVariableValue(value));
    }
    else if (action == "engine_concrete_set") {
      const auto value = get(vars, op, "var");
      if (value->getType() != UNDEFINED_VARIABLE) throw TransportError("concrete synchronization outside domain");
      engine(op).setConcreteVariableValue(value, big(op, "value"));
    }
    else if (action == "engine_new_expression") {
      const auto kind = small(op, "type");
      if (kind > VOLATILE_EXPRESSION) throw TransportError("invalid expression type");
      auto& owner = engine(op);
      auto root = optional_node(op, "node");
      if (get(engines, op, "engine").settings->isModeEnabled(modes::AST_OPTIMIZATIONS)) {
        if (!root) throw TransportError("null root outside AST optimization domain");
        auto child = root;
        size_t depth = 0;
        while (child->getType() == ZX_NODE || child->getType() == SX_NODE) {
          if (++depth > 256 || child->getChildren().size() < 2 || !child->getChildren()[1])
            throw TransportError("invalid AST optimization input");
          child = child->getChildren()[1];
        }
      }
      expressions[text(op, "key")] = owner.newSymbolicExpression(
          root, static_cast<expression_e>(kind), text(op, "comment"));
    }
    else if (action == "engine_remove_volatile") {
      const auto value = get(expressions, op, "expr");
      if (value->getType() != VOLATILE_EXPRESSION) throw TransportError("concretization outside domain");
      engine(op).removeSymbolicExpression(value);
    }
    else if (action == "engine_get_expression") {
      const auto value = engine(op).getSymbolicExpression(number(op, "id"));
      if (has(op, "key")) expressions[text(op, "key")] = value;
      return expression(value);
    }
    else if (action == "engine_same_expression")
      return PyBool_FromLong(get(expressions, op, "expr") == get(expressions, op, "other"));
    else if (action == "engine_hold_root")
      nodes[text(op, "key")] = get(expressions, op, "expr")->getAst();
    else if (action == "engine_expression_exists")
      return PyBool_FromLong(engine(op).isSymbolicExpressionExists(number(op, "id")));
    else if (action == "engine_expressions" || action == "engine_slice") {
      auto values = action == "engine_expressions" ? engine(op).getSymbolicExpressions()
          : engine(op).sliceExpressions(field(op, "expr") == Py_None ? nullptr : get(expressions, op, "expr"));
      Object ids(registry_ids(values));
      if (has(op, "key")) expression_snapshots[text(op, "key")] = std::move(values);
      return ids.release();
    }
    else if (action == "engine_tainted") {
      auto values = engine(op).getTaintedSymbolicExpressions();
      std::vector<usize> ids;
      for (const auto& value : values) ids.push_back(value->getId());
      if (!has(op, "raw_order") || !flag(op, "raw_order")) std::sort(ids.begin(), ids.end());
      Object result(PyList_New(0));
      for (auto id : ids) append(result.get(), PyLong_FromSize_t(id));
      return result.release();
    }
    else if (action == "engine_drop_snapshot") {
      const auto key = text(op, "key");
      variable_snapshots.erase(key);
      expression_snapshots.erase(key);
    }
    else if (action == "engine_symbolize")
      vars[text(op, "key")] = engine(op).symbolizeExpression(
          number(op, "id"), small(op, "size"), text(op, "alias"));
    else if (action == "engine_path_push")
      engine(op).pushPathConstraint(get(nodes, op, "node"), text(op, "comment"));
    else if (action == "engine_path_pop")
      engine(op).popPathConstraint();
    else if (action == "engine_path_state")
      return manager_state(engine(op), false);
    else throw TransportError("unknown symbolic registry operation");
    Py_RETURN_NONE;
  }
