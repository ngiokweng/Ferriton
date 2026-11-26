// Expose public C++ taint overloads omitted by the pinned Python binding.
#include <Python.h>
#include <cstring>
#include <triton/context.hpp>
#include <triton/exceptions.hpp>
#include <triton/pythonObjects.hpp>

using namespace triton::bindings::python;

static triton::Context* owner(PyObject* context) {
    if (std::strcmp(Py_TYPE(context)->tp_name, "TritonContext") != 0 ||
        Py_TYPE(context)->tp_basicsize != sizeof(TritonContext_Object)) {
        PyErr_SetString(PyExc_TypeError, "Invalid pinned Context fixture");
        return nullptr;
    }
    return PyTritonContext_AsTritonContext(context);
}

static PyObject* range_query(PyObject*, PyObject* args) {
    PyObject* context;
    unsigned long long address;
    unsigned int size;
    if (!PyArg_ParseTuple(args, "OKI", &context, &address, &size)) return nullptr;
    auto* ctx = owner(context);
    if (!ctx) return nullptr;
    try { return PyBool_FromLong(ctx->isMemoryTainted(address, size)); }
    catch (const triton::exceptions::Exception& error) {
        return PyErr_Format(PyExc_TypeError, "%s", error.what());
    }
}

static PyObject* set_taint(PyObject*, PyObject* args) {
    PyObject* context;
    unsigned int kind;
    int flag;
    if (!PyArg_ParseTuple(args, "OIp", &context, &kind, &flag)) return nullptr;
    auto* ctx = owner(context);
    if (!ctx) return nullptr;
    try {
        triton::arch::OperandWrapper op(triton::arch::Immediate(1, 1));
        if (kind == 1) op = triton::arch::OperandWrapper(ctx->getRegister("r1"));
        else if (kind == 2) op = triton::arch::OperandWrapper(ctx->getRegister("x1"));
        else if (kind == 3) op = triton::arch::OperandWrapper(triton::arch::MemoryAccess(0x1000, 1));
        return PyBool_FromLong(ctx->setTaint(op, flag != 0));
    }
    catch (const triton::exceptions::Exception& error) {
        return PyErr_Format(PyExc_TypeError, "%s", error.what());
    }
}

static PyObject* is_tainted(PyObject*, PyObject* args) {
    PyObject* context;
    unsigned int kind;
    if (!PyArg_ParseTuple(args, "OI", &context, &kind)) return nullptr;
    auto* ctx = owner(context);
    if (!ctx) return nullptr;
    try {
        triton::arch::OperandWrapper op(triton::arch::Immediate(1, 1));
        if (kind == 1) op = triton::arch::OperandWrapper(ctx->getRegister("r0"));
        else if (kind == 2) op = triton::arch::OperandWrapper(ctx->getRegister("x0"));
        else if (kind >= 3) {
            triton::arch::MemoryAccess mem(0x1000 + (kind == 3 ? 4 : 8), kind == 3 ? 4 : 8);
            mem.setBaseRegister(ctx->getRegister(kind == 3 ? "r1" : "x1"));
            op = triton::arch::OperandWrapper(mem);
        }
        return PyBool_FromLong(ctx->isTainted(op));
    }
    catch (const triton::exceptions::Exception& error) {
        return PyErr_Format(PyExc_TypeError, "%s", error.what());
    }
}

static PyMethodDef methods[] = {
    {"range_query", range_query, METH_VARARGS, "Query raw native byte membership."},
    {"set_taint", set_taint, METH_VARARGS, "Set taint through native OperandWrapper dispatch."},
    {"is_tainted", is_tainted, METH_VARARGS, "Query native OperandWrapper dispatch."},
    {nullptr, nullptr, 0, nullptr}
};
static PyModuleDef module = {PyModuleDef_HEAD_INIT, "_context_taint_oracle", nullptr, -1, methods};
PyMODINIT_FUNC PyInit__context_taint_oracle() { return PyModule_Create(&module); }
