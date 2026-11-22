"""Capture unchanged original methods using real native Python calls."""
import ast
from collections import Counter
import importlib.util
import json
from pathlib import Path
import sys
import types

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
spec = importlib.util.spec_from_file_location("_retained_transform_capture", HERE.parent / "ast-bitvector-planning/original_tests.py")
retained = importlib.util.module_from_spec(spec)
spec.loader.exec_module(retained)
base = retained._base
sys.path.insert(0, str(REPO / "rust/reference"))
from ast_transform import scenario
base.scenario = scenario


class ObservedAst(retained.ObservedAst):
    def transform(self, kind, node, **fields):
        if kind == "bswap":
            native = self.native.bswap(node.native)
        elif kind in ("sx", "zx"):
            native = getattr(self.native, kind)(fields["size_ext"], node.native)
        elif kind == "extract":
            native = self.native.extract(fields["high"], fields["low"], node.native)
        else:
            rotation = fields.pop("rotation")
            argument = rotation.native if isinstance(rotation, base.ObservedNode) else rotation
            native = getattr(self.native, "bv"+kind)(node.native, argument)
            fields["rotation" if isinstance(rotation, base.ObservedNode) else "rot"] = rotation.key if isinstance(rotation, base.ObservedNode) else rotation
        return self.capture.wrap(native, self, {"op": "node", "ctx": "c0", "kind": kind, "node": node.key, **fields})

    def bswap(self, node):
        return self.transform("bswap", node)

    def bvrol(self, node, rotation):
        return self.transform("rol", node, rotation=rotation)

    def bvror(self, node, rotation):
        return self.transform("ror", node, rotation=rotation)

    def sx(self, size, node):
        return self.transform("sx", node, size_ext=size)

    def zx(self, size, node):
        return self.transform("zx", node, size_ext=size)

    def extract(self, high, low, node):
        return self.transform("extract", node, high=high, low=low)

    def concat(self, parts):
        native = self.native.concat([part.native for part in parts])
        return self.capture.wrap(native, self, {"op": "node", "ctx": "c0", "kind": "concat", "children": [part.key for part in parts]})


class ObservedContext(retained.ObservedContext):
    def getAstContext(self):
        if self.ast is None:
            self.capture.emit({"op": "context", "key": "c0"})
            self.ast = ObservedAst(self, self.native.getAstContext())
        return self.ast

    def setMode(self, mode, enabled):
        self.native.setMode(mode, enabled)
        self.getAstContext()
        self.capture.emit({"op": "mode", "ctx": "c0", "id": mode, "enabled": enabled})


def selected(filename, classname, methods, helpers=()):
    path = base.SOURCES / filename
    source = path.read_text(encoding="utf-8")
    transformed = source.replace("ARCH.X86_64", "ARCH.AARCH64").replace("ARCH.X86", "ARCH.AARCH64")
    bodies = []
    for text in (source, transformed):
        cls = next(n for n in ast.parse(text).body if isinstance(n, ast.ClassDef) and n.name == classname)
        bodies.append({n.name: ast.get_source_segment(text, n) for n in cls.body if isinstance(n, ast.FunctionDef)})
    hashes = {}
    for name in (*methods, *helpers):
        assert bodies[0][name] == bodies[1][name]
        hashes[name] = base.digest(bodies[0][name].encode())
    module = types.ModuleType("captured_transform_"+classname)
    exec(compile(transformed, str(path), "exec"), module.__dict__)
    return module, {"source": path.relative_to(base.ORIGINAL).as_posix(), "source_sha256": base.digest(path.read_bytes()),
                    "fixture_replacements": source.count("ARCH.X86"), "fixture_transformation": "ARCH.X86_64/ARCH.X86 -> ARCH.AARCH64",
                    "unchanged_method_source_sha256": hashes}


def collect():
    selections = (
        ("test_ast_eval.py", "TestAstEval", ("test_bswap", "test_rol", "test_ror", "test_sdiv", "test_udiv", "test_smod", "test_srem"), ("check_ast",)),
        ("test_ast_simplification.py", "TestAstSimplification4", ("test_extract_concat", "test_extract_concat_2", "test_extract_concat_3", "test_extract_extract", "test_extract_ref"), ()),
        ("test_ast_simplification.py", "TestAstSimplification5", ("test_extract_zx", "test_extract_sx", "test_concat_extract", "test_concat_extract_2", "test_concat_extract_3", "test_concat_extract_4", "test_concat_extract_intersection", "test_concat_extract_order"), ()),
    )
    inputs, methods, sources, counts = [], [], [], Counter()
    for filename, classname, names, helpers in selections:
        module, provenance = selected(filename, classname, names, helpers)
        sources.append(provenance)
        for name in names:
            runs = []
            for _ in range(2):
                capture = base.Capture()
                module.TritonContext = lambda capture=capture: ObservedContext(capture)
                base.run_selected(module, classname, name)
                assert len(capture.ops) <= 1000, (name, len(capture.ops))
                request, projection = capture.verify()
                runs.append((request, projection, capture))
            assert runs[0][:2] == runs[1][:2], (classname, name)
            label = f"original-{classname}-{name}"
            inputs.append({"name": label, "area": "original-tests", "request": runs[0][0]})
            counts.update(runs[0][2].counts)
            methods.append({"name": label, "runs": 2, "operations": len(runs[0][0]["ops"]), "native_query_checks_per_run": len(runs[0][1])})
    report = {"sources": sources, "methods": methods, "captured_test_methods": len(methods), "captured_test_runs": 2*len(methods),
              "captured_operations_per_run": sum(m["operations"] for m in methods),
              "independent_native_query_checks": sum(2*m["native_query_checks_per_run"] for m in methods),
              "operation_counts": dict(sorted(counts.items())),
              "solver_limitation": "Pinned build has no Z3/Bitwuzla; solver assertions do not run. Characterization only.",
              "excluded_original_tests": "Methods executing x86 instructions, callbacks or solver-only functionality remain outside this family.",
              "rotation_test_limit": "Original rotation methods toggle SYMBOLIZE_INDEX_ROTATION after construction. New explicit corpus covers construction under this mode."}
    return {"inputs": inputs, "report": report}


if __name__ == "__main__":
    print(json.dumps(collect()["report"], indent=2))
