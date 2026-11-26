// Invoke omitted public Context overloads; semantics remain in the pinned DLL.
#include <Python.h>
#include <cstring>
#include <triton/context.hpp>
#include <triton/exceptions.hpp>
#include <triton/pythonObjects.hpp>

using namespace triton::bindings::python;

static PyObject* dispatch(PyObject*, PyObject* args) {
    PyObject *object, *operand;
    unsigned int overload, kind;
    if (!PyArg_ParseTuple(args, "OIIO", &object, &overload, &kind, &operand)) return nullptr;
    if (std::strcmp(Py_TYPE(object)->tp_name, "TritonContext") || Py_TYPE(object)->tp_basicsize != sizeof(TritonContext_Object))
        return PyErr_Format(PyExc_TypeError, "Invalid pinned Context fixture");
    auto& ctx = *PyTritonContext_AsTritonContext(object);
    try {
        auto callback = static_cast<triton::callbacks::callback_e>(kind);
        if (overload == 0 && !std::strcmp(Py_TYPE(operand)->tp_name, "MemoryAccess") && Py_TYPE(operand)->tp_basicsize == sizeof(MemoryAccess_Object))
            ctx.processCallbacks(callback, *PyMemoryAccess_AsMemoryAccess(operand));
        else if (overload == 1 && !std::strcmp(Py_TYPE(operand)->tp_name, "Register") && Py_TYPE(operand)->tp_basicsize == sizeof(Register_Object))
            ctx.processCallbacks(callback, *PyRegister_AsRegister(operand));
        else if (overload == 1 && operand == Py_None) {
            triton::arch::Register invalid;
            ctx.processCallbacks(callback, invalid);
        }
        else if (overload == 2 && operand == Py_None)
            ctx.processCallbacks(callback, ctx.getAstContext()->bv(1, 8));
        else return PyErr_Format(PyExc_TypeError, "Invalid pinned dispatch operand");
        Py_RETURN_NONE;
    }
    catch (const triton::exceptions::Exception& error) { return PyErr_Format(PyExc_TypeError, "%s", error.what()); }
    catch (const std::exception& error) { return PyErr_Format(PyExc_RuntimeError, "%s", error.what()); }
}

static PyMethodDef methods[] = {{"dispatch", dispatch, METH_VARARGS, "Invoke native explicit read callback processing."}, {nullptr, nullptr, 0, nullptr}};
static PyModuleDef module = {PyModuleDef_HEAD_INIT, "_explicit_callback_oracle", nullptr, -1, methods};
PyMODINIT_FUNC PyInit__explicit_callback_oracle() { return PyModule_Create(&module); }
