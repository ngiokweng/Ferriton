"""Gate historical adapters in isolated copies while preserving their prior evidence."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
AUDIT = HERE / "affected-gates"
TOOL = ROOT / "target/solver-tool/debug/rust-anything.exe"
RETAINED_TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"
OLD_PYTHON = ROOT / "rust/context-lea-planning/native-build/venv/Scripts/python.exe"
SMT_PYTHON = ROOT / "target/solver-native/venv/Scripts/python.exe"
BASE_NAMES = ("symbolic-variable", "ast-foundation", "ast-statement", "instruction", "basic-block",
         "symbolic-registry", "symbolic-engine-copy", "symbolic-export", "solver", "smt-converter",
         "dot", "aarch64", "arm32", "callback-clear", "callback-removal", "engine-lifecycle")
DELTA_NAMES = ("concolic", "symbolic-registry", "symbolic-engine-copy", "memory-symbolization",
               "register-symbolization", "instruction-memory-write")
NAMES = tuple(dict.fromkeys(BASE_NAMES + DELTA_NAMES))


def digest(path):
    """Fingerprint exact evidence bytes."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def write(path, value):
    """Keep every distinct receipt attempt under its original content hash."""
    path.parent.mkdir(parents=True, exist_ok=True)
    data = (json.dumps(value, indent=2, ensure_ascii=False) + "\n").encode("utf-8")
    if path.exists() and path.read_bytes() != data:
        old = path.parent / "history" / (path.stem + "-" + digest(path) + path.suffix)
        old.parent.mkdir(exist_ok=True)
        if not old.exists():
            shutil.copyfile(path, old)
    path.write_bytes(data)


def pin():
    """Pin production sources and historical adapter inputs, excluding new proof-only work."""
    files = {ROOT / "rust/native_bytes.rs", ROOT / "rust/byte-string-core/src/lib.rs"}
    for folder in (ROOT / "rust").glob("*-core"):
        files.update(folder.rglob("*.rs"))
        files.add(folder / "Cargo.toml")
    for name in NAMES:
        unit = ROOT / "rust" / (name + "-unit")
        files.update((unit / "src").rglob("*.rs"))
        files.update(unit / filename for filename in ("Cargo.toml", "cases.jsonl", "recorded-from.json", "rust-anything.json"))
        manifest = json.loads((unit / "rust-anything.json").read_text(encoding="utf-8-sig"))
        files.update((unit / source).resolve() for source in manifest.get("size_sources", []))
        files.update(ROOT / "rust/reference" / export["file"] for export in manifest["exports"])
    files.add(ROOT / "rust/oracle-native/triton-pinned/src/libtriton/includes/triton/symbolicVariable.hpp")
    for name in ("capstone", "capstone-sys"):
        files.update(path for path in (ROOT / "rust/vendor" / name).rglob("*") if path.is_file())
    return {os.path.relpath(path, ROOT).replace("\\", "/"): digest(path) for path in sorted(files) if path.exists()}


def reference_mirror(name, unit):
    """Recover the immutable recorded line endings without changing original source files."""
    source = ROOT / "rust/reference" / name
    raw = source.read_bytes()
    saved = json.loads((unit / "recorded-from.json").read_text(encoding="utf-8-sig"))
    options = (raw, raw.replace(b"\r\n", b"\n"), raw.replace(b"\r\n", b"\n").replace(b"\n", b"\r\n"))
    for content in options:
        value = 0xcbf29ce484222325
        for byte in name.encode() + b"\0" + content + b"\0":
            value = ((value ^ byte) * 0x100000001b3) & ((1 << 64) - 1)
        if f"{value:016x}" == saved["fingerprint"]:
            path = AUDIT / "reference" / name
            path.parent.mkdir(exist_ok=True)
            path.write_bytes(content)
            write(AUDIT / "reference-pins" / (name + ".json"), dict(original_sha256=digest(source),
                  relocated_sha256=digest(path), recorded_fingerprint=saved["fingerprint"],
                  immutable_recording_sha256=digest(unit / "recorded-from.json")))
            return path.parent
    raise RuntimeError(f"No unchanged line-ending form matches recorded source: {name}")


def source_tree(original, target, visited):
    """Copy imported source/data recursively without escaping this isolated audit folder."""
    original = original.resolve()
    if original in visited:
        return
    visited.add(original)
    target = target.resolve()
    if not target.is_relative_to(AUDIT):
        raise RuntimeError(f"Source import escaped isolated audit: {target}")
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(original, target)
    text = original.read_text(encoding="utf-8-sig")
    imports = re.findall(r'#\[path\s*=\s*"([^"\n]+)"\]', text)
    imports += re.findall(r'include_(?:str|bytes)!\(\s*"([^"\n]+)"\s*\)', text)
    for relative in imports:
        source = (original.parent / relative).resolve()
        destination = (target.parent / relative).resolve()
        if source.suffix == ".rs":
            source_tree(source, destination, visited)
            # Standard `mod child;` imports use sibling files of the imported module.
            for sibling in source.parent.glob("*.rs"):
                source_tree(sibling, destination.parent / sibling.name, visited)
        else:
            if not destination.is_relative_to(AUDIT):
                raise RuntimeError(f"Data include escaped isolated audit: {destination}")
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, destination)


def prepare(name):
    """Relocate a crate and its test floor, retaining current production path dependencies."""
    original = ROOT / "rust" / (name + "-unit")
    target = AUDIT / "gated" / original.name
    target.mkdir(parents=True, exist_ok=True)
    for filename in ("build.rs", "recorded-from.json", "cases.jsonl"):
        if (original / filename).exists():
            shutil.copyfile(original / filename, target / filename)
    for folder in ("data", "python"):
        if (original / folder).exists():
            shutil.copytree(original / folder, target / folder, dirs_exist_ok=True)
    visited = set()
    for source in (original / "src").rglob("*.rs"):
        source_tree(source, target / source.relative_to(original), visited)
    floor = original / ".rust-anything/tests.json"
    if floor.exists():
        (target / ".rust-anything").mkdir(exist_ok=True)
        shutil.copyfile(floor, target / ".rust-anything/tests.json")
    cargo = (original / "Cargo.toml").read_text(encoding="utf-8-sig")
    cargo = re.sub(r'path = "([^"]+)"', lambda match: 'path = "' + (original / match[1]).resolve().as_posix() + '"', cargo)
    cargo += '\n[workspace]\n\n[patch.crates-io]\ncapstone = { path = "' + (AUDIT / "vendor/capstone").as_posix() + '" }\n'
    (target / "Cargo.toml").write_text(cargo, encoding="utf-8")
    shutil.copyfile(ROOT / "Cargo.lock", target / "Cargo.lock")
    manifest = json.loads((original / "rust-anything.json").read_text(encoding="utf-8-sig"))
    manifest["root"] = str(ROOT / "rust/reference")
    if "size_sources" in manifest:
        manifest["size_sources"] = [str((original / path).resolve()) for path in manifest["size_sources"]]
    if name == "symbolic-variable":
        manifest["size_sources"].append(str(ROOT / "rust/oracle-native/triton-pinned/src/libtriton/includes/triton/symbolicVariable.hpp"))
    write(target / "rust-anything.json", manifest)
    return target


def main():
    """Run the selected affected gates against a production source pin."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--unit", action="append", choices=NAMES)
    parser.add_argument("--delta", action="store_true", help="Retain baseline gates and validate the reviewed byte-propagation delta")
    arguments = parser.parse_args()
    AUDIT.mkdir(parents=True, exist_ok=True)
    start = pin()
    version = hashlib.sha256(json.dumps(start, sort_keys=True).encode()).hexdigest()
    previous_pin = json.loads((AUDIT / "source-pin.json").read_text(encoding="utf-8")) if (AUDIT / "source-pin.json").exists() else {}
    for name in ("capstone", "capstone-sys"):
        shutil.copytree(ROOT / "rust/vendor" / name, AUDIT / "vendor" / name, dirs_exist_ok=True)
    result = {}
    previous = {}
    aggregate = AUDIT / "validation.json"
    if aggregate.exists():
        previous = json.loads(aggregate.read_text(encoding="utf-8"))
        if previous.get("source_pin_sha256") == version or arguments.delta:
            result = previous.get("gates", {})
            for entry in result.values():
                entry.setdefault("source_pin_sha256", previous.get("source_pin_sha256"))
    transition = None
    if arguments.delta:
        changed = {name: dict(before=previous_pin.get(name), after=start.get(name)) for name in sorted(set(previous_pin) | set(start))
                   if previous_pin.get(name) != start.get(name)}
        newline_only = {}
        for name in ("rust/solver-core/src/bitwuzla_backend.rs", "rust/solver-core/tests/converters.rs", "rust/vendor/capstone/Cargo.toml"):
            if name not in changed:
                continue
            raw = (ROOT / name).read_bytes()
            lf = raw.replace(b"\r\n", b"\n")
            candidates = (raw, lf, lf.replace(b"\n", b"\r\n"))
            assert any(hashlib.sha256(data).hexdigest() == changed[name]["before"] for data in candidates), f"Substantive unreviewed delta: {name}"
            newline_only[name] = dict(**changed[name], normalized_sha256=hashlib.sha256(lf).hexdigest(), normalized_equivalent=True)
        transition = dict(baseline_source_pin_sha256=previous.get("source_pin_sha256"), current_source_pin_sha256=version,
                          changed_paths=changed, required_delta_gates=DELTA_NAMES,
                          newline_only=newline_only,
                          reason="Additive byte-preserving overloads retain the existing String entrypoint delegation; focused affected caller gates validate the final propagation.")
        write(AUDIT / "source-transition.json", transition)
    elif (AUDIT / "source-transition.json").exists():
        transition = json.loads((AUDIT / "source-transition.json").read_text(encoding="utf-8"))
    write(AUDIT / "source-pin.json", start)
    for name in arguments.unit or BASE_NAMES:
        target = prepare(name)
        tool = TOOL if name in {"solver", "dot"} else RETAINED_TOOL
        python = SMT_PYTHON if name in {"solver", "smt-converter"} else OLD_PYTHON
        environment = dict(os.environ, PYO3_PYTHON=str(python), PYTHONIOENCODING="utf-8", CARGO_INCREMENTAL="0",
                           CARGO_TARGET_DIR=str(ROOT / "target/migration-audit-r4-r10-gates"), CARGO_NET_OFFLINE="true",
                           RUST_ANYTHING_PYTHON_RAISE_PROBE=str(ROOT / "rust/solver-fixtures/trace_errors.py"))
        environment["PATH"] = str(python.parent) + os.pathsep + environment["PATH"]
        if tool == RETAINED_TOOL:
            manifest = json.loads((target / "rust-anything.json").read_text(encoding="utf-8"))
            environment["RUST_ANYTHING_SOURCE_ROOT"] = str(reference_mirror(manifest["unit"], ROOT / "rust" / (name + "-unit")))
        process = subprocess.run([str(tool), "gate", str(target), "--json"], cwd=ROOT, env=environment,
                                 capture_output=True, encoding="utf-8", errors="replace")
        log = AUDIT / "logs" / (name + ".log")
        log.parent.mkdir(exist_ok=True)
        log.write_text(process.stdout + process.stderr, encoding="utf-8")
        try:
            value = json.loads(process.stdout)
        except json.JSONDecodeError:
            raise RuntimeError(f"Gate {name} failed before JSON: {(process.stdout + process.stderr)[-7000:]}")
        write(AUDIT / (name + ".json"), value)
        if process.returncode or not value["passed"]:
            raise RuntimeError(f"Gate {name} failed: {value}")
        if pin() != start:
            raise RuntimeError(f"Production changed while gating {name}; receipt is stale")
        result[name] = dict(passed=True, checks=len(value["checks"]), tool_sha256=digest(tool),
                            source_pin_sha256=version,
                            cases=sum(1 for line in (target / "cases.jsonl").read_text(encoding="utf-8").split("\n") if line))
        delta_passed = not transition or all(result.get(unit, {}).get("source_pin_sha256") == version for unit in DELTA_NAMES)
        write(aggregate, dict(passed=set(BASE_NAMES).issubset(result) and delta_passed,
                              source_pin_sha256=version, gates=result, base_adapters=len(BASE_NAMES),
                              verifier_sha256=digest(Path(__file__)),
                              required_delta_gates=list(DELTA_NAMES) if transition else [], source_transition=transition))
        print(f"Affected gate {name}: {len(value['checks'])}/{len(value['checks'])} passed", flush=True)


if __name__ == "__main__":
    main()
