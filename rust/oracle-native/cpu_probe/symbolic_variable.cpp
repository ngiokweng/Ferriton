// Characterization transport only: metadata behavior is provided by pinned Triton.
#define PY_SSIZE_T_CLEAN
#include <Python.h>
#include <triton/symbolicVariable.hpp>
#include <cstdint>
#include <exception>
#include <limits>
#include <memory>
#include <sstream>
#include <string>
#include <vector>

using triton::engines::symbolic::SymbolicVariable;
using triton::engines::symbolic::variable_e;

struct PyDecref {
  void operator()(PyObject* object) const { Py_XDECREF(object); }
};
using Object = std::unique_ptr<PyObject, PyDecref>;

struct Operation {
  std::string name;
  std::string text;
  std::uint64_t origin = 0;
  std::uint64_t id = 0;
  std::uint32_t size = 0;
  std::uint32_t kind = 0;
};

static bool invalid() {
  PyErr_Clear();
  PyErr_SetString(PyExc_ValueError, "invalid symbolic variable oracle request");
  return false;
}

static bool text_value(PyObject* value, std::string& text) {
  if (!value || !PyUnicode_Check(value)) return invalid();
  Py_ssize_t size = 0;
  const char* data = PyUnicode_AsUTF8AndSize(value, &size);
  if (!data) return invalid();
  text.assign(data, static_cast<std::size_t>(size));
  return true;
}

static bool unsigned_value(PyObject* value, std::uint64_t maximum,
                           std::uint64_t& number) {
  if (!value || !PyLong_Check(value) || PyBool_Check(value)) return invalid();
  number = PyLong_AsUnsignedLongLong(value);
  if (PyErr_Occurred() || number > maximum) return invalid();
  return true;
}

static bool parse(PyObject* input, std::vector<Operation>& operations) {
  if (!PyList_Check(input)) return invalid();
  for (Py_ssize_t index = 0; index < PyList_GET_SIZE(input); ++index) {
    PyObject* item = PyList_GET_ITEM(input, index);
    if (!PyDict_Check(item)) return invalid();
    Operation op;
    if (!text_value(PyDict_GetItemString(item, "op"), op.name)) return false;
    if (op.name == "new") {
      std::uint64_t kind = 0;
      std::uint64_t size = 0;
      if (!unsigned_value(PyDict_GetItemString(item, "kind"), 2, kind) ||
          !unsigned_value(PyDict_GetItemString(item, "origin"),
                          std::numeric_limits<std::uint64_t>::max(), op.origin) ||
          !unsigned_value(PyDict_GetItemString(item, "id"),
                          std::numeric_limits<triton::usize>::max(), op.id) ||
          !unsigned_value(PyDict_GetItemString(item, "size"),
                          std::numeric_limits<std::uint32_t>::max(), size) ||
          !text_value(PyDict_GetItemString(item, "alias"), op.text)) return false;
      op.kind = static_cast<std::uint32_t>(kind);
      op.size = static_cast<std::uint32_t>(size);
    }
    else if (op.name == "alias" || op.name == "comment") {
      if (!text_value(PyDict_GetItemString(item, "value"), op.text)) return false;
    }
    else if (op.name != "snapshot" && op.name != "save" &&
             op.name != "restore" && op.name != "self_assign" &&
             op.name != "reset") return invalid();
    operations.push_back(std::move(op));
  }
  return true;
}

static bool put(PyObject* dict, const char* key, PyObject* owned) {
  Object value(owned);
  return value && PyDict_SetItemString(dict, key, value.get()) == 0;
}

static PyObject* unicode(const std::string& text) {
  return PyUnicode_FromStringAndSize(text.data(), static_cast<Py_ssize_t>(text.size()));
}

static PyObject* snapshot(const SymbolicVariable& value) {
  Object result(PyDict_New());
  if (!result) return nullptr;
  std::ostringstream reference;
  std::ostringstream pointer;
  reference << value;
  pointer << &value;
  if (!put(result.get(), "kind", PyLong_FromUnsignedLong(value.getType())) ||
      !put(result.get(), "origin", PyLong_FromUnsignedLongLong(value.getOrigin())) ||
      !put(result.get(), "id", PyLong_FromUnsignedLongLong(value.getId())) ||
      !put(result.get(), "size", PyLong_FromUnsignedLong(value.getSize())) ||
      !put(result.get(), "alias", unicode(value.getAlias())) ||
      !put(result.get(), "comment", unicode(value.getComment())) ||
      !put(result.get(), "name", unicode(value.getName())) ||
      !put(result.get(), "text", unicode(reference.str())) ||
      !put(result.get(), "pointer_text", unicode(pointer.str()))) return nullptr;
  return result.release();
}

static PyObject* scenario(PyObject*, PyObject* input) {
  try {
    std::vector<Operation> operations;
    if (!parse(input, operations)) return nullptr;
    SymbolicVariable current(static_cast<variable_e>(2), 0, 0, 1, "");
    SymbolicVariable saved(static_cast<variable_e>(2), 0, 1, 1, "");
    Object output(PyList_New(0));
    if (!output) return nullptr;
    for (const auto& op : operations) {
      std::string error;
      try {
        if (op.name == "new") {
          const SymbolicVariable replacement(static_cast<variable_e>(op.kind),
              op.origin, static_cast<triton::usize>(op.id), op.size, op.text);
          current = replacement;
        }
        else if (op.name == "alias") current.setAlias(op.text);
        else if (op.name == "comment") current.setComment(op.text);
        else if (op.name == "save") {
          const SymbolicVariable copy(current);
          saved = copy;
        }
        else if (op.name == "restore") current = saved;
        else if (op.name == "self_assign") current = current;
        else if (op.name == "reset")
          current = SymbolicVariable(static_cast<variable_e>(2), 0, 0, 1, "");
      }
      catch (const std::exception& exception) { error = exception.what(); }
      Object row(PyDict_New());
      if (!row || !put(row.get(), "state", snapshot(current)) ||
          !put(row.get(), "saved", snapshot(saved)) ||
          !put(row.get(), "current_lt_saved", PyBool_FromLong(current < saved)) ||
          !put(row.get(), "saved_lt_current", PyBool_FromLong(saved < current)) ||
          (!error.empty() && !put(row.get(), "error", unicode(error))) ||
          PyList_Append(output.get(), row.get()) < 0) return nullptr;
    }
    return output.release();
  }
  catch (const std::exception& exception) {
    PyErr_SetString(PyExc_RuntimeError, exception.what());
    return nullptr;
  }
}

static PyMethodDef methods[] = {
  {"scenario", scenario, METH_O, "Replay metadata operations on pinned native SymbolicVariable objects."},
  {nullptr, nullptr, 0, nullptr}
};
static PyModuleDef module = {
  PyModuleDef_HEAD_INIT, "_symbolic_variable_oracle", nullptr, -1, methods
};

PyMODINIT_FUNC PyInit__symbolic_variable_oracle() {
  Object result(PyModule_Create(&module));
  if (!result) return nullptr;
  if (PyModule_AddStringConstant(result.get(), "source_sha256", SYMBOLIC_VARIABLE_SOURCE_SHA256) < 0 ||
      PyModule_AddStringConstant(result.get(), "header_sha256", SYMBOLIC_VARIABLE_HEADER_SHA256) < 0 ||
      PyModule_AddStringConstant(result.get(), "enums_sha256", SYMBOLIC_VARIABLE_ENUMS_SHA256) < 0 ||
      PyModule_AddStringConstant(result.get(), "cpu_size_sha256", SYMBOLIC_VARIABLE_CPU_SIZE_SHA256) < 0)
    return nullptr;
  return result.release();
}
