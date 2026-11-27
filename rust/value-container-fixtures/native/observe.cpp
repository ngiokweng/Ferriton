// Record defined vector slot assignment and local effect-address ordering.
#include <Python.h>
#include <memory>
#include <sstream>
#include <triton/ast.hpp>
#include <triton/astContext.hpp>
#include <triton/basicBlock.hpp>
#include <triton/immediate.hpp>
#include <triton/modes.hpp>

static PyObject* observe(PyObject*, PyObject* args) {
    unsigned int kind, position, end;
    unsigned long long base;
    if (!PyArg_ParseTuple(args, "IIIK", &kind, &position, &end, &base)) return nullptr;
    try {
        triton::arch::BasicBlock block;
        auto& values = block.getInstructions();
        values.reserve(16);
        values.resize(3);
        for (size_t i = 0; i < values.size(); ++i) {
            values[i].setAddress(base + i * 16);
            values[i].setSize(static_cast<triton::uint32>(i));
            values[i].setThumb(i % 2 == 0);
        }
        triton::arch::Instruction source;
        source.setAddress(base + 100);
        source.setSize(17);
        source.setThumb(false);
        size_t knownThumb = 3;
        std::ostringstream output;
        if (kind == 0) {
            values[position] = source;
        } else if (kind == 1) {
            values.insert(values.begin() + position, source);
        } else if (kind == 2) {
            values.erase(values.begin() + position, values.begin() + end);
        } else if (kind == 3) {
            values.resize(end);
            knownThumb = values.size();
        } else if (kind == 4) {
            auto context = std::make_shared<triton::ast::AstContext>(std::make_shared<triton::modes::Modes>());
            auto first = context->bv(base, 64);
            auto second = context->bv(base, 64);
            auto third = context->bv(base, 64);
            triton::arch::Immediate immediate(position, 8);
            source.setReadImmediate(immediate, second);
            source.setReadImmediate(immediate, first);
            source.setReadImmediate(immediate, third);
            source.setReadImmediate(immediate, nullptr);
            source.setReadImmediate(immediate, first);
            const auto& effects = source.getReadImmediates();
            bool ordered = true;
            uintptr_t previous = 0;
            for (const auto& effect : effects) {
                auto identity = reinterpret_cast<uintptr_t>(effect.second.get());
                if (identity < previous) ordered = false;
                previous = identity;
            }
            output << '[' << effects.size() << ',' << ordered << ',' << (effects.begin()->second == nullptr) << ']';
        }
        if (kind != 4) {
            output << '[';
            for (size_t i = 0; i < values.size(); ++i) {
                if (i) output << ',';
                output << '[' << values[i].getAddress() << ',' << values[i].getSize() << ',';
                // Insert copy-constructs the new last object; its native Thumb is uninitialized.
                if (i < knownThumb) output << (values[i].isThumb() ? "true" : "false");
                else output << "null";
                output << ']';
            }
            output << ']';
        }
        auto text = output.str();
        return PyUnicode_FromStringAndSize(text.data(), static_cast<Py_ssize_t>(text.size()));
    } catch (const triton::exceptions::Exception& error) {
        return PyErr_Format(PyExc_TypeError, "%s", error.what());
    }
}

static PyMethodDef methods[] = {
    {"observe", observe, METH_VARARGS, "Observe defined slot flags, scalar metadata, and local effect-address comparator."},
    {nullptr, nullptr, 0, nullptr}
};
static PyModuleDef module = {PyModuleDef_HEAD_INIT, "_value_container_oracle", nullptr, -1, methods};
PyMODINIT_FUNC PyInit__value_container_oracle() { return PyModule_Create(&module); }
