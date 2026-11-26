// Python omits raw Context clear; delegate both range operations to pinned C++.
#include <Python.h>
#include <cstring>
#include <triton/context.hpp>
#include <triton/exceptions.hpp>
#include <triton/pythonObjects.hpp>

using namespace triton::bindings::python;

static PyObject* range(PyObject*, PyObject* args) {
    PyObject* object;
    const char* operation;
    unsigned long long address, size;
    if (!PyArg_ParseTuple(args, "OsKK", &object, &operation, &address, &size)) return nullptr;
    if (std::strcmp(Py_TYPE(object)->tp_name, "TritonContext") || Py_TYPE(object)->tp_basicsize != sizeof(TritonContext_Object))
        return PyErr_Format(PyExc_TypeError, "Invalid pinned Context fixture");
    auto& ctx = *PyTritonContext_AsTritonContext(object);
    try {
        if (!std::strcmp(operation, "defined")) return PyBool_FromLong(ctx.isConcreteMemoryValueDefined(address, size));
        if (!std::strcmp(operation, "clear")) ctx.clearConcreteMemoryValue(address, size);
        else return PyErr_Format(PyExc_ValueError, "Unknown observer operation");
        Py_RETURN_NONE;
    }
    catch (const triton::exceptions::Exception& error) { return PyErr_Format(PyExc_TypeError, "%s", error.what()); }
}

static PyMethodDef methods[] = {{"range", range, METH_VARARGS, "Invoke a pinned native range operation."}, {nullptr, nullptr, 0, nullptr}};
static PyModuleDef module = {PyModuleDef_HEAD_INIT, "_memory_image_oracle", nullptr, -1, methods};
PyMODINIT_FUNC PyInit__memory_image_oracle() { return PyModule_Create(&module); }
