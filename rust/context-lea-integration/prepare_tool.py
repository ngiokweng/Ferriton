"""Rebuild the scoped rust-anything 3.3.0 gate tool from cached published sources."""

from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def digest(path):
    """Return the SHA-256 of the published or patched source file."""
    return sha256(path.read_bytes()).hexdigest()


def main():
    """Verify upstream inputs, apply the retained patch and build with a larger Windows stack."""
    metadata = json.loads((HERE / "tool.json").read_text(encoding="utf-8"))
    cargo_dir = Path(os.environ.get("CARGO_HOME", str(Path.home() / ".cargo")))
    source, = (cargo_dir / "registry/src").glob("*/rust-anything-3.3.0")
    for name, hashes in metadata["sources"].items():
        assert digest(source / name) == hashes["upstream"], name
    assert digest(HERE / "tool.patch") == metadata["patch_sha256"]
    target = HERE / "tool-source"
    shutil.copytree(source, target, dirs_exist_ok=True)
    subprocess.run(["git", "apply", "--directory=rust/context-lea-integration/tool-source",
                    str(HERE / "tool.patch")], cwd=ROOT, check=True)
    with (target / "Cargo.toml").open("a", encoding="utf-8", newline="\n") as output:
        output.write("\n[workspace]\n")
    for name, hashes in metadata["sources"].items():
        assert digest(target / name) == hashes["patched"], name
    subprocess.run(["cargo", "rustc", "--manifest-path", str(target / "Cargo.toml"),
                    "--target-dir", str(HERE / "tool-target"), "--bin", "rust-anything",
                    "--locked", "--offline", "--", "-C", "link-arg=/STACK:16777216"],
                   cwd=ROOT, check=True)
    receipt = {"executable_sha256": digest(HERE / "tool-target/debug/rust-anything.exe"),
               "patch_sha256": metadata["patch_sha256"],
               "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
               "windows_linker_stack_bytes": 16777216}
    (HERE / "tool-build.json").write_text(json.dumps(receipt, indent=2) + "\n",
                                         encoding="utf-8", newline="\n")
    print(receipt["executable_sha256"])


if __name__ == "__main__":
    main()
