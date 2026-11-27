// Observe length-aware C++ streams directly; Python's Unicode seam cannot carry invalid UTF-8.
#define PY_SSIZE_T_CLEAN
#include <Python.h>
#include <sstream>
#include <map>
#include <triton/context.hpp>
#include <triton/basicBlock.hpp>
#include <triton/pathConstraint.hpp>

static void field(PyObject* result, const char* name, const std::string& bytes) {
    auto* value = PyBytes_FromStringAndSize(bytes.data(), static_cast<Py_ssize_t>(bytes.size()));
    if (value) { PyDict_SetItemString(result, name, value); Py_DECREF(value); }
}
template<class T> static std::string stream(T&& value) {
    std::ostringstream output; output << value; return output.str();
}

static std::string snapshot(triton::Context& owner, char event) {
    std::ostringstream output; output << event << '\n';
    for (const auto& item : owner.getSymbolicVariables()) {
        const auto& variable = item.second;
        const auto& alias = variable->getAlias();
        output << "v:" << item.first << ':' << variable->getType() << ':'
               << variable->getOrigin() << ':' << alias.size() << ':' << alias << '\n';
    }
    const auto live = owner.getSymbolicExpressions();
    std::map<triton::usize, triton::engines::symbolic::SharedSymbolicExpression> ordered(live.begin(), live.end());
    for (const auto& item : ordered) {
        const auto& comment = item.second->getComment();
        output << "e:" << item.first << ':' << comment.size() << ':' << comment << '\n';
    }
    output << ".\n"; return output.str();
}

static PyObject* observe(PyObject*, PyObject* args) {
    const char* data; Py_ssize_t size; unsigned mode, family;
    if (!PyArg_ParseTuple(args, "y#II", &data, &size, &mode, &family)) return nullptr;
    try {
        const std::string bytes(data, static_cast<size_t>(size));
        triton::Context owner(triton::arch::ARCH_AARCH64);
        auto ast = owner.getAstContext(); ast->setRepresentationMode(static_cast<triton::ast::representations::mode_e>(mode));
        auto* result = PyDict_New();
        if (family == 0) {
            auto node = ast->string(bytes);
            field(result, "payload", static_cast<triton::ast::StringNode*>(node.get())->getString());
            field(result, "text", stream(node));
            field(result, "hash", stream(node->getHash()));
            field(result, "copy", stream(triton::ast::newInstance(node.get())));
        } else if (family == 1) {
            auto variable = owner.newSymbolicVariable(8);
            variable->setAlias(bytes); variable->setComment(bytes);
            auto node = ast->variable(variable);
            field(result, "alias", variable->getAlias());
            field(result, "comment", variable->getComment());
            field(result, "variable", stream(variable));
            field(result, "node", stream(node));
            field(result, "declaration", stream(ast->declare(node)));
            field(result, "forall", stream(ast->forall(std::vector<triton::ast::SharedAbstractNode>{node}, ast->equal(node, node))));
        } else if (family == 2) {
            auto node = ast->bv(42, 8);
            auto expression = owner.newSymbolicExpression(node, bytes);
            expression->writeBackDisassembly(bytes);
            field(result, "comment", expression->getComment());
            field(result, "disassembly", expression->getDisassembly());
            field(result, "formatted", expression->getFormattedExpression());
            field(result, "formatted_comment", expression->getFormattedComment());
            triton::engines::symbolic::SymbolicExpression copy(*expression);
            field(result, "copy_disassembly", copy.getDisassembly());
            field(result, "copy_comment", copy.getComment());
            std::ostringstream python, smt;
            owner.liftToPython(python, expression, true);
            owner.liftToSMT(smt, expression, false, true);
            field(result, "python", python.str()); field(result, "smt", smt.str());
        } else if (family == 3) {
            triton::arch::Instruction instruction;
            instruction.setAddress(0x4000); instruction.setDisassembly(bytes);
            auto expression = owner.newSymbolicExpression(ast->bv(42, 8));
            instruction.addSymbolicExpression(expression);
            field(result, "instruction", stream(instruction));
            field(result, "disassembly", instruction.getDisassembly());
            field(result, "writeback", expression->getDisassembly());
            triton::arch::BasicBlock block; block.add(instruction); block.add(instruction);
            field(result, "block", stream(block));
            triton::arch::Instruction copy(instruction);
            field(result, "copy", stream(copy));
        } else if (family == 4) {
            triton::engines::symbolic::PathConstraint path;
            path.setComment(bytes);
            auto copy = path; path.setComment("changed");
            field(result, "copy", copy.getComment()); field(result, "original", path.getComment());
        } else if (family == 5) {
            auto node = ast->string(bytes);
            std::ostringstream dot; owner.liftToDot(dot, node);
            auto text = dot.str();
            const auto identity = std::to_string(reinterpret_cast<size_t>(node.get()));
            const auto position = text.find("\n" + identity + " ");
            if (position == std::string::npos) { Py_DECREF(result); return PyErr_Format(PyExc_ValueError, "missing native DOT root"); }
            text.replace(position + 1, identity.size(), "ROOT");
            field(result, "dot", text);
        } else if (family == 6) {
            // Enable optimization after construction so both extension nodes reach
            // the staged expression allocator instead of AST construction folds.
            auto variable = owner.newSymbolicVariable(8);
            auto value = ast->bvadd(ast->variable(variable), ast->bv(1, 8));
            auto inner = ast->zx(8, value);
            auto root = ast->sx(8, inner);
            owner.setMode(triton::modes::AST_OPTIMIZATIONS, true);
            auto expression = owner.newSymbolicExpression(root, bytes);
            field(result, "ids", stream(expression->getId()));
            field(result, "main_comment", expression->getComment());
            auto zero = owner.getSymbolicExpression(0);
            auto one = owner.getSymbolicExpression(1);
            field(result, "aux_zero", zero->getComment());
            field(result, "aux_one", one->getComment());
            triton::arch::Instruction instruction;
            instruction.setAddress(0x4000);
            instruction.setDisassembly(bytes);
            instruction.addSymbolicExpression(expression);
            field(result, "address", stream(expression->getAddress()));
            field(result, "disassembly", expression->getDisassembly());
            field(result, "aux_disassembly", zero->getDisassembly());
            field(result, "formatted", expression->getFormattedExpression());
        } else if (family >= 7 && family <= 9) {
            // Capture byte metadata before each operation finishes; post-return setters
            // cannot reproduce the alias/comment state seen by these existing hooks.
            const auto& reg = owner.getRegister("x0");
            triton::arch::MemoryAccess memory(0x1000, 2);
            owner.setConcreteRegisterValue(reg, 37, false);
            owner.setConcreteMemoryValue(memory, 0x1234, false);
            owner.setMode(triton::modes::ALIGNED_MEMORY, true);
            std::string trace; int symbolic_token, write_token;
            owner.addCallback(triton::callbacks::SYMBOLIC_SIMPLIFICATION,
                triton::callbacks::symbolicSimplificationCallback(
                    [&](triton::Context& current, const triton::ast::SharedAbstractNode& node) {
                        trace += snapshot(current, 'S'); return node;
                    }, &symbolic_token));
            if (family == 7) {
                owner.addCallback(triton::callbacks::SET_CONCRETE_REGISTER_VALUE,
                    triton::callbacks::setConcreteRegisterValueCallback(
                        [&](triton::Context& current, const triton::arch::Register&, const triton::uint512&) {
                            trace += snapshot(current, 'W');
                        }, &write_token));
                auto variable = owner.symbolizeRegister(reg, bytes);
                field(result, "alias", variable->getAlias());
                field(result, "value", stream(owner.getConcreteVariableValue(variable)));
            } else {
                owner.addCallback(triton::callbacks::SET_CONCRETE_MEMORY_VALUE,
                    triton::callbacks::setConcreteMemoryValueCallback(
                        [&](triton::Context& current, const triton::arch::MemoryAccess&, const triton::uint512&) {
                            trace += snapshot(current, 'W');
                        }, &write_token));
                if (family == 8) {
                    triton::arch::Instruction instruction;
                    instruction.setAddress(0x4000); instruction.setDisassembly(bytes);
                    auto expression = owner.createSymbolicMemoryExpression(instruction, ast->bv(0x1234, 16), memory, bytes);
                    field(result, "comment", expression->getComment());
                    field(result, "instruction", stream(instruction));
                    field(result, "attached", stream(instruction.symbolicExpressions.size()));
                } else {
                    auto variable = owner.symbolizeMemory(memory, bytes);
                    field(result, "alias", variable->getAlias());
                    field(result, "value", stream(owner.getConcreteVariableValue(variable)));
                }
            }
            field(result, "trace", trace);
            field(result, "final", snapshot(owner, 'F'));
        } else {
            Py_DECREF(result); return PyErr_Format(PyExc_ValueError, "unknown metadata family");
        }
        return result;
    } catch (const triton::exceptions::Exception& error) {
        return PyErr_Format(PyExc_TypeError, "%s", error.what());
    }
}

static PyMethodDef methods[] = {
    {"observe", observe, METH_VARARGS, "Observe exact native metadata bytes, hashes and streams."},
    {nullptr, nullptr, 0, nullptr}
};
static PyModuleDef module = {PyModuleDef_HEAD_INIT, "_metadata_bytes_oracle", nullptr, -1, methods};
PyMODINIT_FUNC PyInit__metadata_bytes_oracle() { return PyModule_Create(&module); }
