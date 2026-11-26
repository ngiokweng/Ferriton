// The pinned Python binding omits Context::setConcreteState and sparse-memory access.
#include <Python.h>
#include <cstring>
#include <triton/context.hpp>
#include <triton/exceptions.hpp>
#include <triton/pythonObjects.hpp>

using namespace triton::bindings::python;

struct ContextAccess : triton::Context {
    static triton::arch::Architecture& architecture(triton::Context& context) {
        // A protected inherited member pointer still applies to the actual base object.
        return context.*(&ContextAccess::arch);
    }
};

static bool valid(PyObject* context) {
    return std::strcmp(Py_TYPE(context)->tp_name, "TritonContext") == 0 &&
        Py_TYPE(context)->tp_basicsize == sizeof(TritonContext_Object);
}

static PyObject* assign(PyObject*, PyObject* args) {
    PyObject *destination, *source;
    if (!PyArg_ParseTuple(args, "OO", &destination, &source)) return nullptr;
    if (!valid(destination) || !valid(source)) return PyErr_Format(PyExc_TypeError, "Invalid pinned Context fixture");
    try {
        PyTritonContext_AsTritonContext(destination)->setConcreteState(ContextAccess::architecture(*PyTritonContext_AsTritonContext(source)));
        Py_RETURN_NONE;
    }
    catch (const triton::exceptions::Exception& error) { return PyErr_Format(PyExc_TypeError, "%s", error.what()); }
}

static PyObject* memory(PyObject*, PyObject* context) {
    if (!valid(context)) return PyErr_Format(PyExc_TypeError, "Invalid pinned Context fixture");
    try {
        PyObject* result = PyList_New(0);
        for (auto& entry : PyTritonContext_AsTritonContext(context)->getConcreteMemory()) {
            PyObject* row = Py_BuildValue("(KI)", entry.first, entry.second);
            if (!row || PyList_Append(result, row) < 0) { Py_XDECREF(row); Py_DECREF(result); return nullptr; }
            Py_DECREF(row);
        }
        return result;
    }
    catch (const triton::exceptions::Exception& error) { return PyErr_Format(PyExc_TypeError, "%s", error.what()); }
}

static PyObject* exclusive(PyObject*, PyObject* args) {
    PyObject* context;
    unsigned long long address;
    unsigned int size;
    int tag = -1;
    if (!PyArg_ParseTuple(args, "OKI|i", &context, &address, &size, &tag)) return nullptr;
    if (!valid(context)) return PyErr_Format(PyExc_TypeError, "Invalid pinned Context fixture");
    try {
        auto& owner = ContextAccess::architecture(*PyTritonContext_AsTritonContext(context));
        triton::arch::MemoryAccess access(address, size);
        if (tag != -1) owner.setMemoryExclusiveTag(access, tag != 0);
        return PyBool_FromLong(owner.isMemoryExclusive(access));
    }
    catch (const triton::exceptions::Exception& error) { return PyErr_Format(PyExc_TypeError, "%s", error.what()); }
}

static PyMethodDef methods[] = {
    {"assign", assign, METH_VARARGS, "Copy the native physical state and concretize bindings."},
    {"memory", memory, METH_O, "Snapshot native sparse physical memory."},
    {"exclusive", exclusive, METH_VARARGS, "Query or set native exclusive tags."},
    {nullptr, nullptr, 0, nullptr}
};
static PyModuleDef module = {PyModuleDef_HEAD_INIT, "_concrete_state_oracle", nullptr, -1, methods};
PyMODINIT_FUNC PyInit__concrete_state_oracle() { return PyModule_Create(&module); }
