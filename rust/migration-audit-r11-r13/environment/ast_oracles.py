"""Build the retained AST observation seams against the restored native source."""

import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).parent
NAMES = ("foundation", "bitvector", "transform", "predicate", "statement", "array")


def main():
    spec = importlib.util.spec_from_file_location("audit_bootstrap", HERE / "bootstrap.py")
    setup = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(setup)
    installation = setup.setup_module().msvc_environment()
    cmake = installation / "Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin/cmake.exe"
    build_receipt = json.loads((HERE / "native-build.json").read_text(encoding="utf-8"))
    triton_source = Path(build_receipt["source"])
    triton_build = setup.NATIVE / "triton-baseline"
    staged = setup.NATIVE / "ast-seams"
    staged_inputs = {}
    # Git's Windows checkout uses CRLF. The old generators deliberately verify
    # their LF inputs, so recreate those exact bytes in a separate build tree.
    for name in NAMES:
        folder = ROOT / f"rust/ast-{name}-planning"
        inputs = list((folder / "native").glob("*"))
        inputs += [folder / filename for filename in ("generate_native.py", "baseline.json", "validation.json")]
        for path in inputs:
            if not path.is_file():
                continue
            relative = path.relative_to(ROOT / "rust")
            destination = staged / relative
            destination.parent.mkdir(parents=True, exist_ok=True)
            payload = path.read_bytes()
            normalized = payload.replace(b"\r\n", b"\n")
            if not destination.exists() or destination.read_bytes() != normalized:
                destination.write_bytes(normalized)
            staged_inputs[str(relative)] = {"checkout_sha256": hashlib.sha256(payload).hexdigest(),
                                            "lf_sha256": hashlib.sha256(normalized).hexdigest()}
    results = {}
    for name in (*NAMES, "lowlevel"):
        source = ROOT / "rust/ast-lowlevel-fixtures/native" if name == "lowlevel" else staged / f"ast-{name}-planning/native"
        build = setup.NATIVE / f"ast-{name}-lf"
        target = f"_ast_{name}_oracle"
        setup.command(cmake, "-S", source, "-B", build, "-G", "Visual Studio 18 2026",
                      f"-DPython3_EXECUTABLE={sys.executable}", f"-DTRITON_SOURCE={triton_source}",
                      f"-DTRITON_BUILD={triton_build}", f"-DTRITON_CAPSTONE_INCLUDE={setup.NATIVE / 'capstone-prefix/include'}")
        setup.command(cmake, "--build", build, "--config", "Release", "--target", target, "--parallel", "4")
        files = [build / "Release" / (target + ".pyd"), build / "Release/triton.dll"]
        source_files = {str(p.relative_to(triton_source)): hashlib.sha256(p.read_bytes()).hexdigest()
                        for folder in (triton_source / "src/libtriton/ast", triton_source / "src/libtriton/includes")
                        for p in folder.rglob("*") if p.is_file()}
        results[name] = {"directory": str(build / "Release"), "module": target, "native_source_sha256": source_files,
                         "files": {str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest() for p in files}}
        (HERE / "ast-oracles.json").write_text(json.dumps({"passed": False, "source": str(triton_source), "modules": results}, indent=2) + "\n", encoding="utf-8")
    receipt = {"passed": True, "source": str(triton_source), "source_revision": build_receipt["revision"],
               "planner_inputs": staged_inputs, "staging": "Exact LF bytes verified by the unchanged historical generators", "modules": results}
    (HERE / "ast-oracles.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(receipt, indent=2), flush=True)


if __name__ == "__main__":
    main()
