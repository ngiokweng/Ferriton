// Expose omitted public methods; all lifecycle behavior belongs to pinned Triton.
#include <Python.h>
#include <cstring>
#include <triton/context.hpp>
#include <triton/exceptions.hpp>
#include <triton/pythonObjects.hpp>

using namespace triton::bindings::python;

static PyObject* control(PyObject*, PyObject* args) {
    PyObject* object;
    const char* operation;
    unsigned int mode = 0;
    if (!PyArg_ParseTuple(args, "Os|I", &object, &operation, &mode)) return nullptr;
    if (std::strcmp(Py_TYPE(object)->tp_name, "TritonContext") || Py_TYPE(object)->tp_basicsize != sizeof(TritonContext_Object))
        return PyErr_Format(PyExc_TypeError, "Invalid pinned Context fixture");
    auto& ctx = *PyTritonContext_AsTritonContext(object);
    try {
        if (!std::strcmp(operation, "remove")) ctx.removeEngines();
        else if (!std::strcmp(operation, "init")) ctx.initEngines();
        else if (!std::strcmp(operation, "clear")) ctx.clearArchitecture();
        else if (!std::strcmp(operation, "mode")) return PyLong_FromLong(ctx.getAstRepresentationMode());
        else if (!std::strcmp(operation, "setmode")) ctx.setAstRepresentationMode(static_cast<triton::ast::representations::mode_e>(mode));
        else if (!std::strcmp(operation, "build")) {
            triton::arch::BasicBlock block;
            return PyLong_FromLong(ctx.buildSemantics(block));
        }
        else return PyErr_Format(PyExc_ValueError, "Unknown observer operation");
        Py_RETURN_NONE;
    }
    catch (const triton::exceptions::Exception& error) { return PyErr_Format(PyExc_TypeError, "%s", error.what()); }
    catch (const std::exception& error) { return PyErr_Format(PyExc_RuntimeError, "%s", error.what()); }
}

static PyMethodDef methods[] = {{"control", control, METH_VARARGS, "Invoke a public pinned Context method."}, {nullptr, nullptr, 0, nullptr}};
static PyModuleDef module = {PyModuleDef_HEAD_INIT, "_engine_lifecycle_oracle", nullptr, -1, methods};
PyMODINIT_FUNC PyInit__engine_lifecycle_oracle() { return PyModule_Create(&module); }
