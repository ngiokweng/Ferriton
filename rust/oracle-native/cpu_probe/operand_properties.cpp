// Characterization-only transport: all property behavior comes from pinned Triton.
#define PY_SSIZE_T_CLEAN
#include <Python.h>
#include <triton/armOperandProperties.hpp>
#include <cstdint>
#include <exception>
#include <memory>
#include <sstream>
#include <string>

using triton::arch::arm::ArmOperandProperties;

static void state(std::ostream& out, const ArmOperandProperties& value) {
  out << "{\"shift_type\":" << value.getShiftType()
      << ",\"shift_immediate\":" << value.getShiftImmediate()
      << ",\"shift_register\":" << value.getShiftRegister()
      << ",\"extend_type\":" << value.getExtendType()
      << ",\"extend_size\":" << value.getExtendSize()
      << ",\"vas_type\":" << value.getVASType()
      << ",\"vas_name\":\"" << value.getVASName()
      << "\",\"vas_size\":" << value.getVASSize()
      << ",\"vector_index\":" << value.getVectorIndex()
      << ",\"subtracted\":" << (value.isSubtracted() ? "true" : "false") << '}';
}

static PyObject* scenario(PyObject*, PyObject* args) {
  const char* data = nullptr;
  Py_ssize_t size = 0;
  if (!PyArg_ParseTuple(args, "s#", &data, &size)) return nullptr;
  try {
    ArmOperandProperties value;
    ArmOperandProperties saved;
    std::istringstream stream(std::string(data, static_cast<std::size_t>(size)));
    std::ostringstream output;
    output << '[';
    bool first = true;
    std::string command;
    while (std::getline(stream, command, ';')) {
      if (!first) output << ',';
      first = false;
      std::istringstream operation(command);
      std::string name;
      std::int64_t number = 0;
      operation >> name >> number;
      std::string error;
      try {
        if (name == "shift_type")
          value.setShiftType(static_cast<triton::arch::arm::shift_e>(number));
        else if (name == "shift_immediate")
          value.setShiftValue(static_cast<triton::uint32>(number));
        else if (name == "shift_register")
          value.setShiftValue(static_cast<triton::arch::register_e>(number));
        else if (name == "extend_type")
          value.setExtendType(static_cast<triton::arch::arm::extend_e>(number));
        else if (name == "extended_size")
          value.setExtendedSize(static_cast<triton::uint32>(number));
        else if (name == "vas_type")
          value.setVASType(static_cast<triton::arch::arm::vas_e>(number));
        else if (name == "vector_index")
          value.setVectorIndex(static_cast<triton::sint32>(number));
        else if (name == "subtracted")
          value.setSubtracted(number != 0);
        else if (name == "save") {
          // Exercise copy construction, then assignment into the saved object.
          const ArmOperandProperties copy(value);
          saved = copy;
        }
        else if (name == "restore") value = saved;
        else if (name == "reset") value = ArmOperandProperties();
        else if (name != "snapshot") {
          PyErr_SetString(PyExc_ValueError, "invalid oracle command");
          return nullptr;
        }
      }
      catch (const std::exception& exception) { error = exception.what(); }
      output << "{\"state\":";
      state(output, value);
      if (!error.empty()) output << ",\"error\":\"" << error << '"';
      output << '}';
    }
    output << ']';
    const auto result = output.str();
    return PyUnicode_FromStringAndSize(result.data(), static_cast<Py_ssize_t>(result.size()));
  }
  catch (const std::exception& exception) {
    PyErr_SetString(PyExc_RuntimeError, exception.what());
    return nullptr;
  }
}

static PyMethodDef methods[] = {
  {"scenario", scenario, METH_VARARGS, "Call the pinned native ARM property class."},
  {nullptr, nullptr, 0, nullptr}
};
static PyModuleDef module = {
  PyModuleDef_HEAD_INIT, "_arm_operand_oracle", nullptr, -1, methods
};

PyMODINIT_FUNC PyInit__arm_operand_oracle() {
  PyObject* result = PyModule_Create(&module);
  if (!result) return nullptr;
  if (PyModule_AddStringConstant(result, "source_sha256", OPERAND_SOURCE_SHA256) < 0 ||
      PyModule_AddStringConstant(result, "header_sha256", OPERAND_HEADER_SHA256) < 0 ||
      PyModule_AddStringConstant(result, "enums_sha256", OPERAND_ENUMS_SHA256) < 0) {
    Py_DECREF(result);
    return nullptr;
  }
  return result;
}
