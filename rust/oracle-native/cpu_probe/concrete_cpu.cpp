// Native CPU characterization only; no CPU or decoder behavior is implemented here.
#define PY_SSIZE_T_CLEAN
#include <Python.h>
#include <triton/aarch64Cpu.hpp>
#include <triton/arm32Cpu.hpp>
#include <triton/instruction.hpp>
#include <triton/memoryAccess.hpp>
#include <algorithm>
#include <memory>
#include <sstream>
#include <stdexcept>

using namespace triton::arch;
struct Decref { void operator()(PyObject* p) const { Py_XDECREF(p); } };
using Object = std::unique_ptr<PyObject, Decref>;
static PyObject* field(PyObject* op, const char* key) {
  auto p = PyDict_GetItemString(op, key);
  if (!p) throw std::runtime_error("missing validated field");
  return p;
}
static std::uint64_t number(PyObject* op, const char* key) { return PyLong_AsUnsignedLongLong(field(op,key)); }
static std::string text(PyObject* op, const char* key) {
  Py_ssize_t size = 0; auto p = PyUnicode_AsUTF8AndSize(field(op,key), &size);
  if (!p) throw std::runtime_error("invalid validated text");
  return std::string(p,size);
}
static void put(PyObject* d, const char* key, PyObject* value) {
  Object owned(value);
  if (!owned || PyDict_SetItemString(d,key,owned.get())) throw std::runtime_error("oracle allocation failed");
}
static PyObject* string(const std::string& s) { return PyUnicode_FromStringAndSize(s.data(),s.size()); }
static PyObject* hex(triton::uint512 n) { std::ostringstream s; s << "0x" << std::hex << n; return string(s.str()); }
static std::vector<triton::uint8> bytes(const std::string& s) {
  std::vector<triton::uint8> out;
  for (std::size_t i=0;i<s.size();i+=2) out.push_back(static_cast<triton::uint8>(std::stoul(s.substr(i,2),nullptr,16)));
  return out;
}
static PyObject* hex_bytes(const triton::uint8* data, std::size_t size) {
  static const char* digits="0123456789abcdef"; std::string s;
  for (std::size_t i=0;i<size;++i) { s+=digits[data[i]>>4]; s+=digits[data[i]&15]; }
  return string(s);
}
static triton::uint512 value(PyObject* op) {
  auto s=text(op,"value"); triton::uint512 n=0;
  for (std::size_t i=2;i<s.size();++i) n=(n<<4)|triton::uint512(std::stoul(s.substr(i,1),nullptr,16));
  return n;
}
static PyObject* reg(const Register& r) {
  Object d(PyDict_New());
  put(d.get(),"id",PyLong_FromUnsignedLong(r.getId())); put(d.get(),"name",string(r.getName()));
  put(d.get(),"parent",PyLong_FromUnsignedLong(r.getParent())); put(d.get(),"bits",PyLong_FromUnsignedLong(r.getBitSize()));
  put(d.get(),"size",PyLong_FromUnsignedLong(r.getSize())); put(d.get(),"high",PyLong_FromUnsignedLong(r.getHigh()));
  put(d.get(),"low",PyLong_FromUnsignedLong(r.getLow())); put(d.get(),"mutable",PyBool_FromLong(r.isMutable()));
  put(d.get(),"shift",PyLong_FromUnsignedLong(r.getShiftType())); put(d.get(),"shift_value",PyLong_FromUnsignedLong(r.getShiftImmediate()));
  put(d.get(),"shift_register",PyLong_FromUnsignedLong(r.getShiftRegister())); put(d.get(),"extend",PyLong_FromUnsignedLong(r.getExtendType()));
  put(d.get(),"extend_size",PyLong_FromUnsignedLong(r.getExtendSize())); put(d.get(),"vas",PyLong_FromUnsignedLong(r.getVASType()));
  put(d.get(),"vector_index",PyLong_FromLong(r.getVectorIndex())); put(d.get(),"subtracted",PyBool_FromLong(r.isSubtracted()));
  return d.release();
}
static PyObject* imm(const Immediate& i) {
  Object d(PyDict_New());
  put(d.get(),"value",hex(i.getValue())); put(d.get(),"bits",PyLong_FromUnsignedLong(i.getBitSize()));
  put(d.get(),"size",PyLong_FromUnsignedLong(i.getSize())); put(d.get(),"shift",PyLong_FromUnsignedLong(i.getShiftType()));
  put(d.get(),"shift_value",PyLong_FromUnsignedLong(i.getShiftImmediate())); put(d.get(),"shift_register",PyLong_FromUnsignedLong(i.getShiftRegister()));
  put(d.get(),"subtracted",PyBool_FromLong(i.isSubtracted())); return d.release();
}
static PyObject* memory(MemoryAccess m) {
  Object d(PyDict_New());
  put(d.get(),"address",hex(m.getAddress())); put(d.get(),"pc_relative",hex(m.getPcRelative()));
  put(d.get(),"bits",PyLong_FromUnsignedLong(m.getBitSize())); put(d.get(),"size",PyLong_FromUnsignedLong(m.getSize()));
  put(d.get(),"base",reg(m.getBaseRegister())); put(d.get(),"index",reg(m.getIndexRegister()));
  put(d.get(),"segment",reg(m.getSegmentRegister())); put(d.get(),"disp",imm(m.getDisplacement())); put(d.get(),"scale",imm(m.getScale()));
  return d.release();
}
static PyObject* decode(CpuInterface& cpu, PyObject* op) {
  auto code=bytes(text(op,"code")); Instruction i(number(op,"address"),code.data(),static_cast<triton::uint32>(code.size()));
  cpu.disassembly(i); Object d(PyDict_New()), operands(PyList_New(0));
  for (const auto& o:i.operands) {
    Object row(PyDict_New());
    switch(o.getType()) {
      case OP_REG: put(row.get(),"reg",reg(o.getConstRegister())); break;
      case OP_IMM: put(row.get(),"imm",imm(o.getConstImmediate())); break;
      case OP_MEM: put(row.get(),"mem",memory(o.getConstMemory())); break;
      default: throw std::runtime_error("unrecognized native operand");
    }
    if(PyList_Append(operands.get(),row.get())) throw std::runtime_error("oracle allocation failed");
  }
  put(d.get(),"address",hex(i.getAddress())); put(d.get(),"next",hex(i.getNextAddress()));
  put(d.get(),"code",hex_bytes(i.getOpcode(),i.getSize())); put(d.get(),"size",PyLong_FromUnsignedLong(i.getSize()));
  put(d.get(),"disassembly",string(i.getDisassembly())); put(d.get(),"type",PyLong_FromUnsignedLong(i.getType()));
  put(d.get(),"condition",PyLong_FromUnsignedLong(i.getCodeCondition())); put(d.get(),"writeback",PyBool_FromLong(i.isWriteBack()));
  put(d.get(),"update_flags",PyBool_FromLong(i.isUpdateFlag())); put(d.get(),"branch",PyBool_FromLong(i.isBranch()));
  put(d.get(),"control_flow",PyBool_FromLong(i.isControlFlow())); put(d.get(),"thumb",PyBool_FromLong(i.isThumb()));
  put(d.get(),"operands",operands.release()); return d.release();
}
static PyObject* execute(CpuInterface& cpu, PyObject* op, int arch) {
  const auto action=text(op,"op");
  if(action=="reg") return reg(Register(cpu,static_cast<register_e>(number(op,"id"))));
  if(action=="id") return PyLong_FromUnsignedLong(cpu.getRegister(text(op,"name")).getId());
  if(action=="read") return hex(cpu.getConcreteRegisterValue(cpu.getRegister(static_cast<register_e>(number(op,"id")))));
  if(action=="write") cpu.setConcreteRegisterValue(cpu.getRegister(static_cast<register_e>(number(op,"id"))),value(op));
  else if(action=="mem_read") { auto b=cpu.getConcreteMemoryAreaValue(number(op,"address"),number(op,"size")); return hex_bytes(b.data(),b.size()); }
  else if(action=="mem_write") cpu.setConcreteMemoryAreaValue(number(op,"address"),bytes(text(op,"data")));
  else if(action=="mem_value") return hex(cpu.getConcreteMemoryValue(MemoryAccess(number(op,"address"),static_cast<triton::uint32>(number(op,"size")))));
  else if(action=="mem_value_write") cpu.setConcreteMemoryValue(MemoryAccess(number(op,"address"),static_cast<triton::uint32>(number(op,"size"))),value(op));
  else if(action=="mem_defined") return PyBool_FromLong(cpu.isConcreteMemoryValueDefined(number(op,"address"),number(op,"size")));
  else if(action=="mem_clear") cpu.clearConcreteMemoryValue(number(op,"address"),number(op,"size"));
  else if(action=="exclusive") cpu.setMemoryExclusiveTag(MemoryAccess(number(op,"address"),static_cast<triton::uint32>(number(op,"size"))),field(op,"tag")==Py_True);
  else if(action=="is_exclusive") return PyBool_FromLong(cpu.isMemoryExclusive(MemoryAccess(number(op,"address"),static_cast<triton::uint32>(number(op,"size")))));
  else if(action=="thumb") { cpu.setThumb(field(op,"value")==Py_True); return PyBool_FromLong(cpu.isThumb()); }
  else if(action=="clear") cpu.clear();
  else if(action=="decode") return decode(cpu,op);
  else if(action=="info") {
    Object d(PyDict_New()), ids(PyList_New(0)), parents(PyList_New(0)); std::vector<unsigned> all, parent;
    for(const auto& r:cpu.getAllRegisters()) all.push_back(r.first);
    for(const auto r:cpu.getParentRegisters()) parent.push_back(r->getId());
    std::sort(all.begin(),all.end()); std::sort(parent.begin(),parent.end());
    for(auto n:all) { Object v(PyLong_FromUnsignedLong(n)); PyList_Append(ids.get(),v.get()); }
    for(auto n:parent) { Object v(PyLong_FromUnsignedLong(n)); PyList_Append(parents.get(),v.get()); }
    put(d.get(),"arch",PyLong_FromLong(arch)); put(d.get(),"thumb",PyBool_FromLong(cpu.isThumb()));
    put(d.get(),"pc",PyLong_FromUnsignedLong(cpu.getProgramCounter().getId())); put(d.get(),"sp",PyLong_FromUnsignedLong(cpu.getStackPointer().getId()));
    put(d.get(),"registers",ids.release()); put(d.get(),"parents",parents.release()); return d.release();
  }
  Py_RETURN_NONE;
}
static PyObject* scenario(PyObject*,PyObject* args) {
  int arch; PyObject* ops;
  if(!PyArg_ParseTuple(args,"iO!",&arch,&PyList_Type,&ops)) return nullptr;
  try {
    std::unique_ptr<CpuInterface> cpu;
    if(arch==64) cpu=std::make_unique<arm::aarch64::AArch64Cpu>(); else cpu=std::make_unique<arm::arm32::Arm32Cpu>();
    Object out(PyList_New(0));
    for(Py_ssize_t n=0;n<PyList_GET_SIZE(ops);++n) {
      Object row;
      try { row.reset(execute(*cpu,PyList_GET_ITEM(ops,n),arch)); }
      catch(const std::exception& e) { row.reset(PyDict_New()); put(row.get(),"error",string(e.what())); }
      if(!row || PyList_Append(out.get(),row.get())) throw std::runtime_error("oracle allocation failed");
    }
    return out.release();
  } catch(const std::exception& e) { PyErr_SetString(PyExc_RuntimeError,e.what()); return nullptr; }
}
static PyMethodDef methods[]={{"scenario",scenario,METH_VARARGS,"Observe native concrete CPUs."},{nullptr,nullptr,0,nullptr}};
static PyModuleDef module={PyModuleDef_HEAD_INIT,"_concrete_cpu_oracle",nullptr,-1,methods};
PyMODINIT_FUNC PyInit__concrete_cpu_oracle() {
  Object m(PyModule_Create(&module)); if(!m) return nullptr;
  if(PyModule_AddStringConstant(m.get(),"source_fingerprints",CONCRETE_CPU_FINGERPRINTS)<0) return nullptr;
  return m.release();
}
