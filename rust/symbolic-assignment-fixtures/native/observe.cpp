// Expose the pinned Context raw-range overload omitted by its Python binding.
#include <Python.h>
#include <cstring>
#include <triton/context.hpp>
#include <triton/exceptions.hpp>
#include <triton/pythonObjects.hpp>

using namespace triton::bindings::python;

static PyObject* range_query(PyObject*, PyObject* args) {
    PyObject* context;
    unsigned long long address;
    unsigned int size;
    if (!PyArg_ParseTuple(args, "OKI", &context, &address, &size)) return nullptr;
    if (std::strcmp(Py_TYPE(context)->tp_name, "TritonContext") != 0 ||
        Py_TYPE(context)->tp_basicsize != sizeof(TritonContext_Object)) {
        return PyErr_Format(PyExc_TypeError, "Invalid pinned Context fixture");
    }
    try {
        return PyBool_FromLong(PyTritonContext_AsTritonContext(context)->isMemorySymbolized(address, size));
    }
    catch (const triton::exceptions::Exception& error) {
        return PyErr_Format(PyExc_TypeError, "%s", error.what());
    }
}

static PyMethodDef methods[] = {
    {"range_query", range_query, METH_VARARGS, "Query native symbolic byte membership."},
    {nullptr, nullptr, 0, nullptr}
};
static PyModuleDef module = {PyModuleDef_HEAD_INIT, "_symbolic_assignment_oracle", nullptr, -1, methods};
PyMODINIT_FUNC PyInit__symbolic_assignment_oracle() { return PyModule_Create(&module); }
