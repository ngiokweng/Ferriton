// Expose allocation identities independently of DOT output for process-independent comparison.
#include <Python.h>
#include <cstring>
#include <sstream>
#include <triton/ast.hpp>
#include <triton/context.hpp>
#include <triton/pythonObjects.hpp>

using namespace triton::bindings::python;

static PyObject* identities(PyObject*, PyObject* args) {
    PyObject* object;
    if (!PyArg_ParseTuple(args, "O", &object)) return nullptr;
    if (std::strcmp(Py_TYPE(object)->tp_name, "AstNode") != 0 ||
        Py_TYPE(object)->tp_basicsize != sizeof(AstNode_Object))
        return PyErr_Format(PyExc_TypeError, "Invalid pinned native AST fixture");
    try {
        auto nodes = triton::ast::childrenExtraction(PyAstNode_AsAstNode(object), true, false);
        auto* result = PyList_New(static_cast<Py_ssize_t>(nodes.size()));
        if (!result) return nullptr;
        for (size_t index = 0; index < nodes.size(); ++index) {
            auto* value = PyLong_FromSize_t(reinterpret_cast<size_t>(nodes[index].get()));
            if (!value) { Py_DECREF(result); return nullptr; }
            PyList_SET_ITEM(result, static_cast<Py_ssize_t>(index), value);
        }
        return result;
    } catch (const triton::exceptions::Exception& error) {
        return PyErr_Format(PyExc_TypeError, "%s", error.what());
    }
}

static PyObject* null_ast(PyObject*, PyObject* args) {
    PyObject* context;
    if (!PyArg_ParseTuple(args, "O", &context)) return nullptr;
    if (std::strcmp(Py_TYPE(context)->tp_name, "TritonContext") != 0 ||
        Py_TYPE(context)->tp_basicsize != sizeof(TritonContext_Object))
        return PyErr_Format(PyExc_TypeError, "Invalid pinned native Context fixture");
    try {
        std::ostringstream stream;
        PyTritonContext_AsTritonContext(context)->liftToDot(stream, triton::ast::SharedAbstractNode{});
        const auto text = stream.str();
        return PyUnicode_FromStringAndSize(text.data(), static_cast<Py_ssize_t>(text.size()));
    } catch (const triton::exceptions::Exception& error) {
        return PyErr_Format(PyExc_TypeError, "%s", error.what());
    }
}

static PyObject* null_expression(PyObject*, PyObject* args) {
    PyObject* context;
    if (!PyArg_ParseTuple(args, "O", &context)) return nullptr;
    if (std::strcmp(Py_TYPE(context)->tp_name, "TritonContext") != 0 ||
        Py_TYPE(context)->tp_basicsize != sizeof(TritonContext_Object))
        return PyErr_Format(PyExc_TypeError, "Invalid pinned native Context fixture");
    try {
        std::ostringstream stream;
        PyTritonContext_AsTritonContext(context)->liftToDot(stream, triton::engines::symbolic::SharedSymbolicExpression{});
        const auto text = stream.str();
        return PyUnicode_FromStringAndSize(text.data(), static_cast<Py_ssize_t>(text.size()));
    } catch (const triton::exceptions::Exception& error) {
        return PyErr_Format(PyExc_TypeError, "%s", error.what());
    }
}

static PyObject* export_dot(PyObject*, PyObject* args) {
    PyObject *context, *value;
    int expression;
    if (!PyArg_ParseTuple(args, "OOp", &context, &value, &expression)) return nullptr;
    if (std::strcmp(Py_TYPE(context)->tp_name, "TritonContext") != 0 ||
        Py_TYPE(context)->tp_basicsize != sizeof(TritonContext_Object) ||
        (expression && (std::strcmp(Py_TYPE(value)->tp_name, "SymbolicExpression") != 0 || Py_TYPE(value)->tp_basicsize != sizeof(SymbolicExpression_Object))) ||
        (!expression && (std::strcmp(Py_TYPE(value)->tp_name, "AstNode") != 0 || Py_TYPE(value)->tp_basicsize != sizeof(AstNode_Object))))
        return PyErr_Format(PyExc_TypeError, "Invalid pinned native DOT fixture objects");
    try {
        std::ostringstream stream;
        auto* owner = PyTritonContext_AsTritonContext(context);
        if (expression) owner->liftToDot(stream, PySymbolicExpression_AsSymbolicExpression(value));
        else owner->liftToDot(stream, PyAstNode_AsAstNode(value));
        const auto text = stream.str();
        return PyUnicode_FromStringAndSize(text.data(), static_cast<Py_ssize_t>(text.size()));
    } catch (const triton::exceptions::Exception& error) {
        return PyErr_Format(PyExc_TypeError, "%s", error.what());
    }
}

static PyMethodDef methods[] = {
    {"identities", identities, METH_VARARGS, "Return raw AST addresses in native graph traversal order."},
    {"null_ast", null_ast, METH_VARARGS, "Observe the defined native null-AST error."},
    {"null_expression", null_expression, METH_VARARGS, "Observe the defined native null-expression error."},
    {"export_dot", export_dot, METH_VARARGS, "Return length-aware native DOT text for a graph or expression."},
    {nullptr, nullptr, 0, nullptr}
};
static PyModuleDef module = {PyModuleDef_HEAD_INIT, "_dot_oracle", nullptr, -1, methods};
PyMODINIT_FUNC PyInit__dot_oracle() { return PyModule_Create(&module); }
