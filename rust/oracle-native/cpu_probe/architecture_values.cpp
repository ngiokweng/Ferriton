// Characterization transport only. All value behavior calls pinned Triton.
#define PY_SSIZE_T_CLEAN
#include <Python.h>
#include <triton/bitsVector.hpp>
#include <triton/register.hpp>
#include <triton/immediate.hpp>
#include <triton/aarch64Cpu.hpp>
#include <triton/arm32Cpu.hpp>
#include <cstring>
#include <memory>
#include <sstream>
#include <stdexcept>
#include <type_traits>

using namespace triton::arch;
struct Decref { void operator()(PyObject* p) const { Py_XDECREF(p); } };
using Object = std::unique_ptr<PyObject, Decref>;
static PyObject* field(PyObject* op, const char* key) {
  auto p = PyDict_Check(op) ? PyDict_GetItemString(op, key) : nullptr;
  if (!p) throw std::runtime_error("invalid oracle field");
  return p;
}
static std::uint64_t number(PyObject* op, const char* key) {
  auto p = field(op, key);
  if (!PyLong_Check(p) || PyBool_Check(p)) throw std::runtime_error("invalid oracle integer");
  auto n = PyLong_AsUnsignedLongLong(p);
  if (PyErr_Occurred()) { PyErr_Clear(); throw std::runtime_error("invalid oracle integer"); }
  return n;
}
static std::string text(PyObject* op, const char* key) {
  Py_ssize_t size = 0;
  auto p = PyUnicode_AsUTF8AndSize(field(op, key), &size);
  if (!p) { PyErr_Clear(); throw std::runtime_error("invalid oracle text"); }
  return std::string(p, size);
}
static bool flag(PyObject* op, const char* key) {
  auto p = field(op, key);
  if (!PyBool_Check(p)) throw std::runtime_error("invalid oracle boolean");
  return p == Py_True;
}
static void put(PyObject* dict, const char* key, PyObject* raw) {
  Object owned(raw);
  if (!owned || PyDict_SetItemString(dict, key, owned.get()) != 0)
    throw std::runtime_error("oracle allocation failed");
}
static PyObject* unicode(const std::string& s) {
  return PyUnicode_FromStringAndSize(s.data(), s.size());
}
static PyObject* properties(const arm::ArmOperandProperties& p) {
  Object d(PyDict_New());
  put(d.get(), "shift", PyLong_FromUnsignedLong(p.getShiftType()));
  put(d.get(), "shift_immediate", PyLong_FromUnsignedLong(p.getShiftImmediate()));
  put(d.get(), "shift_register", PyLong_FromUnsignedLong(p.getShiftRegister()));
  put(d.get(), "extend", PyLong_FromUnsignedLong(p.getExtendType()));
  put(d.get(), "extend_size", PyLong_FromUnsignedLong(p.getExtendSize()));
  put(d.get(), "vas", PyLong_FromUnsignedLong(p.getVASType()));
  put(d.get(), "vas_name", unicode(p.getVASName()));
  put(d.get(), "vas_size", PyLong_FromUnsignedLong(p.getVASSize()));
  put(d.get(), "vector_index", PyLong_FromLong(p.getVectorIndex()));
  put(d.get(), "subtracted", PyBool_FromLong(p.isSubtracted()));
  return d.release();
}
template<class T> static PyObject* snapshot(const T& v) {
  Object d(PyDict_New());
  put(d.get(), "high", PyLong_FromUnsignedLong(v.getHigh()));
  put(d.get(), "low", PyLong_FromUnsignedLong(v.getLow()));
  put(d.get(), "bits", PyLong_FromUnsignedLong(v.getVectorSize()));
  std::ostringstream maximum, reference, pointer;
  maximum << std::hex << v.getMaxValue();
  auto digits = maximum.str();
  Object integer(PyLong_FromString(digits.data(), nullptr, 16));
  if (!integer) throw std::runtime_error("invalid native maximum");
  put(d.get(), "max", PyObject_Str(integer.get()));
  reference << v; pointer << &v;
  put(d.get(), "text", unicode(reference.str()));
  put(d.get(), "pointer_text", unicode(pointer.str()));
  if constexpr (!std::is_same_v<T, BitsVector>) {
    put(d.get(), "size", PyLong_FromUnsignedLong(v.getSize()));
    put(d.get(), "type", PyLong_FromUnsignedLong(v.getType()));
    put(d.get(), "properties", properties(v));
  }
  if constexpr (std::is_same_v<T, Register>) {
    put(d.get(), "id", PyLong_FromUnsignedLong(v.getId()));
    put(d.get(), "parent", PyLong_FromUnsignedLong(v.getParent()));
    put(d.get(), "name", unicode(v.getName()));
    put(d.get(), "mutable", PyBool_FromLong(v.isMutable()));
  }
  if constexpr (std::is_same_v<T, Immediate>)
    put(d.get(), "value", PyLong_FromUnsignedLongLong(v.getValue()));
  return d.release();
}
static bool property(arm::ArmOperandProperties& p, const std::string& name, PyObject* op) {
  if (name == "shift") p.setShiftType(static_cast<arm::shift_e>(number(op, "value")));
  else if (name == "shift_immediate") p.setShiftValue(static_cast<triton::uint32>(number(op, "value")));
  else if (name == "shift_register") p.setShiftValue(static_cast<register_e>(number(op, "value")));
  else if (name == "extend") p.setExtendType(static_cast<arm::extend_e>(number(op, "value")));
  else if (name == "extend_size") p.setExtendedSize(static_cast<triton::uint32>(number(op, "value")));
  else if (name == "vas") p.setVASType(static_cast<arm::vas_e>(number(op, "value")));
  else if (name == "vector_index") {
    auto n = PyLong_AsLong(field(op, "value"));
    if (PyErr_Occurred()) { PyErr_Clear(); throw std::runtime_error("invalid oracle index"); }
    p.setVectorIndex(static_cast<triton::sint32>(n));
  }
  else if (name == "subtracted") p.setSubtracted(flag(op, "value"));
  else return false;
  return true;
}
template<class T> static PyObject* replay(PyObject* ops) {
  T current, saved;
  std::unique_ptr<arm::aarch64::AArch64Cpu> a64;
  std::unique_ptr<arm::arm32::Arm32Cpu> arm32;
  Object output(PyList_New(0));
  for (Py_ssize_t i = 0; i < PyList_Size(ops); ++i) {
    auto op = PyList_GetItem(ops, i);
    auto name = text(op, "op");
    std::string error;
    try {
      if (name == "snapshot") {}
      else if (name == "reset") current = T();
      else if (name == "save") { const T copy(current); saved = copy; }
      else if (name == "restore") current = saved;
      else if (name == "self_assign") current = current;
      else if (name == "high") current.setHigh(static_cast<triton::uint32>(number(op, "value")));
      else if (name == "low") current.setLow(static_cast<triton::uint32>(number(op, "value")));
      else if (name == "bits") current.setBits(static_cast<triton::uint32>(number(op, "high")), static_cast<triton::uint32>(number(op, "low")));
      else if constexpr (std::is_same_v<T, BitsVector>) {
        if (name == "new") current = BitsVector(static_cast<triton::uint32>(number(op, "high")), static_cast<triton::uint32>(number(op, "low")));
        else throw std::runtime_error("invalid range operation");
      }
      else if (property(current, name, op)) {}
      else if constexpr (std::is_same_v<T, Register>) {
        if (name == "new") current = Register(static_cast<register_e>(number(op, "id")), text(op, "name"), static_cast<register_e>(number(op, "parent")), static_cast<triton::uint32>(number(op, "high")), static_cast<triton::uint32>(number(op, "low")), flag(op, "mutable"));
        else if (name == "cpu") {
          auto id = static_cast<register_e>(number(op, "id"));
          if (number(op, "arch") == 64) {
            if (!a64) a64 = std::make_unique<arm::aarch64::AArch64Cpu>();
            current = Register(*a64, id);
          } else {
            if (!arm32) arm32 = std::make_unique<arm::arm32::Arm32Cpu>();
            current = Register(*arm32, id);
          }
        }
        else throw std::runtime_error("invalid register operation");
      }
      else if constexpr (std::is_same_v<T, Immediate>) {
        if (name == "new") current = Immediate(number(op, "value"), static_cast<triton::uint32>(number(op, "size")));
        else if (name == "set_value") current.setValue(number(op, "value"), static_cast<triton::uint32>(number(op, "size")));
        else if (name == "float") {
          auto bits = number(op, "bits"); double value;
          std::memcpy(&value, &bits, sizeof(value));
          current = Immediate(value, static_cast<triton::uint32>(number(op, "size")), static_cast<endianness_e>(number(op, "endian")));
        }
        else throw std::runtime_error("invalid immediate operation");
      }
    } catch (const std::exception& e) { error = e.what(); }
    Object row(PyDict_New());
    put(row.get(), "state", snapshot(current));
    put(row.get(), "saved", snapshot(saved));
    if (!error.empty()) put(row.get(), "error", unicode(error));
    if constexpr (!std::is_same_v<T, BitsVector>) {
      put(row.get(), "equal", PyBool_FromLong(current == saved));
      put(row.get(), "not_equal", PyBool_FromLong(current != saved));
      put(row.get(), "less", PyBool_FromLong(current < saved));
      put(row.get(), "reverse_less", PyBool_FromLong(saved < current));
    }
    if constexpr (std::is_same_v<T, Register>) {
      put(row.get(), "overlap", PyBool_FromLong(current.isOverlapWith(saved)));
      put(row.get(), "reverse_overlap", PyBool_FromLong(saved.isOverlapWith(current)));
    }
    if (PyList_Append(output.get(), row.get()) != 0) throw std::runtime_error("oracle allocation failed");
  }
  return output.release();
}
static PyObject* scenario(PyObject*, PyObject* args) {
  const char* kind; PyObject* ops;
  if (!PyArg_ParseTuple(args, "sO!", &kind, &PyList_Type, &ops)) return nullptr;
  try {
    if (std::strcmp(kind, "range") == 0) return replay<BitsVector>(ops);
    if (std::strcmp(kind, "register") == 0) return replay<Register>(ops);
    if (std::strcmp(kind, "immediate") == 0) return replay<Immediate>(ops);
    throw std::runtime_error("invalid oracle kind");
  } catch (const std::exception& e) { PyErr_SetString(PyExc_RuntimeError, e.what()); return nullptr; }
}
static PyMethodDef methods[] = {{"scenario", scenario, METH_VARARGS, "Observe native architecture values."}, {nullptr, nullptr, 0, nullptr}};
static PyModuleDef module = {PyModuleDef_HEAD_INIT, "_architecture_values_oracle", nullptr, -1, methods};
PyMODINIT_FUNC PyInit__architecture_values_oracle() {
  Object result(PyModule_Create(&module));
  if (!result) return nullptr;
  if (PyModule_AddStringConstant(result.get(), "source_fingerprints", ARCHITECTURE_VALUES_FINGERPRINTS) < 0) return nullptr;
  return result.release();
}
