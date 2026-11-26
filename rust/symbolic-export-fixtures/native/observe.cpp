// Length-aware observation of pinned C++ lifters, bypassing the Python argument-parser defect.
#include <Python.h>
#include <cstring>
#include <sstream>
#include <triton/context.hpp>
#include <triton/exceptions.hpp>
#include <triton/pythonObjects.hpp>

using namespace triton::bindings::python;

static bool expression_type(PyObject* object) {
    return std::strcmp(Py_TYPE(object)->tp_name, "SymbolicExpression") == 0 &&
        Py_TYPE(object)->tp_basicsize == sizeof(SymbolicExpression_Object);
}

static PyObject* export_expression(PyObject*, PyObject* args) {
    PyObject *context, *expression;
    int python, assertions, comments;
    if (!PyArg_ParseTuple(args, "OOppp", &context, &expression, &python, &assertions, &comments))
        return nullptr;
    // Fixtures supply exact objects from the pinned extension; validate their layout before macros.
    if (std::strcmp(Py_TYPE(context)->tp_name, "TritonContext") != 0 ||
        Py_TYPE(context)->tp_basicsize != sizeof(TritonContext_Object) ||
        (expression != Py_None && !expression_type(expression)))
        return PyErr_Format(PyExc_TypeError, "Invalid pinned native export fixture objects");
    try {
        std::ostringstream stream;
        auto* owner = PyTritonContext_AsTritonContext(context);
        auto value = expression == Py_None ? triton::engines::symbolic::SharedSymbolicExpression{} :
            PySymbolicExpression_AsSymbolicExpression(expression);
        if (python) owner->liftToPython(stream, value, comments != 0);
        else owner->liftToSMT(stream, value, assertions != 0, comments != 0);
        const auto text = stream.str();
        return PyUnicode_FromStringAndSize(text.data(), static_cast<Py_ssize_t>(text.size()));
    }
    catch (const triton::exceptions::Exception& error) {
        return PyErr_Format(PyExc_TypeError, "%s", error.what());
    }
}

static PyObject* metadata(PyObject*, PyObject* args) {
    PyObject *expression, *comment, *disassembly;
    if (!PyArg_ParseTuple(args, "OUU", &expression, &comment, &disassembly)) return nullptr;
    if (!expression_type(expression)) return PyErr_Format(PyExc_TypeError, "Invalid pinned native expression");
    Py_ssize_t comment_size, disassembly_size;
    const auto* comment_text = PyUnicode_AsUTF8AndSize(comment, &comment_size);
    if (!comment_text) return nullptr;
    const auto* disassembly_text = PyUnicode_AsUTF8AndSize(disassembly, &disassembly_size);
    if (!disassembly_text) return nullptr;
    auto& value = PySymbolicExpression_AsSymbolicExpression(expression);
    value->setComment(std::string(comment_text, static_cast<size_t>(comment_size)));
    value->writeBackDisassembly(std::string(disassembly_text, static_cast<size_t>(disassembly_size)));
    Py_RETURN_NONE;
}

static PyMethodDef methods[] = {
    {"export_expression", export_expression, METH_VARARGS, "Return full pinned C++ Python/SMT output for fixture objects."},
    {"metadata", metadata, METH_VARARGS, "Set length-aware native comment/disassembly fixture metadata."},
    {nullptr, nullptr, 0, nullptr}
};
static PyModuleDef module = {PyModuleDef_HEAD_INIT, "_symbolic_export_oracle", nullptr, -1, methods};
PyMODINIT_FUNC PyInit__symbolic_export_oracle() { return PyModule_Create(&module); }
