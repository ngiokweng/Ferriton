// Expose native overloads omitted by the pinned Python binding; never implement their behavior here.
#include <Python.h>
#include <cstring>
#include <triton/context.hpp>
#include <triton/exceptions.hpp>
#include <triton/pythonObjects.hpp>

using namespace triton::bindings::python;

static PyObject* metadata(const triton::arch::Register& reg) {
    return Py_BuildValue("[IsIIIIIi]", reg.getId(), reg.getName().c_str(), reg.getParent(), reg.getBitSize(), reg.getSize(), reg.getHigh(), reg.getLow(), reg.isMutable());
}

static PyObject* query(PyObject*, PyObject* args) {
    PyObject* object;
    const char* operation;
    unsigned int id = 0, parent = 0;
    if (!PyArg_ParseTuple(args, "Os|II", &object, &operation, &id, &parent)) return nullptr;
    if (std::strcmp(Py_TYPE(object)->tp_name, "TritonContext") || Py_TYPE(object)->tp_basicsize != sizeof(TritonContext_Object))
        return PyErr_Format(PyExc_TypeError, "Invalid pinned Context fixture");
    auto& ctx = *PyTritonContext_AsTritonContext(object);
    try {
        if (!std::strcmp(operation, "endian")) return PyLong_FromLong(ctx.getEndianness());
        if (!std::strcmp(operation, "count")) return PyLong_FromLong(ctx.getNumberOfRegisters());
        if (!std::strcmp(operation, "nop")) {
            auto inst = ctx.getNopInstruction();
            return PyBytes_FromStringAndSize(reinterpret_cast<const char*>(inst.getOpcode()), inst.getSize());
        }
        if (!std::strcmp(operation, "register")) return metadata(ctx.getRegister(static_cast<triton::arch::register_e>(id)));
        if (!std::strcmp(operation, "parent")) return metadata(ctx.getParentRegister(static_cast<triton::arch::register_e>(id)));
        if (!std::strcmp(operation, "parent_value")) {
            triton::arch::Register reg(static_cast<triton::arch::register_e>(id), "forged", static_cast<triton::arch::register_e>(parent), 7, 0, true);
            return metadata(ctx.getParentRegister(reg));
        }
        if (!std::strcmp(operation, "classify")) {
            auto reg = static_cast<triton::arch::register_e>(id);
            triton::arch::Register value(reg, "forged", static_cast<triton::arch::register_e>(parent), 7, 0, true);
            return Py_BuildValue("[iiiiii]", ctx.isFlag(reg), ctx.isRegister(reg), ctx.isRegisterValid(reg), ctx.isFlag(value), ctx.isRegister(value), ctx.isRegisterValid(value));
        }
        if (!std::strcmp(operation, "all") || !std::strcmp(operation, "parents")) {
            PyObject* result = PyList_New(0);
            auto append = [&](const triton::arch::Register& reg) {
                PyObject* row = metadata(reg);
                int status = row ? PyList_Append(result, row) : -1;
                Py_XDECREF(row);
                return status;
            };
            if (!std::strcmp(operation, "all")) {
                for (auto& pair : ctx.getAllRegisters()) if (append(pair.second) < 0) { Py_DECREF(result); return nullptr; }
            }
            else for (auto* reg : ctx.getParentRegisters()) if (append(*reg) < 0) { Py_DECREF(result); return nullptr; }
            return result;
        }
        return PyErr_Format(PyExc_ValueError, "Unknown observer operation");
    }
    catch (const triton::exceptions::Exception& error) { return PyErr_Format(PyExc_TypeError, "%s", error.what()); }
}

static PyMethodDef methods[] = {{"query", query, METH_VARARGS, "Call a pinned native architecture query."}, {nullptr, nullptr, 0, nullptr}};
static PyModuleDef module = {PyModuleDef_HEAD_INIT, "_architecture_info_oracle", nullptr, -1, methods};
PyMODINIT_FUNC PyInit__architecture_info_oracle() { return PyModule_Create(&module); }
