"""Prepare a sealed SDK snapshot for stage profiling and release/LTO diagnostics."""

import hashlib
import json
from pathlib import Path
import re
import shutil
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).parent
BUILD = ROOT / "target/r12-libc-profile"
ARCHIVE = ROOT / "target/distribution/ferriton-0.1.0-sdk.zip"
LABELS = ["decode", "semantics", "capstone_create", "capstone_disasm", "capstone_detail",
          "operand_build", "register_json", "immediate_json", "typed_register", "register_id_name",
          "register_name_lookup", "capstone_register_lookup", "concrete_register_read", "concrete_register_write",
          "adapter_parse", "image_load", "image_read", "context_init", "instruction_materialization",
          "guest_fetch", "adapter_register_read", "output_json", "scenario", "ast_initialize", "ast_collect"]


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    BUILD.mkdir(parents=True, exist_ok=True)
    sdk = BUILD / "ferriton-0.1.0-sdk"
    if sdk.exists():
        raise RuntimeError("The profile snapshot already exists; preserve it and select another build directory")
    with zipfile.ZipFile(ARCHIVE) as bundle:
        bundle.extractall(BUILD)
    inventory = json.loads((sdk / "SDK-MANIFEST.json").read_text(encoding="utf-8"))
    for row in inventory["files"]:
        if digest(sdk / row["path"]) != row["sha256"]:
            raise RuntimeError("SDK snapshot hash mismatch: " + row["path"])
    origins = []
    consumer = sdk / "libc-profile-consumer"
    (consumer / "src").mkdir(parents=True)
    for name, unit in (("libc", "libc-stubs-execution-unit"), ("ast", "ast-lowlevel-unit")):
        source = ROOT / "rust" / unit / "src/port.rs"
        destination = consumer / "src" / (name + ".rs")
        shutil.copyfile(source, destination)
        origins.append({"source": source.relative_to(ROOT).as_posix(), "copied_sha256": digest(destination)})
    manifest = sdk / "Cargo.toml"
    text = manifest.read_text(encoding="utf-8")
    text = text.replace('members = [', 'members = ["ferriton-profile", "libc-profile-consumer", ')
    text += '\n[profile.thin]\ninherits = "release"\nlto = "thin"\ncodegen-units = 1\n'
    text += '\n[profile.instrumented]\ninherits = "release"\ndebug = 1\n'
    manifest.write_text(text, encoding="utf-8")
    for name in ("arm-context-core", "aarch64-core", "ast-foundation-core"):
        path = sdk / "rust" / name / "Cargo.toml"
        text = path.read_text(encoding="utf-8")
        text = text.replace('[dependencies]', '[dependencies]\nferriton-profile = { path = "../../ferriton-profile", optional = true }', 1)
        if '[features]' in text:
            text = text.replace('[features]', '[features]\nstage-profile = ["dep:ferriton-profile"]', 1)
        else:
            text += '\n[features]\nstage-profile = ["dep:ferriton-profile"]\n'
        path.write_text(text, encoding="utf-8")
    (consumer / "Cargo.toml").write_text('''[package]
name = "ferriton-libc-profile"
version = "0.0.0"
edition = "2024"

[features]
stage-profile = ["ferriton-arm-context-core/stage-profile", "ferriton-aarch64-core/stage-profile", "ferriton-ast-foundation-core/stage-profile"]

[dependencies]
ferriton-profile = { path = "../ferriton-profile" }
ferriton-arm-context-core = { path = "../rust/arm-context-core" }
ferriton-aarch64-core = { path = "../rust/aarch64-core" }
ferriton-ast-foundation-core = { path = "../rust/ast-foundation-core" }
ferriton-numeric-core = { path = "../rust/numeric-core" }
num-bigint = "0.4"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
''', encoding="utf-8")
    probe = sdk / "ferriton-profile"
    (probe / "src").mkdir(parents=True)
    (probe / "Cargo.toml").write_text('[package]\nname="ferriton-profile"\nversion="0.0.0"\nedition="2024"\n', encoding="utf-8")
    label_source = ",".join(json.dumps(label) for label in LABELS)
    (probe / "src/lib.rs").write_text('''use std::{sync::atomic::{AtomicU64,Ordering},time::Instant};
const COUNT:usize=''' + str(len(LABELS)) + ''';
static NS:[AtomicU64;COUNT]=[const{AtomicU64::new(0)};COUNT];
static CALLS:[AtomicU64;COUNT]=[const{AtomicU64::new(0)};COUNT];
pub const LABELS:[&str;COUNT]=[''' + label_source + '''];
pub struct Guard{index:usize,start:Instant}
impl Guard{pub fn new(index:usize)->Self{Self{index,start:Instant::now()}}}
impl Drop for Guard{fn drop(&mut self){NS[self.index].fetch_add(self.start.elapsed().as_nanos() as u64,Ordering::Relaxed);CALLS[self.index].fetch_add(1,Ordering::Relaxed);}}
pub fn reset(){for n in NS.iter().chain(CALLS.iter()){n.store(0,Ordering::Relaxed);}}
pub fn rows()->Vec<(&'static str,u64,u64)>{(0..COUNT).map(|i|(LABELS[i],NS[i].load(Ordering::Relaxed),CALLS[i].load(Ordering::Relaxed))).collect()}
''', encoding="utf-8")
    driver = HERE / "libc-profile-driver.rs"
    shutil.copyfile(driver, consumer / "src/main.rs")
    origins.append({"source": driver.relative_to(ROOT).as_posix(), "copied_sha256": digest(consumer / "src/main.rs")})
    patches = []

    def guard(label):
        return '\n        #[cfg(feature = "stage-profile")]\n        let _stage_profile = ferriton_profile::Guard::new(' + str(LABELS.index(label)) + ');\n'

    def instrument(path, pattern, label):
        text = path.read_text(encoding="utf-8")
        matches = list(re.finditer(pattern + r"[\s\S]*?\{", text))
        if len(matches) != 1:
            raise RuntimeError(f"Expected one {label} function, found {len(matches)}")
        match = matches[0]
        text = text[:match.end()] + guard(label) + text[match.end():]
        path.write_text(text, encoding="utf-8")
        patches.append({"path": path.relative_to(sdk).as_posix(), "label": label})

    def replace(path, old, new, label):
        text = path.read_text(encoding="utf-8")
        if text.count(old) != 1:
            raise RuntimeError(f"Expected one {label} stage anchor")
        path.write_text(text.replace(old, new), encoding="utf-8")
        patches.append({"path": path.relative_to(sdk).as_posix(), "label": label})

    context = sdk / "rust/arm-context-core/src/lib.rs"
    execution = sdk / "rust/arm-context-core/src/execution.rs"
    a64 = sdk / "rust/aarch64-core/src/port.rs"
    ast = sdk / "rust/ast-foundation-core/src/port.rs"
    libc = consumer / "src/libc.rs"
    instrument(context, r"fn disassemble_live\(", "decode")
    instrument(execution, r"fn build_execution_live\(", "semantics")
    instrument(context, r"fn apply_instruction_update\(", "instruction_materialization")
    for pattern, label in ((r"(?m)^    fn name\(self\)", "register_id_name"), (r"fn register_named\(", "register_name_lookup"),
                           (r"fn capstone_register\(", "capstone_register_lookup"), (r"fn register_with_properties\(", "register_json"),
                           (r"fn imm\(", "immediate_json"), (r"fn decoded_register\(", "typed_register"),
                           (r"fn operand\(", "operand_build"), (r"fn read_concrete_register_value\(", "concrete_register_read"),
                           (r"fn write_concrete_register_value\(", "concrete_register_write")):
        instrument(a64, pattern, label)
    for expression, label in (("let cs = Capstone::new()", "capstone_create"), ("let instructions = cs\n", "capstone_disasm"), ("let detail = cs\n", "capstone_detail")):
        text = a64.read_text(encoding="utf-8")
        start = text.index(expression, text.index("fn decode_resolved("))
        end = text.index("?;", start) + 2
        statement = text[start:end]
        prefix, value = statement.split(" = ", 1)
        replace(a64, statement, prefix + " = {" + guard(label) + value[:-1] + "};", label)
    instrument(ast, r"fn initialize_node\(", "ast_initialize")
    instrument(ast, r"pub fn collect\(", "ast_collect")
    instrument(libc, r"fn parse\(", "adapter_parse")
    instrument(libc, r"pub fn scenario\(", "scenario")
    instrument(libc, r"fn register_value\(", "adapter_register_read")
    replace(libc, 'let mut ctx = ArmContext::new();\n    ctx.set_architecture(Architecture::Aarch64);',
            'let mut ctx = {' + guard("context_init") + 'let mut ctx = ArmContext::new(); ctx.set_architecture(Architecture::Aarch64); ctx };', "context_init")
    replace(libc, 'ctx.write_memory_area(arg.base, libc::CODE, false)?;',
            '{' + guard("image_load") + 'ctx.write_memory_area(arg.base, libc::CODE, false)?;}', "image_load")
    replace(libc, 'let actual = ctx.read_memory_area(arg.base, libc::CODE.len(), false)?;',
            'let actual = {' + guard("image_read") + 'ctx.read_memory_area(arg.base, libc::CODE.len(), false)? };', "image_read")
    replace(libc, '&ctx.read_memory_area(pc, 4, false)?,',
            '&{' + guard("guest_fetch") + 'ctx.read_memory_area(pc, 4, false)? },', "guest_fetch")
    replace(libc, 'Ok(json!({"calls": results, "memory": memory, "image_changes": changed}).to_string())',
            'Ok({' + guard("output_json") + 'json!({"calls": results, "memory": memory, "image_changes": changed}).to_string() })', "output_json")
    receipt = {"sdk_archive": str(ARCHIVE.relative_to(ROOT)), "sdk_archive_sha256": digest(ARCHIVE),
               "sdk_manifest_sha256": digest(sdk / "SDK-MANIFEST.json"), "sdk_files_verified": len(inventory["files"]),
               "snapshot": str(sdk), "adapter_sources_at_copy": origins, "instrumentation": patches,
               "profile_source_sha256": {str(p.relative_to(sdk)): digest(p) for p in sdk.rglob("*") if p.is_file()},
               "note": "SDK source is the archived accepted snapshot, not current live source; stage timers are inactive outside stage-profile feature."}
    (HERE / "libc-profile-snapshot.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"snapshot": str(sdk), "source_files": len(receipt["profile_source_sha256"]), "stages": LABELS}, indent=2))


if __name__ == "__main__":
    main()
