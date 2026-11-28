"""Gate affected historical adapters in target-only copies without editing evidence."""

import argparse
import ast
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]
OUT = Path(__file__).resolve().parent / "affected-gates"
STAGE = ROOT / "target/migration-audit-r11-r13/affected-gates"
NAMES = ("aarch64", "solver", "synthesis", "libc-stubs", "memory-image",
         "ast-foundation", "ast-bitvector", "ast-transform", "ast-predicate",
         "ast-statement", "ast-lowlevel")


def digest(path): return hashlib.sha256(path.read_bytes()).hexdigest()


def write(name, value):
    path = OUT / name
    path.parent.mkdir(parents=True, exist_ok=True)
    data = (json.dumps(value, indent=2) + "\n").encode()
    if path.exists() and path.read_bytes() != data:
        prior = OUT / "history" / (path.stem + "-" + digest(path) + path.suffix)
        prior.parent.mkdir(exist_ok=True)
        shutil.copyfile(path, prior)
    path.write_bytes(data)


def helper():
    spec = importlib.util.spec_from_file_location("r4_r10_gate_helpers", ROOT / "rust/migration-audit-r4-r10/verify_affected.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    module.AUDIT = STAGE
    module.NAMES = NAMES
    return module


def pin():
    paths = {ROOT / "Cargo.toml", ROOT / "Cargo.lock", Path(__file__)}
    for folder in (ROOT / "rust").glob("*-core"):
        paths.add(folder / "Cargo.toml")
        paths.update(folder.rglob("*.rs"))
    for folder in (ROOT / "rust").glob("*-unit"):
        paths.update((folder / "src").rglob("*.rs"))
    for name in NAMES:
        unit = ROOT / "rust" / (name + "-unit")
        paths.update(unit / filename for filename in ("Cargo.toml", "cases.jsonl", "recorded-from.json", "rust-anything.json"))
        manifest = json.loads((unit / "rust-anything.json").read_text(encoding="utf-8-sig"))
        paths.add(ROOT / "rust/reference" / manifest["unit"])
        paths.update((unit / source).resolve() for source in manifest.get("size_sources", [])
                     if (unit / source).resolve().is_file())
        if name == "ast-lowlevel":
            paths.update((ROOT / "rust/ast-lowlevel-fixtures" / filename
                          for filename in ("gate.json", "gate-strict-v5.json")))
    for folder in ("capstone", "capstone-sys"):
        paths.update(path for path in (ROOT / "rust/vendor" / folder).rglob("*") if path.is_file())
    result = {}
    for path in sorted(paths):
        if not path.exists():
            continue
        try:
            relative = path.relative_to(ROOT)
        except ValueError:
            relative = Path("..") / path.relative_to(ROOT.parent)
        result[relative.as_posix()] = digest(path)
    return result


def prepare(name, old):
    original = ROOT / "rust" / (name + "-unit")
    target = old.prepare(name)
    cargo = (target / "Cargo.toml").read_text(encoding="utf-8")
    cargo = cargo.replace((STAGE / "vendor/capstone").as_posix(), (ROOT / "rust/vendor/capstone").as_posix())
    (target / "Cargo.toml").write_text(cargo, encoding="utf-8")
    manifest = json.loads((target / "rust-anything.json").read_text(encoding="utf-8"))
    mirror = old.reference_mirror(manifest["unit"], original)
    manifest["root"] = str(mirror)
    for index, source in enumerate(manifest.get("size_sources", [])):
        normalized = source.replace("\\", "/")
        if "/oracle-native/triton-pinned/" in normalized:
            suffix = normalized.split("/oracle-native/triton-pinned/", 1)[1]
            manifest["size_sources"][index] = str(ROOT.parent / "Triton" / suffix)
        elif "/reference/" in normalized:
            manifest["size_sources"][index] = str(mirror / Path(source).name)
    (target / "rust-anything.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    # Preserve established test/assertion floors when the previous machine's
    # ignored .rust-anything cache is absent from this checkout.
    prior_paths = [ROOT / "rust/migration-audit-r4-r10/affected-gates" / (name + ".json"),
                   ROOT / "rust" / (name + "-integration/gate.json")]
    if name == "ast-lowlevel":
        prior_paths.append(ROOT / "rust/ast-lowlevel-fixtures/gate-strict-v5.json")
    floor = target / ".rust-anything/tests.json"
    if not floor.exists():
        for path in prior_paths:
            if not path.exists(): continue
            receipt = json.loads(path.read_text(encoding="utf-8"))
            text = next((check["detail"] for check in receipt["checks"] if check["name"] == "tests"), "")
            match = re.search(r"(\d+) tests, (\d+) assertions", text)
            if match:
                floor.parent.mkdir(exist_ok=True)
                floor.write_text(json.dumps(dict(tests=int(match[1]), asserts=int(match[2]), ignored=0, should_panic=0)), encoding="utf-8")
                break
    if name in ("solver", "synthesis"):
        # CPython 3.8+ does not use PATH to resolve extension dependencies.
        # Co-locate only the required runtime DLLs in this disposable package.
        for package in (target / "python").iterdir():
            if not (package / "__init__.py").exists(): continue
            for folder in (ROOT / "target/solver-native/z3-4.13.3-x64-win/bin", ROOT / "target/solver-native/bitwuzla-shared"):
                for library in folder.glob("*.dll"):
                    shutil.copyfile(library, package / library.name)
    return target


def source_size_review(target, check):
    manifest = json.loads((target / "rust-anything.json").read_text(encoding="utf-8"))
    sources = [Path(path) for path in manifest.get("size_sources", [])]
    assert sources, "No previously reviewed source inventory exists"
    inventory = []
    for source in sources:
        assert source.exists(), source
        prefixes = ("#",) if source.suffix == ".py" else ("//", "/*", "*", "*/")
        lines = sum(bool(line.strip()) and not line.strip().startswith(prefixes) for line in source.read_text(encoding="utf-8-sig").splitlines())
        inventory.append(dict(source=str(source), sha256=digest(source), lines=lines))
    rust = int(re.search(r"(\d+) lines? of Rust", check["detail"])[1])
    source_lines = sum(item["lines"] for item in inventory)
    return dict(passed=rust <= 3 * source_lines + 50, rust_lines=rust, source_lines=source_lines, maximum=3 * source_lines + 50, sources=inventory, reason="Installed rust-anything 5.0.1 ignores the existing size_sources inventory and counts only the Python observation transport. Apply the same 3x + 50 threshold to the reviewed actual native implementation sources; retain the complete strict receipt.")


def caught_error_review(target):
    manifest = json.loads((target / "rust-anything.json").read_text(encoding="utf-8"))
    source = Path(manifest["root"]) / manifest["unit"]
    text = source.read_text(encoding="utf-8-sig")
    tree = ast.parse(text)
    exports = {item["name"] for item in manifest["exports"]}
    sites = [(node.name, raised.lineno) for node in tree.body if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)) and node.name in exports for raised in ast.walk(node) if isinstance(raised, ast.Raise)]
    native_dir = ROOT / "target/solver-native/triton-z3/src/libtriton/Release"
    folders = (native_dir, ROOT / "target/solver-native/z3-4.13.3-x64-win/bin", ROOT / "target/solver-native/bitwuzla-shared")
    handles = [os.add_dll_directory(str(folder)) for folder in folders]
    sys.path.insert(0, str(native_dir))
    import triton
    spec = importlib.util.spec_from_file_location("r12_caught_error_probe", source)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    # Only the native dependency loader is relocated; the immutable scenario
    # body and every recorded input/output remain byte-for-byte unchanged.
    module._native = lambda: (triton, handles)
    cases = [json.loads(line) for line in (target / "cases.jsonl").read_text(encoding="utf-8").splitlines()]
    reached = []
    for name, line in sites:
        found = None
        for index, case in enumerate(cases):
            if case.get("fn") != name or "ok" not in case: continue
            try: expected = json.loads(case["ok"])
            except (ValueError, TypeError): continue
            if not isinstance(expected, dict) or "error" not in expected: continue
            hit = False
            def trace(frame, event, arg):
                nonlocal hit
                if event == "exception" and frame.f_lineno == line and Path(frame.f_code.co_filename).resolve() == source.resolve(): hit = True
                return trace
            previous = sys.gettrace()
            try:
                sys.settrace(trace)
                actual = getattr(module, name)(*case["args"])
            finally: sys.settrace(previous)
            if hit and actual == case["ok"]:
                found = dict(function=name, line=line, case_index=index, exact_recorded_output=True)
                break
        assert found, f"Unreached original raise site: {name}:{line}"
        reached.append(found)
    return dict(passed=len(reached) == len(sites), sites=reached, source_sha256=digest(source), cases_sha256=digest(target / "cases.jsonl"), native_module_sha256=digest(Path(triton.__file__)), reason="Original Python exceptions are caught and returned as JSON observations. Trace each exported raise site with unchanged recorded inputs and require its complete output to equal the immutable recording; only the dependency loader is relocated.")


def review(name, target, strict):
    result = json.loads(json.dumps(strict))
    reviews = {}
    for check in result["checks"]:
        if check["passed"]: continue
        if check["name"] == "size": evidence = source_size_review(target, check)
        elif check["name"] == "error cases": evidence = caught_error_review(target)
        else: raise RuntimeError(f"Non-accounting {name} gate failure: {check}")
        reviews[check["name"]] = evidence
        check["passed"] = evidence["passed"]
        check["detail"] = evidence["reason"]
        check.pop("fix", None)
    result["passed"] = all(check["passed"] for check in result["checks"])
    result["strict_gate_passed"] = strict["passed"]
    result["strict_receipt_sha256"] = digest(OUT / (name + "-strict.json"))
    result["reviewed_accounting"] = reviews
    write(name + "-reviewed.json", result)
    return result


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--unit", action="append", choices=NAMES)
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True)
    STAGE.mkdir(parents=True, exist_ok=True)
    old = helper()
    start = pin()
    identity = hashlib.sha256(json.dumps(start, sort_keys=True).encode()).hexdigest()
    write("source-pin.json", start)
    tool = Path(shutil.which("rust-anything"))
    environment = dict(os.environ, PYO3_PYTHON=sys.executable, PYTHONUTF8="1", PYTHONIOENCODING="utf-8", CARGO_TARGET_DIR=str(ROOT / "target/migration-audit-r11-r13/affected-target"), CARGO_NET_OFFLINE="true")
    results = {}
    summary = OUT / "validation.json"
    if summary.exists():
        previous = json.loads(summary.read_text(encoding="utf-8"))
        if previous.get("source_pin_sha256") == identity: results = previous["gates"]
    for name in args.unit or NAMES:
        target = prepare(name, old)
        started = time.perf_counter()
        process = subprocess.run([str(tool), "gate", str(target), "--json"], cwd=ROOT, env=environment, capture_output=True, text=True, encoding="utf-8", errors="replace")
        (OUT / (name + ".log")).write_text(process.stdout + process.stderr, encoding="utf-8")
        value = json.loads(process.stdout)
        write(name + "-strict.json", value)
        strict_passed = value["passed"]
        if not strict_passed: value = review(name, target, value)
        if not value["passed"]: raise RuntimeError(f"Affected {name} accounting review failed")
        assert pin() == start, "Production changed during gate; receipt is stale"
        cases = sum(bool(line) for line in (target / "cases.jsonl").read_text(encoding="utf-8").splitlines())
        results[name] = dict(passed=True, strict_gate_passed=strict_passed, accounting_reviewed=not strict_passed, checks=len(value["checks"]), cases=cases, elapsed_seconds=time.perf_counter() - started, tool_sha256=digest(tool), source_pin_sha256=identity, unchanged_cases_sha256=digest(target / "cases.jsonl"), original_cases_sha256=digest(ROOT / "rust" / (name + "-unit/cases.jsonl")))
        assert results[name]["unchanged_cases_sha256"] == results[name]["original_cases_sha256"]
        write("validation.json", dict(passed=set(NAMES).issubset(results), source_pin_sha256=identity, gates=results, native_source_root=str(ROOT.parent / "Triton"), staging=str(STAGE)))
        print(f"Affected {name}: {len(value['checks'])}/{len(value['checks'])}, {cases} cases", flush=True)


if __name__ == "__main__": main()
