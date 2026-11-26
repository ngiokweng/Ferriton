"""Embed pinned guest data and configure the generated verification crate."""

import hashlib
import json
from pathlib import Path
import re
import shutil

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def main():
    """Extract source literals, verify native equality and install independent Rust data."""
    seal = json.loads((HERE / "recording-seal.json").read_text())
    native = ROOT / "rust/oracle-native/triton-pinned"
    source = native / "src/libtriton/stubs/aarch64-libc.cpp"
    text = source.read_text(encoding="utf-8")
    body = re.search(r"code\s*=\s*\{(.*?)\};", text, re.S).group(1)
    code = bytes(int(value, 16) for value in re.findall(r"0x([0-9A-Fa-f]{2})\b", body))
    symbols = sorted((name, int(offset, 16)) for name, offset in re.findall(r'\{"([^"]+)",\s*(0x[0-9A-Fa-f]+)\}', text))
    assert len(code) == seal["code_bytes"] and hashlib.sha256(code).hexdigest() == seal["code_sha256"]
    assert len(symbols) == seal["symbols"]
    catalog = next(json.loads(json.loads(line)["ok"]) for line in (ROOT / "rust/libc-stubs-unit/cases.jsonl").read_text(encoding="utf-8").splitlines() if '"catalog"' in json.loads(line)["args"][0])
    assert catalog == [len(code), [[name, str(offset)] for name, offset in symbols]]
    folder = ROOT / "rust/arm-context-core/src/stubs"
    folder.mkdir(exist_ok=True)
    (folder / "aarch64-libc.bin").write_bytes(code)
    (folder / "symbols.rs").write_text('/// Complete native symbol offsets in lexicographic name order.\npub const SYMBOLS: &[(&str, u64)] = &[\n' + ''.join(f'    ("{name}", 0x{offset:x}),\n' for name, offset in symbols) + '];\n', encoding="utf-8")
    shutil.copyfile(native / "LICENSE.txt", folder / "LICENSE-TRITON.txt")
    provenance = dict(source="Triton", revision="0ff0315021c416995e169334b25eb84f818caaeb", source_file="src/libtriton/stubs/aarch64-libc.cpp", source_sha256=hashlib.sha256(source.read_bytes()).hexdigest(), code_sha256=seal["code_sha256"], code_bytes=len(code), symbols=len(symbols), extraction="Literal source bytes and all std::map entries; checked against pinned native STUBS before Rust implementation.", license="Apache-2.0; LICENSE-TRITON.txt")
    (folder / "provenance.json").write_text(json.dumps(provenance, indent=2) + "\n")
    path = ROOT / "rust/arm-context-core/src/lib.rs"
    text = path.read_text(encoding="utf-8")
    assert "pub mod stubs;" not in text
    path.write_text(text.replace("mod taint;", "mod taint;\n\npub mod stubs;", 1), encoding="utf-8")
    path = ROOT / "Cargo.toml"
    text = path.read_text(encoding="utf-8-sig")
    if '"rust/libc-stubs-unit"' not in text:
        path.write_text(text.replace("members = [", 'members = ["rust/libc-stubs-unit", ', 1), encoding="utf-8")
    path = ROOT / "rust/libc-stubs-unit/Cargo.toml"
    text = path.read_text(encoding="utf-8")
    text = text.replace('[profile.release]', 'ferriton-arm-context-core = { path = "../arm-context-core" }\nferriton-ast-foundation-core = { path = "../ast-foundation-core" }\nserde_json = { version = "1", features = ["raw_value"] }\n\n[profile.release]')
    path.write_text(text, encoding="utf-8")
    generated = HERE / "generated-bindings-seal.json"
    generated.write_text(json.dumps({p.relative_to(ROOT).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in (ROOT / "rust/libc-stubs-unit/src/lib.rs", ROOT / "rust/libc-stubs-unit/build.rs", ROOT / "rust/libc-stubs-unit/python/ferriton_libc_stubs/__init__.py")}, indent=2) + "\n")
    print(f"Embedded all {len(code)} code bytes and {len(symbols)} native symbols", flush=True)


if __name__ == "__main__":
    main()
