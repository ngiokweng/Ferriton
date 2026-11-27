// Observe the C++ APIs hidden by Triton's public Python AST binding.
#include <Python.h>
#include <algorithm>
#include <memory>
#include <sstream>
#include <unordered_set>
#include <triton/ast.hpp>
#include <triton/astContext.hpp>
#include <triton/modes.hpp>

using triton::ast::SharedAbstractNode;

static PyObject* observe(PyObject*, PyObject* args) {
    unsigned int kind, value, width, other;
    if (!PyArg_ParseTuple(args, "IIII", &kind, &value, &width, &other)) return nullptr;
    try {
        auto context = std::make_shared<triton::ast::AstContext>(std::make_shared<triton::modes::Modes>());
        auto leaf = context->bv(value, width);
        auto rhs = context->bv(other, width);
        auto parent = context->bvadd(leaf, leaf);
        auto second = context->bvsub(leaf, rhs);
        std::ostringstream output;
        output << '[';
        if (kind == 0) {
            output << leaf->getParents().size();
            leaf->setParent(parent.get());
            for (int i = 0; i < 5; ++i) {
                leaf->removeParent(parent.get());
                output << ',' << leaf->getParents().size();
            }
            leaf->setParent(parent.get());
            output << ',' << leaf->getParents().size();
        } else if (kind == 1) {
            leaf->removeParent(parent.get());
            leaf->removeParent(parent.get());
            leaf->removeParent(second.get());
            std::unordered_set<triton::ast::AbstractNode*> parents = {parent.get(), second.get()};
            leaf->setParent(parents);
            output << leaf->getParents().size();
            leaf->removeParent(parent.get());
            output << ',' << leaf->getParents().size();
            leaf->removeParent(second.get());
            output << ',' << leaf->getParents().size();
        } else if (kind == 2) {
            auto root = context->bvnot(parent);
            leaf->removeParent(second.get());
            for (bool revert : {false, true}) {
                if (revert) output << ',';
                output << '[';
                auto nodes = triton::ast::parentsExtraction(leaf, revert);
                for (size_t i = 0; i < nodes.size(); ++i) {
                    if (i) output << ',';
                    output << (nodes[i] == leaf ? 0 : nodes[i] == parent ? 1 : 2);
                }
                output << ']';
            }
        } else if (kind == 3) {
            leaf->setBitvectorSize(other);
            output << leaf->getBitvectorSize() << ',' << leaf->evaluate() << ',' << parent->getBitvectorSize();
            leaf->init();
            output << ',' << leaf->getBitvectorSize() << ',' << leaf->evaluate();
        } else if (kind == 4) {
            // Direct vector edits intentionally do not perform setChild's bookkeeping.
            auto hash = parent->getHash();
            parent->getChildren()[1] = rhs;
            output << leaf->getParents().size() << ',' << rhs->getParents().size()
                   << ',' << parent->evaluate() << ',' << (hash == parent->getHash());
            parent->init();
            output << ',' << parent->evaluate() << ',' << rhs->getParents().size();
            parent->getChildren().resize(4);
            output << ',' << parent->getChildren().size() << ',' << (parent->getChildren()[3] == nullptr);
            parent->getChildren().resize(2);
            std::swap(parent->getChildren()[0], parent->getChildren()[1]);
            parent->init();
            output << ',' << parent->evaluate();
            parent->getChildren().clear();
            output << ',' << parent->getChildren().size();
        } else if (kind == 5) {
            auto collected = context->collect(leaf);
            output << (collected == leaf) << ',' << collected->getLevel();
            for (unsigned int i = 0; i < other; ++i) collected = context->bvnot(collected);
            auto same = context->collect(collected);
            context->garbage();
            output << ',' << (collected == same) << ',' << same->getLevel();
        } else if (kind == 6) {
            auto root = context->bvadd(parent, second);
            auto order = triton::ast::parentsExtraction(leaf, false);
            auto pos = [&order](const SharedAbstractNode& item) {
                return std::find(order.begin(), order.end(), item) - order.begin();
            };
            output << order.size() << ',' << (pos(leaf) < pos(parent)) << ',' << (pos(leaf) < pos(second))
                   << ',' << (pos(parent) < pos(root)) << ',' << (pos(second) < pos(root));
        } else if (kind == 7) {
            {
                auto temporary = context->bvnot(leaf);
                output << leaf->getParents().size();
            }
            output << ',' << leaf->getParents().size();
            auto replacement = context->bv(other, width);
            parent->setChild(0, replacement);
            output << ',' << leaf->getParents().size() << ',' << replacement->getParents().size();
            parent->setChild(1, replacement);
            output << ',' << leaf->getParents().size() << ',' << replacement->getParents().size();
        } else if (kind == 8) {
            parent->getChildren().clear();
            parent->getChildren().push_back(leaf);
            try { parent->init(); }
            catch (const triton::exceptions::Exception& error) {
                output << '"' << error.what() << '"';
            }
            parent->getChildren().push_back(rhs);
            parent->init();
            output << ',' << parent->evaluate() << ',' << parent->getChildren().size();
        }
        output << ']';
        auto result = output.str();
        return PyUnicode_FromStringAndSize(result.data(), static_cast<Py_ssize_t>(result.size()));
    } catch (const triton::exceptions::Exception& error) {
        return PyErr_Format(PyExc_TypeError, "%s", error.what());
    }
}

static PyMethodDef methods[] = {
    {"observe", observe, METH_VARARGS, "Observe parent counters, traversal, vector edits, cached width and collect."},
    {nullptr, nullptr, 0, nullptr}
};
static PyModuleDef module = {PyModuleDef_HEAD_INIT, "_ast_lowlevel_oracle", nullptr, -1, methods};
PyMODINIT_FUNC PyInit__ast_lowlevel_oracle() { return PyModule_Create(&module); }
