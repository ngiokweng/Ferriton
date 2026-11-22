// Verification transport only; all mode behavior comes from pinned Triton.
#define PY_SSIZE_T_CLEAN
#include <Python.h>
#include <triton/modes.hpp>
#include <array>
#include <memory>
#include <string>
#include <vector>

using triton::modes::Modes;
using triton::modes::mode_e;
static constexpr std::array<mode_e, 12> modes = {
  triton::modes::ALIGNED_MEMORY, triton::modes::AST_OPTIMIZATIONS,
  triton::modes::CONCRETIZE_UNDEFINED_REGISTERS, triton::modes::CONSTANT_FOLDING,
  triton::modes::MEMORY_ARRAY, triton::modes::ONLY_ON_SYMBOLIZED,
  triton::modes::ONLY_ON_TAINTED, triton::modes::PC_TRACKING_SYMBOLIC,
  triton::modes::SYMBOLIZE_INDEX_ROTATION, triton::modes::SYMBOLIZE_LOAD,
  triton::modes::SYMBOLIZE_STORE, triton::modes::TAINT_THROUGH_POINTERS,
};
struct Decref { void operator()(PyObject* object) const { Py_XDECREF(object); } };
using Object = std::unique_ptr<PyObject, Decref>;
struct Operation { std::string name; std::size_t mode = 0; bool flag = false; };

static bool invalid() {
  PyErr_Clear();
  PyErr_SetString(PyExc_ValueError, "invalid modes oracle request");
  return false;
}

static bool parse(PyObject* input, std::vector<Operation>& operations) {
  if (!PyList_Check(input)) return invalid();
  for (Py_ssize_t index = 0; index < PyList_GET_SIZE(input); ++index) {
    PyObject* item = PyList_GET_ITEM(input, index);
    if (!PyDict_Check(item)) return invalid();
    PyObject* name = PyDict_GetItemString(item, "op");
    if (!name || !PyUnicode_Check(name)) return invalid();
    Py_ssize_t size = 0;
    const char* text = PyUnicode_AsUTF8AndSize(name, &size);
    if (!text) return invalid();
    Operation op;
    op.name.assign(text, static_cast<std::size_t>(size));
    if (op.name == "set" || op.name == "query") {
      PyObject* value = PyDict_GetItemString(item, "mode");
      if (!value || !PyLong_Check(value) || PyBool_Check(value)) return invalid();
      const auto number = PyLong_AsUnsignedLongLong(value);
      if (PyErr_Occurred() || number >= modes.size()) return invalid();
      op.mode = static_cast<std::size_t>(number);
      if (op.name == "set") {
        PyObject* flag = PyDict_GetItemString(item, "flag");
        if (!flag || !PyBool_Check(flag)) return invalid();
        op.flag = flag == Py_True;
      }
    }
    else if (op.name != "snapshot" && op.name != "save" && op.name != "restore" &&
             op.name != "self_assign" && op.name != "reset" && op.name != "clear")
      return invalid();
    operations.push_back(std::move(op));
  }
  return true;
}

static PyObject* snapshot(const Modes& value) {
  Object result(PyList_New(modes.size()));
  if (!result) return nullptr;
  for (std::size_t index = 0; index < modes.size(); ++index) {
    PyObject* flag = PyBool_FromLong(value.isModeEnabled(modes[index]));
    if (!flag) return nullptr;
    PyList_SET_ITEM(result.get(), index, flag);
  }
  return result.release();
}

static PyObject* scenario(PyObject*, PyObject* input) {
  std::vector<Operation> operations;
  if (!parse(input, operations)) return nullptr;
  Modes current;
  Modes saved;
  Object output(PyList_New(0));
  if (!output) return nullptr;
  for (const auto& op : operations) {
    if (op.name == "set") current.setMode(modes[op.mode], op.flag);
    else if (op.name == "clear") current.clearModes();
    else if (op.name == "reset") current = Modes();
    else if (op.name == "save") { const Modes copy(current); saved = copy; }
    else if (op.name == "restore") current = saved;
    else if (op.name == "self_assign") current = current;
    Object state(snapshot(current));
    Object saved_state(snapshot(saved));
    if (!state || !saved_state) return nullptr;
    Object row(Py_BuildValue("{s:O,s:O}", "state", state.get(), "saved", saved_state.get()));
    if (!row) return nullptr;
    if (op.name == "query") {
      Object enabled(PyBool_FromLong(current.isModeEnabled(modes[op.mode])));
      if (!enabled || PyDict_SetItemString(row.get(), "enabled", enabled.get()) < 0)
        return nullptr;
    }
    if (PyList_Append(output.get(), row.get()) < 0) return nullptr;
  }
  return output.release();
}

static PyMethodDef methods[] = {
  {"scenario", scenario, METH_O, "Observe native Modes constructor, copies, queries and mutations."},
  {nullptr, nullptr, 0, nullptr}
};
static PyModuleDef module = {PyModuleDef_HEAD_INIT, "_modes_oracle", nullptr, -1, methods};
PyMODINIT_FUNC PyInit__modes_oracle() {
  Object result(PyModule_Create(&module));
  if (!result ||
      PyModule_AddStringConstant(result.get(), "source_sha256", MODES_SOURCE_SHA256) < 0 ||
      PyModule_AddStringConstant(result.get(), "header_sha256", MODES_HEADER_SHA256) < 0 ||
      PyModule_AddStringConstant(result.get(), "enums_sha256", MODES_ENUMS_SHA256) < 0)
    return nullptr;
  return result.release();
}
