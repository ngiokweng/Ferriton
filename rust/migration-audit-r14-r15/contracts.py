"""Check the reviewed module contract and its source inventory, without native tools.

The inventory is a source-change detector, not an API-equivalence coverage metric.
Use --native-root to additionally verify the complete original header denominator.
Only --refresh writes the reviewed inventory; ordinary validation never blesses drift.
"""
from __future__ import annotations

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
CONTRACTS = HERE / "contracts.json"
INVENTORY = HERE / "contracts-inventory.json"
PUBLIC = re.compile(
    r"(?m)^[ \t]*pub\s+((?:(?:async|unsafe|const)\s+)*fn|struct|enum|trait|type|const|static|mod|use)"
    r"\s+([A-Za-z_][A-Za-z_0-9]*)"
)


def digest(path: Path) -> str:
    # Source provenance is independent of the checkout's newline conversion.
    data = path.read_bytes().replace(b"\r\n", b"\n")
    return hashlib.sha256(data).hexdigest()


def relative(path: Path) -> str:
    return path.resolve().relative_to(ROOT).as_posix()


def load(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def production_inventory() -> list[dict]:
    packages = []
    manifests = sorted((ROOT / "rust").glob("*-core/Cargo.toml"))
    manifests.append(ROOT / "rust/ferriton/Cargo.toml")
    for manifest in manifests:
        settings = tomllib.loads(manifest.read_text(encoding="utf-8"))
        library = (manifest.parent / settings.get("lib", {}).get("path", "src/lib.rs")).resolve()
        sources = sorted(library.parent.rglob("*.rs"))
        # A shared port directory also contains the PyO3 entry point, which the
        # production core does not compile. Keep inline cfg/test scopes visible:
        # this is a syntactic source inventory, not a resolved Rust API listing.
        if not library.is_relative_to(manifest.parent):
            sources = [path for path in sources if path.name != "lib.rs"]
        if (manifest.parent / "build.rs").is_file():
            sources.append(manifest.parent / "build.rs")
            sources.sort()
        files = []
        for path in sources:
            text = path.read_text(encoding="utf-8")
            declarations = [
                {"kind": match[1], "name": match[2],
                 "line": text.count("\n", 0, match.start()) + 1}
                for match in PUBLIC.finditer(text)
            ]
            files.append({"path": relative(path), "sha256_lf": digest(path),
                          "public_declaration_candidates": declarations})
        packages.append({"package": settings["package"]["name"],
                         "manifest": relative(manifest), "manifest_sha256_lf": digest(manifest),
                         "library": relative(library), "sources": files})
    return packages


def header_classification(contracts: dict) -> dict[str, str]:
    classification = {}
    for contract in contracts["contracts"]:
        for header in contract["native_headers"]:
            if header in classification:
                raise ValueError(f"Header classified twice: {header}")
            classification[header] = contract["id"]
    return classification


def native_inventory(native_root: Path, contracts: dict) -> dict:
    headers = native_root / "src/libtriton/includes/triton"
    classification = header_classification(contracts)
    actual = {path.name: path for path in headers.iterdir() if path.is_file()}
    if set(actual) != set(classification):
        raise ValueError(f"Native header scope changed: unclassified={sorted(set(actual) - set(classification))}; "
                         f"missing={sorted(set(classification) - set(actual))}")
    revision = subprocess.check_output(
        ["git", "-C", str(native_root), "rev-parse", "HEAD"], text=True).strip()
    if revision != contracts["native_revision"]:
        raise ValueError(f"Native revision differs: {revision}")
    test_mapping = {row["path"]: row for row in contracts["original_caller_tests"]}
    actual_tests = {path.relative_to(native_root).as_posix(): path
                    for path in (native_root / "src/testers/unittests").glob("test_*.py")}
    if set(test_mapping) != set(actual_tests):
        raise ValueError(f"Original caller test scope changed: "
                         f"unclassified={sorted(set(actual_tests) - set(test_mapping))}; "
                         f"missing={sorted(set(test_mapping) - set(actual_tests))}")
    return {"revision": revision, "directory": "src/libtriton/includes/triton",
            "headers": [{"name": name, "contract": classification[name],
                         "sha256_lf": digest(path)} for name, path in sorted(actual.items())],
            "original_caller_tests": [{"path": name, "contracts": test_mapping[name]["contracts"],
                                       "disposition": test_mapping[name]["disposition"],
                                       "sha256_lf": digest(path)}
                                      for name, path in sorted(actual_tests.items())]}


def validate(contracts: dict, inventory: dict, native_root: Path | None) -> dict:
    errors = []
    identifiers = [contract["id"] for contract in contracts["contracts"]]
    if len(identifiers) != len(set(identifiers)):
        errors.append("Duplicate contract IDs")
    try:
        classification = header_classification(contracts)
    except ValueError as error:
        errors.append(str(error))
        classification = {}
    for contract in contracts["contracts"]:
        for field in ("scope", "boundary", "disposition"):
            if not contract.get(field):
                errors.append(f"Missing {field}: {contract['id']}")
        for item in contract["evidence"]:
            if not (ROOT / item).is_file():
                errors.append(f"Evidence absent: {contract['id']}: {item}")
        for anchor in contract["rust_anchors"]:
            path = ROOT / anchor["path"]
            if not path.is_file() or anchor["text"] not in path.read_text(encoding="utf-8"):
                errors.append(f"Rust anchor absent: {contract['id']}: {anchor}")
    for row in contracts["original_caller_tests"]:
        if not row["disposition"] or not set(row["contracts"]).issubset(set(identifiers)):
            errors.append(f"Original caller test disposition invalid: {row['path']}")
    current = production_inventory()
    if inventory.get("production") != current:
        errors.append("Production source/declaration inventory changed; review contracts before --refresh")
    if inventory.get("contracts_sha256_lf") != digest(CONTRACTS):
        errors.append("Reviewed contracts changed without refreshing the inventory")
    recorded_headers = {row["name"]: row["contract"] for row in inventory["native"]["headers"]}
    if recorded_headers != classification:
        errors.append("Native header classification differs from the reviewed inventory")
    recorded_tests = {row["path"]: (row["contracts"], row["disposition"])
                      for row in inventory["native"]["original_caller_tests"]}
    expected_tests = {row["path"]: (row["contracts"], row["disposition"])
                      for row in contracts["original_caller_tests"]}
    if recorded_tests != expected_tests:
        errors.append("Original caller tests differ from their reviewed dispositions")
    if native_root:
        try:
            if native_inventory(native_root, contracts) != inventory["native"]:
                errors.append("Native header content changed from the recorded revision")
        except (ValueError, OSError, subprocess.CalledProcessError) as error:
            errors.append(str(error))
    facade = tomllib.loads((ROOT / "rust/ferriton/Cargo.toml").read_text(encoding="utf-8"))
    core_names = {row["package"] for row in current if row["package"] != "ferriton"}
    if set(facade["dependencies"]) != core_names:
        errors.append("Facade dependencies no longer cover exactly the production cores")
    if facade["features"].get("default") != []:
        errors.append("Facade backends are no longer default-off")
    for feature in ("z3", "bitwuzla", "llvm"):
        if not facade["features"].get(feature):
            errors.append(f"Facade feature absent: {feature}")
    # Current status rows must not repeat the superseded implementation blockers.
    current_map = (ROOT / "rust/MAP.md").read_text(encoding="utf-8")
    glossary = (ROOT / "rust/GLOSSARY.md").read_text(encoding="utf-8")
    if "| ARM instruction semantics / IR integration | Open; blocked on engines |" in current_map:
        errors.append("MAP still reports delivered ARM execution as blocked")
    if "| Unified standalone Rust library | Open; blocked on required units |" in current_map:
        errors.append("MAP still reports the delivered Rust library as blocked")
    if "remaining ISA execution stays open" in glossary:
        errors.append("Glossary still reports delivered ISA dispatch as open")
    files = [file for package in current for file in package["sources"]]
    unique_files = {file["path"] for file in files}
    source_paths = {ROOT / row["path"] for row in files}
    source_paths.update(ROOT / row["manifest"] for row in current)
    source_paths.update({CONTRACTS, INVENTORY, Path(__file__).resolve()})
    source_paths.add(HERE / "contracts-tests.py")
    denominators = {"reviewed_capability_contracts": len(identifiers),
                    "original_include_files": len(classification),
                    "original_caller_test_files": len(expected_tests),
                    "production_cores": len(core_names), "rust_facades": 1,
                    "production_source_files": len(unique_files)}
    statuses = contracts.get("audit_status", [])
    if {row["id"] for row in statuses} != {f"R{number:02d}" for number in range(1, 16)}:
        errors.append("Audit status must disposition all R01..R15 items")
    for row in statuses:
        for path in row["evidence"]:
            if not (ROOT / path).is_file():
                errors.append(f"Audit status evidence absent: {row['id']}: {path}")
    return {"schema": "ferriton/contracts-validation@1", "passed": not errors,
            "errors": errors, "contracts": len(identifiers),
            "contract_dispositions": dict(Counter(row["disposition"] for row in contracts["contracts"])),
            "native_headers_classified": len(classification),
            "native_header_contents_checked": bool(native_root),
            "production_cores": len(core_names), "facades": 1,
            "production_source_files": len(unique_files),
            "public_declaration_candidates": sum(len(row["public_declaration_candidates"]) for row in files),
            "denominators": denominators, "status_count": len(statuses), "audit_status": statuses,
            "metric_limit": "Header/source/contract counts are inventory denominators, not callable API coverage or behavioral equivalence.",
            "contracts_sha256_lf": digest(CONTRACTS), "inventory_sha256_lf": digest(INVENTORY),
            "hash_normalization": "CRLF converted to LF; all other bytes retained",
            "source_sha256": {relative(path): digest(path) for path in sorted(source_paths)}}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--native-root", type=Path,
                        help="Optional clean source checkout for exact native header and revision verification")
    parser.add_argument("--refresh", action="store_true",
                        help="After reviewing source/API changes, replace the maintained source inventory")
    parser.add_argument("--output", type=Path, default=HERE / "contracts-validation.json")
    args = parser.parse_args()
    contracts = load(CONTRACTS)
    if args.refresh:
        if not args.native_root:
            parser.error("--refresh requires --native-root to classify every actual original header")
        inventory = {"schema": "ferriton/contracts-inventory@1",
                     "contracts_sha256_lf": digest(CONTRACTS),
                     "native": native_inventory(args.native_root, contracts),
                     "production": production_inventory()}
        INVENTORY.write_text(json.dumps(inventory, indent=2) + "\n", encoding="utf-8")
    result = validate(contracts, load(INVENTORY), args.native_root)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({key: result[key] for key in
                      ("passed", "errors", "denominators", "status_count",
                       "native_header_contents_checked", "public_declaration_candidates")},
                     ensure_ascii=False))
    return 0 if result["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
