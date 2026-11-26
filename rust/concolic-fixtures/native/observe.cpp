// Observe public C++ overloads that the pinned Python module does not expose.
#include <Python.h>
#include <cstring>
#include <triton/context.hpp>
#include <triton/exceptions.hpp>
#include <triton/pythonObjects.hpp>

using namespace triton::bindings::python;

static PyObject* counts(PyObject*, PyObject* args) {
    PyObject* context;
    unsigned long long start, end;
    unsigned int thread;
    if (!PyArg_ParseTuple(args, "OKKI", &context, &start, &end, &thread)) return nullptr;
    if (std::strcmp(Py_TYPE(context)->tp_name, "TritonContext") != 0 ||
        Py_TYPE(context)->tp_basicsize != sizeof(TritonContext_Object))
        return PyErr_Format(PyExc_TypeError, "Invalid pinned Context fixture");
    try {
        auto* owner = PyTritonContext_AsTritonContext(context);
        return Py_BuildValue("(KKK)", static_cast<unsigned long long>(owner->getSizeOfPathConstraints()),
            static_cast<unsigned long long>(owner->getPathConstraints(start, end).size()),
            static_cast<unsigned long long>(owner->getPathConstraintsOfThread(thread).size()));
    }
    catch (const triton::exceptions::Exception& error) {
        return PyErr_Format(PyExc_TypeError, "%s", error.what());
    }
}

static PyMethodDef methods[] = {
    {"counts", counts, METH_VARARGS, "Observe native path counts, ranges and thread filters."},
    {nullptr, nullptr, 0, nullptr}
};
static PyModuleDef module = {PyModuleDef_HEAD_INIT, "_concolic_oracle", nullptr, -1, methods};
PyMODINIT_FUNC PyInit__concolic_oracle() { return PyModule_Create(&module); }
