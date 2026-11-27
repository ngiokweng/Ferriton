"""Resume unchanged affected gates with isolated short Windows build-cache paths."""

import argparse
import hashlib
import importlib.util
import json
import re
import shutil
from pathlib import Path


HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("r1r3_joint_verifier", HERE / "verify.py")
verifier = importlib.util.module_from_spec(spec)
spec.loader.exec_module(verifier)


def historical_forms_delta(name, value):
    """Recognize the six preserved MOV-lane observations without changing their failed status."""
    checks = value.get("checks", [])
    failed = [check for check in checks if not check["passed"]]
    return (name == "arm-instruction-forms" and not value["passed"] and len(checks) == 14
            and len(failed) == 1 and failed[0]["name"] == "behavior"
            and failed[0]["detail"] == "33272/33278 recorded cases match")


def prepare_adapter(name):
    """Copy the unchanged adapter and prior test floor using the joint verifier's isolation rules."""
    original = verifier.ROOT / "rust" / (name + "-unit")
    target = verifier.AUDIT / "gated" / original.name
    target.mkdir(parents=True, exist_ok=True)
    for filename in ("Cargo.toml", "build.rs", "rust-anything.json", "recorded-from.json", "cases.jsonl"):
        if (original / filename).exists():
            shutil.copyfile(original / filename, target / filename)
    for folder in ("src", "data", "python"):
        if (original / folder).exists():
            shutil.copytree(original / folder, target / folder, dirs_exist_ok=True)
    floor = original / ".rust-anything/tests.json"
    if floor.exists():
        (target / ".rust-anything").mkdir(exist_ok=True)
        shutil.copyfile(floor, target / ".rust-anything/tests.json")
    for source in (original / "src").rglob("*.rs"):
        for relative in re.findall(r'include_(?:str|bytes)!\(\s*"([^"\n]+)"\s*\)', source.read_text(encoding="utf-8")):
            destination = ((target / source.relative_to(original)).parent / relative).resolve()
            if not destination.is_relative_to(verifier.AUDIT):
                raise RuntimeError(f"Include escaped isolated gate folder: {destination}")
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile((source.parent / relative).resolve(), destination)
    cargo = (target / "Cargo.toml").read_text(encoding="utf-8-sig")
    cargo = re.sub(r'path = "([^"]+)"', lambda match: 'path = "' + (original / match[1]).resolve().as_posix() + '"', cargo)
    cargo += '\n[workspace]\n\n[patch.crates-io]\ncapstone = { path = "' + (verifier.ROOT / "rust/vendor/capstone").as_posix() + '" }\n'
    (target / "Cargo.toml").write_text(cargo, encoding="utf-8")
    shutil.copyfile(verifier.ROOT / "Cargo.lock", target / "Cargo.lock")
    manifest = verifier.read(target / "rust-anything.json")
    if "size_sources" in manifest:
        manifest["size_sources"] = [str((original / path).resolve()) for path in manifest["size_sources"]]
    verifier.write(target / "rust-anything.json", manifest)
    return original, target


def main():
    """Reuse verified receipts and execute every remaining gate under the same source pin."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run-id", required=True)
    parser.add_argument("--retain-forms-mov-delta", action="store_true")
    arguments = parser.parse_args()
    if len(arguments.run_id) != 16 or any(char not in "0123456789abcdef" for char in arguments.run_id):
        raise RuntimeError("Run ID must be the existing 16-character source-pin prefix.")
    verifier.AUDIT = HERE / "runs" / arguments.run_id
    pin = verifier.read(verifier.AUDIT / "source-pin.json")
    if verifier.source_pin() != pin:
        raise RuntimeError("Current sources differ from the original affected-gates run.")
    version = hashlib.sha256(json.dumps(pin, sort_keys=True).encode()).hexdigest()
    if not version.startswith(arguments.run_id):
        raise RuntimeError("Run folder does not match its source pin.")
    verifier.preserve()
    receipt = verifier.AUDIT / "affected-gates.json"
    completed = verifier.read(receipt) if receipt.exists() else {}
    names = ("ast-foundation", "ast-array", "ast-transform", "symbolic-export", "solver", "synthesis",
             "llvm", "aarch64-dataflow", "arm-instruction-forms", "ir-builder", "concolic")
    if not set(completed).issubset(names):
        raise RuntimeError("Unexpected gate in existing receipt.")
    for name, value in completed.items():
        log = verifier.AUDIT / "logs" / ("gate-retained-" + name + ".log")
        allowed_delta = arguments.retain_forms_mov_delta and historical_forms_delta(name, value)
        if not allowed_delta and (not value["passed"] or not all(check["passed"] for check in value["checks"])):
            raise RuntimeError("Cannot reuse a failed gate: " + name)
        if verifier.read(log) != value:
            raise RuntimeError("Existing receipt differs from its complete gate output: " + name)

    provenance = {"helper_sha256": verifier.digest(__file__), "reused": {}, "executed": {},
                  "historical_behavior_failures": {}}
    result = {}
    for name in names:
        log = "gate-retained-" + name
        log_path = verifier.AUDIT / "logs" / (log + ".log")
        if name in completed:
            value = completed[name]
            provenance["reused"][name] = verifier.digest(log_path)
        elif (arguments.retain_forms_mov_delta and name == "arm-instruction-forms" and log_path.exists()
              and historical_forms_delta(name, verifier.read(log_path))):
            value = verifier.read(log_path)
            provenance["reused"][name] = verifier.digest(log_path)
        else:
            original, target = prepare_adapter(name)
            tool = verifier.TOOL if name in {"solver", "synthesis", "llvm", "arm-instruction-forms"} else verifier.RETAINED_TOOL
            python = verifier.runtime(original)
            # Existing package ownership makes the historical cache fall back to
            # a crate-local path longer than the Windows linker's supported limit.
            cache = verifier.ROOT / "target/r1r3gates" / name
            provenance["executed"][name] = {"tool_sha256": verifier.digest(tool),
                                              "cache": cache.relative_to(verifier.ROOT).as_posix()}
            verifier.write(verifier.AUDIT / "affected-gates-resume.json", provenance)
            try:
                output = verifier.run(tool, "gate", target, "--json", log=log,
                                      env={"PYO3_PYTHON": python, "PATH": str(python.parent) + verifier.os.pathsep + verifier.os.environ["PATH"],
                                           "CARGO_TARGET_DIR": cache, "CARGO_NET_OFFLINE": "true",
                                           "RUST_ANYTHING_PYTHON_RAISE_PROBE": verifier.ROOT / "rust/solver-fixtures/trace_errors.py"})
                value = json.loads(output)
            except RuntimeError:
                if not (arguments.retain_forms_mov_delta and log_path.exists()
                        and historical_forms_delta(name, verifier.read(log_path))):
                    raise
                value = verifier.read(log_path)
        if not value["passed"]:
            if not (arguments.retain_forms_mov_delta and historical_forms_delta(name, value)):
                raise RuntimeError(f"Unexpected gate failure: {name}: {value}")
            provenance["historical_behavior_failures"][name] = {
                "raw_passed": False, "recorded_matches": 33272, "recorded_cases": 33278,
                "reason": "Six unchanged historical MOV-lane expectations differ from the authorized current upstream source; supplemental current-native evidence is required separately.",
            }
        result[name] = value
        verifier.write(receipt, result)
        verifier.write(verifier.AUDIT / "affected-gates-resume.json", provenance)
        print(f"Affected gate {name}: {'passed' if value['passed'] else 'preserved historical MOV-lane mismatch'}", flush=True)
    if set(result) != set(names):
        raise RuntimeError("Affected-gates phase is incomplete.")
    if verifier.source_pin() != pin or verifier.digest(__file__) != provenance["helper_sha256"]:
        raise RuntimeError("Sources or resume helper changed during affected-gates phase.")
    for name in provenance["executed"]:
        log = verifier.AUDIT / "logs" / ("gate-retained-" + name + ".log")
        provenance["executed"][name]["log_sha256"] = verifier.digest(log)
    verifier.write(verifier.AUDIT / "affected-gates-resume.json", provenance)
    verifier.write(verifier.AUDIT / "phase-pins/affected-gates.json", pin)
    verifier.write(HERE / "latest-run.json", {"folder": verifier.AUDIT.relative_to(verifier.ROOT).as_posix(),
                                            "source_run_id": version})
    passed = sum(value["passed"] for value in result.values())
    print(f"Completed affected-gates executions: {passed}/11 raw passes, {11 - passed} preserved historical behavior failure; receipts: {verifier.AUDIT}", flush=True)


if __name__ == "__main__":
    main()
