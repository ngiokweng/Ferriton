  arch::OperandWrapper make_operand(PyObject* op) {
    auto kind=text(op,"kind");
    if(kind=="immediate") return arch::OperandWrapper(make_imm(field(op,"value")));
    if(kind=="register") return arch::OperandWrapper(make_reg(field(op,"value")));
    if(kind=="memory") return arch::OperandWrapper(get(memories,op,"memory"));
    throw TransportError("invalid operand kind");
  }
  PyObject* operand_state(const arch::OperandWrapper& value) {
    Object out(PyDict_New());
    put(out.get(),"type",PyLong_FromUnsignedLong(value.getType()));
    put(out.get(),"size",PyLong_FromUnsignedLong(value.getSize()));
    put(out.get(),"bits",PyLong_FromUnsignedLong(value.getBitSize()));
    put(out.get(),"high",PyLong_FromUnsignedLong(value.getHigh()));
    put(out.get(),"low",PyLong_FromUnsignedLong(value.getLow()));
    put(out.get(),"text",printed(value));
    put(out.get(),"immediate",imm(value.getConstImmediate()));
    put(out.get(),"register",reg(value.getConstRegister()));
    put(out.get(),"memory",memory(value.getConstMemory()));
    return out.release();
  }
  template<class T, class Observer>
  PyObject* effect_state(const T& values, Observer observe) {
    // Native primary-key order is retained. Within equivalent primary keys,
    // expose membership by sorted labelled handle, not allocator pointer order.
    Object result(PyList_New(0));
    auto begin=values.begin();
    while(begin!=values.end()) {
      auto end=begin;
      std::map<std::string,Object> group;
      while(end!=values.end() && !(begin->first<end->first) && !(end->first<begin->first)) {
        Object row(PyDict_New()), labels(label(end->second));
        put(row.get(),"value",observe(end->first));
        put(row.get(),"node",node(end->second,false));
        put(row.get(),"labels",label(end->second));
        Object repr(PyObject_Repr(labels.get()));
        if(!repr) throw TransportError("invalid labels");
        auto key=std::string(PyUnicode_AsUTF8(repr.get()));
        if(!group.emplace(key,std::move(row)).second) throw TransportError("unlabelled tied nodes outside observation domain");
        ++end;
      }
      for(auto& row:group) append(result.get(),row.second.release());
      begin=end;
    }
    return result.release();
  }
  PyObject* instruction_state(arch::Instruction& value) {
    Object out(PyDict_New()), opcode(PyList_New(0)), ops(PyList_New(0)), exprs(PyList_New(0)), undefined(PyList_New(0));
    put(out.get(),"address",hex(value.getAddress()));
    put(out.get(),"next_address",hex(value.getNextAddress()));
    put(out.get(),"thread_id",PyLong_FromUnsignedLong(value.getThreadId()));
    put(out.get(),"architecture",PyLong_FromUnsignedLong(value.getArchitecture()));
    put(out.get(),"type",PyLong_FromUnsignedLong(value.getType()));
    put(out.get(),"prefix",PyLong_FromUnsignedLong(value.getPrefix()));
    put(out.get(),"condition",PyLong_FromUnsignedLong(value.getCodeCondition()));
    put(out.get(),"size",PyLong_FromUnsignedLong(value.getSize()));
    // Always inspect the allocated buffer, never read arbitrary getSize bytes.
    for(unsigned i=0;i<16;++i) append(opcode.get(),PyLong_FromUnsignedLong(value.getOpcode()[i]));
    put(out.get(),"opcode_buffer",opcode.release());
    put(out.get(),"disassembly",string(value.getDisassembly()));
    put(out.get(),"text",printed(value));
    put(out.get(),"branch",PyBool_FromLong(value.isBranch()));
    put(out.get(),"control_flow",PyBool_FromLong(value.isControlFlow()));
    put(out.get(),"condition_taken",PyBool_FromLong(value.isConditionTaken()));
    put(out.get(),"tainted",PyBool_FromLong(value.isTainted()));
    put(out.get(),"symbolized",PyBool_FromLong(value.isSymbolized()));
    put(out.get(),"memory_read",PyBool_FromLong(value.isMemoryRead()));
    put(out.get(),"memory_write",PyBool_FromLong(value.isMemoryWrite()));
    put(out.get(),"prefixed",PyBool_FromLong(value.isPrefixed()));
    put(out.get(),"write_back",PyBool_FromLong(value.isWriteBack()));
    put(out.get(),"update_flag",PyBool_FromLong(value.isUpdateFlag()));
    put(out.get(),"thumb",PyBool_FromLong(value.isThumb()));
    for(const auto& op:value.operands) append(ops.get(),operand_state(op));
    put(out.get(),"operands",ops.release());
    for(const auto& expr:value.symbolicExpressions) {
      Object row(PyDict_New()), labels(PyList_New(0));
      for(const auto& named:expressions) if(named.second==expr) append(labels.get(),string(named.first));
      put(row.get(),"labels",labels.release()); put(row.get(),"value",expression(expr)); append(exprs.get(),row.release());
    }
    put(out.get(),"expressions",exprs.release());
    for(const auto& r:value.getUndefinedRegisters()) append(undefined.get(),reg(r));
    put(out.get(),"undefined",undefined.release());
    put(out.get(),"loads",effect_state(value.getLoadAccess(),[&](const arch::MemoryAccess& m){return memory(m);}));
    put(out.get(),"stores",effect_state(value.getStoreAccess(),[&](const arch::MemoryAccess& m){return memory(m);}));
    put(out.get(),"reads",effect_state(value.getReadRegisters(),[](const arch::Register& r){return reg(r);}));
    put(out.get(),"writes",effect_state(value.getWrittenRegisters(),[](const arch::Register& r){return reg(r);}));
    put(out.get(),"immediates",effect_state(value.getReadImmediates(),[](const arch::Immediate& i){return imm(i);}));
    return out.release();
  }
  std::vector<uint8_t> opcode_bytes(PyObject* op) {
    auto list=field(op,"value");
    if(!PyList_Check(list)||PyList_Size(list)>17) throw TransportError("invalid opcode transport");
    std::vector<uint8_t> result;
    for(Py_ssize_t i=0;i<PyList_Size(list);++i) {
      auto p=PyList_GetItem(list,i);
      if(!PyLong_Check(p)||PyBool_Check(p)) throw TransportError("invalid byte");
      auto n=PyLong_AsLong(p); if(PyErr_Occurred()||n<0||n>255) {PyErr_Clear();throw TransportError("invalid byte");}
      result.push_back(static_cast<uint8_t>(n));
    }
    return result;
  }
// INSTRUCTION_ACTIONS
    else if(action=="instruction") {
      auto value=std::make_shared<arch::Instruction>();
      if(has(op,"value")) {
        auto bytes=opcode_bytes(op); uint8_t empty=0; auto data=bytes.empty()?&empty:bytes.data();
        if(has(op,"address")) value=std::make_shared<arch::Instruction>(number(op,"address"),data,static_cast<uint32_t>(bytes.size()));
        else value=std::make_shared<arch::Instruction>(data,static_cast<uint32_t>(bytes.size()));
      }
      else if(has(op,"address")) value->setAddress(number(op,"address"));
      instructions[text(op,"key")]=value;
    }
    else if(action=="instruction_state") return instruction_state(*get(instructions,op,"instruction"));
    else if(action=="instruction_copy") {
      auto value=std::make_shared<arch::Instruction>(*get(instructions,op,"instruction"));
      // Native copy omits thumb: initialize explicitly before any observation.
      value->setThumb(flag(op,"thumb")); instructions[text(op,"key")]=value;
    }
    else if(action=="instruction_assign") *get(instructions,op,"instruction")=*get(instructions,op,"source");
    else if(action=="instruction_clear") get(instructions,op,"instruction")->clear();
    else if(action=="instruction_opcode") {
      auto bytes=opcode_bytes(op); uint8_t empty=0;
      get(instructions,op,"instruction")->setOpcode(bytes.empty()?&empty:bytes.data(),static_cast<uint32_t>(bytes.size()));
    }
    else if(action=="instruction_number") {
      auto& value=*get(instructions,op,"instruction"); auto slot=text(op,"slot");
      if(slot=="address") value.setAddress(number(op,"value"));
      else if(slot=="thread") value.setThreadId(small(op,"value"));
      else if(slot=="size") value.setSize(small(op,"value"));
      else if(slot=="type") value.setType(small(op,"value"));
      else if(slot=="architecture") {auto n=small(op,"value");if(n>6)throw TransportError("invalid architecture enum");value.setArchitecture(static_cast<arch::architecture_e>(n));}
      else if(slot=="condition") {auto n=small(op,"value");if(n>15)throw TransportError("invalid condition enum");value.setCodeCondition(static_cast<arch::arm::condition_e>(n));}
      else if(slot=="prefix") {auto n=small(op,"value");if(n>4)throw TransportError("invalid prefix enum");value.setPrefix(static_cast<arch::x86::prefix_e>(n));}
      else throw TransportError("invalid instruction number slot");
    }
    else if(action=="instruction_flag") {
      auto& value=*get(instructions,op,"instruction"); auto slot=text(op,"slot"); auto b=flag(op,"value");
      if(slot=="thumb") value.setThumb(b); else if(slot=="branch") value.setBranch(b);
      else if(slot=="control_flow") value.setControlFlow(b); else if(slot=="condition_taken") value.setConditionTaken(b);
      else if(slot=="tainted") value.setTaint(b); else if(slot=="write_back") value.setWriteBack(b);
      else if(slot=="update_flag") value.setUpdateFlag(b); else throw TransportError("invalid instruction flag slot");
    }
    else if(action=="instruction_disassembly") get(instructions,op,"instruction")->setDisassembly(text(op,"value"));
    else if(action=="instruction_taint") get(instructions,op,"instruction")->setTaint();
    else if(action=="instruction_expression") get(instructions,op,"instruction")->addSymbolicExpression(field(op,"expr")==Py_None?nullptr:get(expressions,op,"expr"));
    else if(action=="instruction_get_expression") {
      auto& entries=get(instructions,op,"instruction")->symbolicExpressions; auto index=small(op,"index");
      if(index>=entries.size())throw TransportError("invalid expression index");expressions[text(op,"key")]=entries[index];
    }
    else if(action=="instruction_operand") get(instructions,op,"instruction")->operands.push_back(*get(operands,op,"operand"));
    else if(action=="instruction_get_operand") {
      auto& entries=get(instructions,op,"instruction")->operands; auto index=small(op,"index");
      if(index>=entries.size())throw TransportError("invalid operand index");operands[text(op,"key")]=std::make_shared<arch::OperandWrapper>(entries[index]);
    }
    else if(action=="instruction_clear_expressions") get(instructions,op,"instruction")->symbolicExpressions.clear();
    else if(action=="instruction_clear_operands") get(instructions,op,"instruction")->operands.clear();
    else if(action=="instruction_effect") {
      auto& value=*get(instructions,op,"instruction"); auto slot=text(op,"slot"); auto n=optional_node(op,"node");
      if(slot=="load") value.setLoadAccess(get(memories,op,"memory"),n);
      else if(slot=="store") value.setStoreAccess(get(memories,op,"memory"),n);
      else if(slot=="read") value.setReadRegister(make_reg(field(op,"value")),n);
      else if(slot=="write") value.setWrittenRegister(make_reg(field(op,"value")),n);
      else if(slot=="immediate") value.setReadImmediate(make_imm(field(op,"value")),n);
      else throw TransportError("invalid effect slot");
    }
    else if(action=="instruction_remove") {
      auto& value=*get(instructions,op,"instruction"); auto slot=text(op,"slot");
      if(slot=="load") value.removeLoadAccess(get(memories,op,"memory"));
      else if(slot=="store") value.removeStoreAccess(get(memories,op,"memory"));
      else if(slot=="read") value.removeReadRegister(make_reg(field(op,"value")));
      else if(slot=="write") value.removeWrittenRegister(make_reg(field(op,"value")));
      else if(slot=="immediate") value.removeReadImmediate(make_imm(field(op,"value")));
      else if(slot=="undefined") value.removeUndefinedRegister(make_reg(field(op,"value")));
      else throw TransportError("invalid removal slot");
    }
    else if(action=="instruction_undefined") get(instructions,op,"instruction")->setUndefinedRegister(make_reg(field(op,"value")));
    else if(action=="instruction_query") {
      Object result(PyDict_New()); auto& value=*get(instructions,op,"instruction"); auto& target=*get(operands,op,"operand");
      put(result.get(),"read",PyBool_FromLong(value.isReadFrom(target)));put(result.get(),"write",PyBool_FromLong(value.isWriteTo(target)));return result.release();
    }
    else if(action=="drop_instruction") instructions.erase(text(op,"key"));
    else if(action=="operand") operands[text(op,"key")]=std::make_shared<arch::OperandWrapper>(make_operand(op));
    else if(action=="operand_copy") operands[text(op,"key")]=std::make_shared<arch::OperandWrapper>(*get(operands,op,"operand"));
    else if(action=="operand_assign") *get(operands,op,"operand")=*get(operands,op,"source");
    else if(action=="operand_set") {
      auto& value=*get(operands,op,"operand"); auto kind=text(op,"kind");
      if(kind=="immediate") value.setImmediate(make_imm(field(op,"value")));
      else if(kind=="register") value.setRegister(make_reg(field(op,"value")));
      else if(kind=="memory") value.setMemory(get(memories,op,"memory"));
      else throw TransportError("invalid operand kind");
    }
    else if(action=="operand_state") return operand_state(*get(operands,op,"operand"));
    else if(action=="operand_compare") {
      auto& a=*get(operands,op,"left");auto& b=*get(operands,op,"right");Object result(PyDict_New());
      put(result.get(),"equal",PyBool_FromLong(a==b));put(result.get(),"less",PyBool_FromLong(a<b));put(result.get(),"reverse_less",PyBool_FromLong(b<a));return result.release();
    }
    else if(action=="drop_operand") operands.erase(text(op,"key"));
