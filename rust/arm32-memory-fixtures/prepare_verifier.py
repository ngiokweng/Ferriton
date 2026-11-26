"""Reuse the established milestone runner under a new preservation boundary."""

from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main():
    """Create the capability verifier without modifying historical verification scripts."""
    source = (ROOT / "rust/aarch64-simd-unit/verify.py").read_text(encoding="utf-8")
    source = source.replace("aarch64-simd", "arm32-memory").replace("aarch64_simd", "arm32_memory").replace("AARCH64_SIMD", "ARM32_MEMORY").replace("F4i", "F4j").replace("f4i_", "f4j_").replace("f4i-gates", "f4j-gates")
    begin = source.index("def preserve():")
    end = source.index("\ndef legacy():", begin)
    source = source[:begin] + '''def preserve():
    """Verify entry bytes, native pins and the preimplementation recording seal."""
    assert sys.version.split()[0] == "3.14.6"
    baseline = read(AUDIT / "baseline.json")
    approved = set(baseline["approved"])
    for name, wanted in baseline["files"].items():
        path = AUDIT / "before" / name if name in approved else ROOT / name
        assert digest(path) == wanted, "Historical artifact changed: " + name
    for name, wanted in read(FIXTURES / "recording-seal.json")["sha256"].items():
        assert digest(ROOT / name) == wanted, "Sealed native artifact changed: " + name
    native = ROOT / "rust/oracle-native/triton-pinned"
    assert run("git", "-C", native, "rev-parse", "HEAD", log="native-revision").strip() == "0ff0315021c416995e169334b25eb84f818caaeb"
    for name, wanted in read(ROOT / "rust/source-lock.json").items():
        assert digest(native / name) == wanted, name
    import tomllib
    old = tomllib.loads((AUDIT / "before/Cargo.lock").read_text(encoding="utf-8-sig"))
    new = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8-sig"))
    added = [p for p in new["package"] if p not in old["package"]]
    assert len(added) == 1 and added[0]["name"] == "ferriton-arm32-memory", added
    new["package"].remove(added[0])
    assert new == old, "Existing dependencies changed"
    write(AUDIT / "preservation.json", dict(passed=True, initial_files=len(baseline["files"]),
        before_images=len(approved), historical_recordings_bindings_verifiers_unchanged=True,
        generated_cargo_caches_excluded=True, native_recording_sealed_before_dispatch_wiring=True,
        only_new_verification_package_in_lockfile=True))

''' + source[end:]
    source = source.replace('("aarch64-system", "aarch64-memory",', '("aarch64-simd", "aarch64-system", "aarch64-memory",')
    source = source.replace('if name in ("aarch64-system",', 'if name in ("aarch64-simd", "aarch64-system",')
    source = source.replace('"rust/arm-context-core/src/execution.rs",\n               "rust/arm-context-core/src/execution_simd.rs", "rust/arm-context-core/tests/arm32_memory.rs",',
        '"rust/arm-context-core/src/execution_arm32.rs",\n               "rust/arm-context-core/src/execution_arm32_memory.rs", "rust/arm-context-core/tests/arm32_memory.rs",')
    source = source.replace("AArch64 native SIMD programs", "ARM32/Thumb packet memory and exclusive updates")
    source = source.replace('    final_replay_path = AUDIT / "final-rust-replay.json"', '''    arm32_dispatch = read(AUDIT / "arm32-dispatch-inventory.json")
    assert arm32_dispatch["passed"] and arm32_dispatch["rust_routed_ids"] == 77
    for name, wanted in arm32_dispatch["source_sha256"].items():
        assert digest(ROOT / name) == wanted, "Changed after ARM32 dispatch audit: " + name
    final_replay_path = AUDIT / "final-rust-replay.json"''')
    source = source.replace('        "native_dispatch_inventory": dispatch,', '        "native_dispatch_inventory": dispatch,\n        "arm32_dispatch_inventory": arm32_dispatch,')
    (ROOT / "rust/arm32-memory-unit/verify.py").write_text(source, encoding="utf-8")


if __name__ == "__main__":
    main()
