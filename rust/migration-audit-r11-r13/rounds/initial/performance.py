"""Replay and time complete recorded caller workloads without replacing old evidence.

Run each profile separately. Loading the selected Cargo artifact directly prevents an
old copied _native.pyd, or a debug build, from silently becoming the release result.
The runner measures the JSON/Python bridge as well as each complete caller scenario.
"""

import argparse
import hashlib
import importlib
import importlib.machinery
import importlib.util
import json
import os
from pathlib import Path
import platform
import statistics
import subprocess
import sys
import time


ROOT = Path(__file__).resolve().parents[2]
AUDIT = Path(__file__).resolve().parent
MODULES = {
    "solver": "solver",
    "synthesis": "synthesis",
    "libc": "libc_stubs",
    "libc-execution": "libc_stubs_execution",
    "ast-foundation": "ast_foundation",
    "ast-bitvector": "ast_bitvector",
    "ast-transform": "ast_transform",
    "ast-predicate": "ast_predicate",
    "ast-statement": "ast_statement",
    "ast-lowlevel": "ast_lowlevel",
}
SOLVER_SIMPLIFY_INDICES = (343, 345, 353, 1463, 1465, 1472, 2299, 2301, 2307)


def llvm_runtime():
    """Workspace feature unification may link LLVM into otherwise non-LLVM callers."""
    sdk = os.environ.get("LLVM_SYS_201_PREFIX")
    receipt = AUDIT / "environment/llvm-sdk.json"
    if not sdk and receipt.is_file():
        sdk = json.loads(receipt.read_text(encoding="utf-8"))["sdk"]
    directory = Path(sdk) / "bin" if sdk else None
    return directory if directory and (directory / "LLVM-C.dll").is_file() else None


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def observations(function, rows):
    """Keep both ordinary returns and exceptions in the recorded channel."""
    for index, row in rows:
        try:
            actual = {"ok": function(*row["args"])}
        except Exception as error:
            actual = {"error": type(error).__name__ + ": " + str(error)}
        expected = {key: row[key] for key in ("ok", "error") if key in row}
        if actual != expected:
            yield {"case_index": index, "expected": expected, "actual": actual}


def groups(module, rows):
    """Always retain the entire corpus alongside the historical slow subgroup."""
    result = {"full-corpus": rows}
    if module == "solver":
        result["z3-simplify-historical"] = [rows[i] for i in SOLVER_SIMPLIFY_INDICES]
        for _, row in result["z3-simplify-historical"]:
            request = json.loads(row["args"][0])
            if request["backend"] != "z3" or request["op"] != "simplify":
                raise ValueError("Historical simplify indices no longer select the same workload")
    return result


def provenance(unit, artifact, module):
    """Fingerprint the current shared sources, recording, artifact and loaded oracle."""
    paths = {ROOT / "Cargo.toml", ROOT / "Cargo.lock", Path(__file__),
             unit / "cases.jsonl", ROOT / "rust/native_bytes.rs",
             ROOT / "rust/reference" / (module + ".py")}
    paths.update(path for path in (AUDIT / "environment/ast_runtime.py",
                                  AUDIT / "environment/ast-oracles.json",
                                  AUDIT / "workspace/acceptance.json") if path.is_file())
    for manifest in (ROOT / "rust").glob("*-core/Cargo.toml"):
        paths.add(manifest)
        paths.update((manifest.parent / "src").rglob("*.rs"))
    for sources in (ROOT / "rust").glob("*-unit/src"):
        paths.update(sources.rglob("*.rs"))
    files = {str(path.relative_to(ROOT)).replace("\\", "/"): digest(path)
             for path in sorted(paths) if path.is_file()}
    binaries = {str(artifact.resolve()): digest(artifact)}
    llvm = llvm_runtime()
    if llvm:
        binaries[str((llvm / "LLVM-C.dll").resolve())] = digest(llvm / "LLVM-C.dll")
    for setting, filename in (("Z3_LIBRARY_PATH_OVERRIDE", "libz3.dll"),
                              ("BITWUZLA_LIB_DIR", "bitwuzla.dll")):
        directory = os.environ.get(setting)
        if directory and (Path(directory) / filename).is_file():
            path = Path(directory) / filename
            binaries[str(path.resolve())] = digest(path)
    for loaded_name, loaded in tuple(sys.modules.items()):
        filename = getattr(loaded, "__file__", None)
        if filename and (loaded_name == "triton" or loaded_name.startswith("_ast_")):
            path = Path(filename)
            if path.is_file():
                binaries[str(path.resolve())] = digest(path)
                native_dll = path.parent / "triton.dll"
                if native_dll.is_file():
                    binaries[str(native_dll.resolve())] = digest(native_dll)
    return {"sources_sha256": files, "binaries_sha256": binaries}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--module", required=True, choices=MODULES)
    parser.add_argument("--profile", required=True, choices=("debug", "release"))
    parser.add_argument("--label", required=True, help="e.g. baseline or optimized; a new output file is required")
    parser.add_argument("--repeats", type=int, default=5)
    parser.add_argument("--min-group-ms", type=float, default=100)
    parser.add_argument("--artifact", type=Path)
    parser.add_argument("--native-dir", type=Path, help="Explicit freshly built native Python module directory")
    parser.add_argument("--fresh-ast-oracle", action="store_true",
                        help="Use the relocated, source-verified AST observer and retain its provenance")
    parser.add_argument("--dll-dir", action="append", default=[], type=Path)
    parser.add_argument("--build", action="store_true")
    args = parser.parse_args()
    if args.repeats < 3 or args.min_group_ms <= 0:
        parser.error("Use at least three complete, alternating samples and a positive measurement duration")
    if not args.label or any(c not in "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_" for c in args.label):
        parser.error("label must contain only letters, digits, hyphens or underscores")
    name = MODULES[args.module]
    folder = name.replace("_", "-")
    unit = ROOT / "rust" / (folder + "-unit")
    artifact = args.artifact or ROOT / "target" / args.profile / ("ferriton_" + name + ".dll")
    output = AUDIT / f"performance-{args.label}-{args.module}-{args.profile}.json"
    if output.exists():
        parser.error(f"Existing evidence is retained; choose a new --label: {output}")
    if args.build:
        command = ["cargo", "build", "--locked", "-p", "ferriton-" + folder]
        if args.profile == "release":
            command.append("--release")
        subprocess.run(command, cwd=ROOT, check=True)
    # Keep handles alive throughout both reference and Rust calls on Windows.
    runtime_dirs = list(args.dll_dir)
    if llvm_runtime():
        runtime_dirs.append(llvm_runtime())
    handles = [os.add_dll_directory(str(path.resolve())) for path in runtime_dirs]
    if args.native_dir:
        sys.path.insert(0, str(args.native_dir.resolve()))
    sys.path.insert(0, str(ROOT / "rust/reference"))
    if args.fresh_ast_oracle:
        if not args.module.startswith("ast-"):
            parser.error("--fresh-ast-oracle is only valid for AST workloads")
        sys.path.insert(0, str(AUDIT / "environment"))
        from ast_runtime import load
        reference = load(args.module.removeprefix("ast-"))
    else:
        reference = importlib.import_module(name).scenario
    loader = importlib.machinery.ExtensionFileLoader("_native", str(artifact.resolve()))
    specification = importlib.util.spec_from_loader("_native", loader)
    extension = importlib.util.module_from_spec(specification)
    loader.exec_module(extension)
    functions = {"native": reference, "rust": extension.scenario}
    rows = [(i, json.loads(line)) for i, line in enumerate(
        (unit / "cases.jsonl").read_text(encoding="utf-8").splitlines()) if line]
    started = time.time()
    receipt = {
        "passed": False, "label": args.label, "module": args.module,
        "profile": args.profile, "bridge_included": True,
        "python": sys.version, "python_executable": sys.executable,
        "platform": platform.platform(), "processor": platform.processor(),
        "cpu_count": os.cpu_count(), "repeats": args.repeats,
        "clock": vars(time.get_clock_info("perf_counter")),
        "started_unix_seconds": started, "recorded_cases": len(rows),
        "comparison": {}, "groups": [],
    }
    for side, function in functions.items():
        mismatches = list(observations(function, rows))
        receipt["comparison"][side] = {"matches": len(rows) - len(mismatches),
                                         "mismatches": mismatches}
    if all(not result["mismatches"] for result in receipt["comparison"].values()):
        for group_name, selected in groups(args.module, rows).items():
            samples = {side: [] for side in functions}
            iterations = {side: [] for side in functions}
            for repeat in range(args.repeats):
                order = ("native", "rust") if repeat % 2 == 0 else ("rust", "native")
                for side in order:
                    function = functions[side]
                    count = 0
                    begin = time.perf_counter_ns()
                    while True:
                        for _, row in selected:
                            try:
                                function(*row["args"])
                            except Exception:
                                pass  # Exact exception channels were checked before timing.
                        count += 1
                        elapsed = time.perf_counter_ns() - begin
                        if elapsed >= args.min_group_ms * 1_000_000:
                            break
                    samples[side].append(elapsed / (len(selected) * count))
                    iterations[side].append(count)
            medians = {side: statistics.median(values) for side, values in samples.items()}
            speedup = medians["native"] / medians["rust"]
            receipt["groups"].append({
                "name": group_name, "case_indices": [i for i, _ in selected],
                "samples_ns_per_case": samples, "complete_passes_per_sample": iterations,
                "median_ns_per_case": medians, "native_over_rust": speedup,
                "verdict": "faster" if speedup >= 1 else "slower",
            })
            print(f"{group_name}: native={medians['native'] / 1e6:.6f} ms "
                  f"rust={medians['rust'] / 1e6:.6f} ms speedup={speedup:.3f}x", flush=True)
        receipt["passed"] = True
    receipt.update(provenance(unit, artifact, name))
    receipt["elapsed_seconds"] = time.time() - started
    output.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    del handles
    if not receipt["passed"]:
        raise SystemExit(f"Exact replay failed; see {output}")


if __name__ == "__main__":
    main()
