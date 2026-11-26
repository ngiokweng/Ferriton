// Access protected members through a legal pointer-to-member, without layout casts.
// All IR behavior is executed by the unchanged pinned native DLL.
#include <Python.h>
#include <cstring>
#include <triton/context.hpp>
#include <triton/exceptions.hpp>
#include <triton/pythonObjects.hpp>

using namespace triton::bindings::python;

struct BuilderAccess : triton::Context {
    static auto member() { return &BuilderAccess::irBuilder; }
};

static PyObject* control(PyObject*, PyObject* args) {
    PyObject *object, *instruction;
    const char* operation;
    if (!PyArg_ParseTuple(args, "OOs", &object, &instruction, &operation)) return nullptr;
    if (std::strcmp(Py_TYPE(object)->tp_name, "TritonContext") || Py_TYPE(object)->tp_basicsize != sizeof(TritonContext_Object))
        return PyErr_Format(PyExc_TypeError, "Invalid pinned Context fixture");
    auto& ctx = *PyTritonContext_AsTritonContext(object);
    try {
        auto* builder = ctx.*BuilderAccess::member();
        if (!builder) {
            // Use the Context's public guard rather than dereference a missing builder.
            triton::arch::BasicBlock empty;
            ctx.buildSemantics(empty);
        }
        if (!std::strcmp(operation, "block") && !std::strcmp(Py_TYPE(instruction)->tp_name, "BasicBlock") && Py_TYPE(instruction)->tp_basicsize == sizeof(BasicBlock_Object))
            return PyLong_FromLong(builder->buildSemantics(*PyBasicBlock_AsBasicBlock(instruction)));
        if (std::strcmp(Py_TYPE(instruction)->tp_name, "Instruction") || Py_TYPE(instruction)->tp_basicsize != sizeof(Instruction_Object))
            return PyErr_Format(PyExc_TypeError, "Invalid pinned instruction fixture");
        auto& inst = *PyInstruction_AsInstruction(instruction);
        if (!std::strcmp(operation, "pre")) builder->preIrInit(inst);
        else if (!std::strcmp(operation, "post")) builder->postIrInit(inst);
        else if (!std::strcmp(operation, "build")) return PyLong_FromLong(builder->buildSemantics(inst));
        else return PyErr_Format(PyExc_ValueError, "Unknown builder operation");
        Py_RETURN_NONE;
    }
    catch (const triton::exceptions::Exception& error) { return PyErr_Format(PyExc_TypeError, "%s", error.what()); }
    catch (const std::exception& error) { return PyErr_Format(PyExc_RuntimeError, "%s", error.what()); }
}

static PyObject* seed(PyObject*, PyObject* args) {
    PyObject *instruction, *reg, *constant, *symbolic, *memory;
    unsigned int shape;
    if (!PyArg_ParseTuple(args, "OOOOOI", &instruction, &reg, &constant, &symbolic, &memory, &shape)) return nullptr;
    auto& inst = *PyInstruction_AsInstruction(instruction);
    auto& r = *PyRegister_AsRegister(reg);
    auto c = PyAstNode_AsAstNode(constant);
    auto s = PyAstNode_AsAstNode(symbolic);
    auto mem = *PyMemoryAccess_AsMemoryAccess(memory);
    triton::arch::Immediate imm(5, r.getSize());
    inst.setReadRegister(r, s);
    inst.setWrittenRegister(r, c);
    inst.setReadImmediate(imm, c);
    inst.setLoadAccess(mem, s);
    // Distinct operand keys avoid native shared_ptr ordering in repeated recordings.
    mem.setAddress(0x1080);
    inst.setStoreAccess(mem, c);
    inst.setUndefinedRegister(r);
    for (unsigned int i = 0; i < 3; ++i) {
        mem.setAddress(0x1000 + 16 * i);
        mem.setLeaAst(i == 0 ? c : i == 1 ? s : nullptr);
        inst.operands.emplace_back(mem);
    }
    if (shape == 2) {
        triton::arch::Register empty;
        inst.setReadRegister(empty, nullptr);
    }
    inst.setConditionTaken(true);
    inst.setTaint(shape == 1);
    Py_RETURN_NONE;
}

static PyObject* mark(PyObject*, PyObject* args) {
    PyObject* expression;
    int tainted;
    if (!PyArg_ParseTuple(args, "Op", &expression, &tainted)) return nullptr;
    PySymbolicExpression_AsSymbolicExpression(expression)->isTainted = tainted != 0;
    Py_RETURN_NONE;
}

static PyMethodDef methods[] = {{"control", control, METH_VARARGS, "Invoke a pinned IR-builder entry point."}, {"seed", seed, METH_VARARGS, "Seed stale effects through native public methods."}, {"mark", mark, METH_VARARGS, "Set the native public expression taint flag."}, {nullptr, nullptr, 0, nullptr}};
static PyModuleDef module = {PyModuleDef_HEAD_INIT, "_ir_builder_oracle", nullptr, -1, methods};
PyMODINIT_FUNC PyInit__ir_builder_oracle() { return PyModule_Create(&module); }
