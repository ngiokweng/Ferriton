// Python does not expose mutable instruction types, operands or lane metadata.
// Use the pinned public C++ API for prepared-form characterization.
#include <Python.h>
#include <cstring>
#include <triton/pythonObjects.hpp>
#include <triton/exceptions.hpp>

using namespace triton::bindings::python;

static PyObject* prepare(PyObject*, PyObject* args) {
    PyObject *object;
    unsigned int kind, flags;
    int shift, vas, lane;
    if (!PyArg_ParseTuple(args, "OIIiii", &object, &kind, &flags, &shift, &vas, &lane)) return nullptr;
    if (std::strcmp(Py_TYPE(object)->tp_name, "Instruction") || Py_TYPE(object)->tp_basicsize != sizeof(Instruction_Object))
        return PyErr_Format(PyExc_TypeError, "Invalid pinned form instruction");
    try {
        auto& inst = *PyInstruction_AsInstruction(object);
        if (kind) inst.setType(kind);
        if (flags < 2) inst.setUpdateFlag(flags != 0);
        if (shift >= 0 && inst.operands.size() > 1) {
            auto& operand = inst.operands.back();
            if (operand.getType() == triton::arch::OP_IMM) operand.getImmediate().setShiftValue(shift);
            if (operand.getType() == triton::arch::OP_REG) operand.getRegister().setShiftValue(shift);
        }
        if (vas >= 0 && !inst.operands.empty()) inst.operands[0].getRegister().setVASType(static_cast<triton::arch::arm::vas_e>(vas));
        if (lane >= 0 && inst.operands.size() > 1) inst.operands[1].getRegister().setVectorIndex(lane);
        Py_RETURN_NONE;
    } catch (const triton::exceptions::Exception& error) { return PyErr_Format(PyExc_TypeError, "%s", error.what()); }
      catch (const std::exception& error) { return PyErr_Format(PyExc_RuntimeError, "%s", error.what()); }
}

static PyObject* metadata(PyObject*, PyObject* object) {
    if (std::strcmp(Py_TYPE(object)->tp_name, "Instruction") || Py_TYPE(object)->tp_basicsize != sizeof(Instruction_Object))
        return PyErr_Format(PyExc_TypeError, "Invalid pinned form instruction");
    auto& inst = *PyInstruction_AsInstruction(object);
    PyObject* output = PyList_New(0);
    for (auto& operand : inst.operands) {
        if (operand.getType() == triton::arch::OP_REG) {
            auto& reg = operand.getRegister();
            PyObject* row = Py_BuildValue("(IIIii)", reg.getId(), reg.getBitSize(), reg.getVASType(), reg.getVectorIndex(), reg.isSubtracted());
            PyList_Append(output, row); Py_DECREF(row);
        }
    }
    return output;
}

static PyObject* amend(PyObject*, PyObject* args) {
    PyObject *object, *replacement;
    int index, vas, shift, condition;
    if (!PyArg_ParseTuple(args, "OiOiii", &object, &index, &replacement, &vas, &shift, &condition)) return nullptr;
    if (std::strcmp(Py_TYPE(object)->tp_name, "Instruction") || Py_TYPE(object)->tp_basicsize != sizeof(Instruction_Object))
        return PyErr_Format(PyExc_TypeError, "Invalid pinned form instruction");
    try {
        auto& inst = *PyInstruction_AsInstruction(object);
        if (condition >= 0) inst.setCodeCondition(static_cast<triton::arch::arm::condition_e>(condition));
        if (replacement != Py_None) {
            triton::arch::OperandWrapper operand(triton::arch::Immediate(0, 4));
            if (!std::strcmp(Py_TYPE(replacement)->tp_name, "Register")) operand = triton::arch::OperandWrapper(*PyRegister_AsRegister(replacement));
            else if (!std::strcmp(Py_TYPE(replacement)->tp_name, "Immediate")) operand = triton::arch::OperandWrapper(*PyImmediate_AsImmediate(replacement));
            else if (!std::strcmp(Py_TYPE(replacement)->tp_name, "MemoryAccess")) operand = triton::arch::OperandWrapper(*PyMemoryAccess_AsMemoryAccess(replacement));
            else return PyErr_Format(PyExc_TypeError, "Invalid prepared operand");
            if (index == static_cast<int>(inst.operands.size())) inst.operands.push_back(operand);
            else inst.operands.at(index) = operand;
        }
        if (vas >= 0) inst.operands.at(index).getRegister().setVASType(static_cast<triton::arch::arm::vas_e>(vas));
        if (shift >= 0) inst.operands.at(index).getRegister().setShiftType(static_cast<triton::arch::arm::shift_e>(shift));
        Py_RETURN_NONE;
    } catch (const triton::exceptions::Exception& error) { return PyErr_Format(PyExc_TypeError, "%s", error.what()); }
      catch (const std::exception& error) { return PyErr_Format(PyExc_RuntimeError, "%s", error.what()); }
}

static PyMethodDef methods[] = {{"prepare", prepare, METH_VARARGS, "Apply prepared instruction metadata through pinned public APIs."}, {"amend", amend, METH_VARARGS, "Apply prepared operand and condition changes through pinned public APIs."}, {"metadata", metadata, METH_O, "Read lane/subtraction metadata hidden by Python."}, {nullptr, nullptr, 0, nullptr}};
static PyModuleDef module = {PyModuleDef_HEAD_INIT, "_arm_instruction_forms_oracle", nullptr, -1, methods};
PyMODINIT_FUNC PyInit__arm_instruction_forms_oracle() { return PyModule_Create(&module); }
