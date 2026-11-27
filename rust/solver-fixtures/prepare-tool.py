"""Build an isolated rust-anything 5.0.0 with executed caught-raise coverage support."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess

ROOT=Path(__file__).resolve().parents[2]
source=next((Path.home() / ".cargo/registry/src").glob("*/rust-anything-5.0.0"))
destination=ROOT / "target/solver-tool-src"
shutil.copytree(source,destination,dirs_exist_ok=True)
error_paths=destination / "src/error_paths.rs"
error_paths.write_text(error_paths.read_text(),newline="\n")
patch=ROOT / "rust/solver-fixtures/caught-raise-tool.patch"
normalized=ROOT / "target/solver-tool.patch"
normalized.write_text(patch.read_text(),newline="\n")
subprocess.run(["git","apply","--directory=target/solver-tool-src",str(normalized)],cwd=ROOT,check=True)
manifest=destination / "Cargo.toml"
manifest.write_text(manifest.read_text()+"\n[workspace]\n")
subprocess.run(["cargo","rustc","--bin","rust-anything","--manifest-path",str(manifest),"--target-dir",str(ROOT / "target/solver-tool"),"--locked","--offline","--","-C","link-arg=/STACK:16777216"],cwd=ROOT,check=True)
receipt={"version":"5.0.0","upstream_error_paths_sha256":hashlib.sha256((source / "src/error_paths.rs").read_bytes()).hexdigest(),"patch_sha256":hashlib.sha256(patch.read_bytes()).hexdigest(),"probe_sha256":hashlib.sha256((patch.parent / "trace_errors.py").read_bytes()).hexdigest()}
(ROOT / "rust/solver-integration/tool.json").write_text(json.dumps(receipt,indent=2)+"\n")
