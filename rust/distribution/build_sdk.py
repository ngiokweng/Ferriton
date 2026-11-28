"""Build a relocatable production-only SDK without changing historical adapters."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[2]
VERSION = "0.1.0"
NAME = f"ferriton-{VERSION}-sdk"
CORES = sorted(path.parent for path in (ROOT / "rust").glob("*-core/Cargo.toml"))


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def build(output: Path, offline: bool = False) -> Path:
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="sdk-stage-", dir=output) as temporary:
        stage = Path(temporary) / NAME
        stage.mkdir()
        provenance = []

        def copy(source: Path, destination: Path) -> None:
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, destination)
            provenance.append({"source": source.relative_to(ROOT).as_posix(),
                               "sdk": destination.relative_to(stage).as_posix(),
                               "sha256": sha256(source)})

        def tree(source: Path, destination: Path) -> None:
            for file in sorted(source.rglob("*")):
                if file.is_file() and not any(part in {"target", ".git", "__pycache__"}
                                               for part in file.relative_to(source).parts):
                    copy(file, destination / file.relative_to(source))

        for core in CORES:
            destination = stage / "rust" / core.name
            manifest = (core / "Cargo.toml").read_text(encoding="utf-8")
            settings = tomllib.loads(manifest)
            library = settings.get("lib", {}).get("path", "src/lib.rs")
            implementation = (core / library).resolve()
            if not implementation.is_relative_to(core):
                # Materialize the shared port and its modules/assets inside this package.
                for file in sorted(implementation.parent.rglob("*.rs")):
                    if file.name != "lib.rs":  # PyO3 entry point belongs to the adapter.
                        copy(file, destination / "src" / file.relative_to(implementation.parent))
                data = implementation.parent.parent / "data"
                if data.is_dir():
                    tree(data, destination / "data")
                for asset in ("cases.jsonl", "native-cases.json"):
                    source = implementation.parent.parent / asset
                    if source.is_file():
                        copy(source, destination / asset)
                manifest = manifest.replace(f'path = "{library}"', 'path = "src/port.rs"')
            else:
                tree(core / "src", destination / "src")
            if (core / "build.rs").is_file():
                copy(core / "build.rs", destination / "build.rs")
            # Keep the SDK independent from development-only consumer fixtures.
            manifest = re.sub(r"(?ms)^\[dev-dependencies\].*?(?=^\[|\Z)", "", manifest)
            manifest = re.sub(r"(?m)^#.*\n", "", manifest)
            manifest = manifest.replace('publish = false',
                                        'publish = false\nlicense = "Apache-2.0"')
            destination.mkdir(parents=True, exist_ok=True)
            (destination / "Cargo.toml").write_text(manifest, encoding="utf-8", newline="\n")
            provenance.append({"source": (core / "Cargo.toml").relative_to(ROOT).as_posix(),
                               "sdk": (destination / "Cargo.toml").relative_to(stage).as_posix(),
                               "sha256": sha256(core / "Cargo.toml"), "transformed": True})

        tree(ROOT / "rust/ferriton", stage / "rust/ferriton")
        for vendor in ("capstone", "capstone-sys"):
            tree(ROOT / "rust/vendor" / vendor, stage / "rust/vendor" / vendor)
        copy(ROOT / "rust/arm-context-core/src/stubs/LICENSE-TRITON.txt", stage / "LICENSE-TRITON.txt")
        copy(ROOT / "rust/ferriton/README.md", stage / "README.md")
        copy(ROOT / "rust/distribution/BACKENDS.md", stage / "BACKENDS.md")
        copy(ROOT / "rust/distribution/COMPATIBILITY.md", stage / "COMPATIBILITY.md")
        (stage / "NOTICE").write_text(
            "Ferriton is a Rust port of Triton (Jonathan Salwan and contributors).\n"
            "Triton source, generated architecture metadata and guest libc image are\n"
            "derived from the Apache-2.0 licensed project; see LICENSE-TRITON.txt.\n"
            "The modified Capstone bindings and Capstone 5.0.7 retain their own\n"
            "license files under rust/vendor. Other dependencies retain their licenses.\n",
            encoding="utf-8")
        members = [f"rust/{core.name}" for core in CORES] + ["rust/ferriton"]
        (stage / "Cargo.toml").write_text(
            '[workspace]\nresolver = "2"\n'
            'exclude = ["rust/vendor/capstone", "rust/vendor/capstone-sys"]\n'
            'members = ' + json.dumps(members) + "\n",
            encoding="utf-8")
        copy(ROOT / "Cargo.lock", stage / "Cargo.lock")
        provenance[-1]["transformed"] = True
        # Prune adapter-only entries while retaining the repository's registry pins.
        # A plain copy requires Cargo to rewrite the lock before --locked can work.
        lock_command = ["cargo", "update", "--workspace", "--manifest-path", str(stage / "Cargo.toml")]
        if offline:
            lock_command.append("--offline")
        locked = subprocess.run(
            lock_command,
            capture_output=True, text=True, encoding="utf-8", errors="replace")
        if locked.returncode:
            raise RuntimeError("Could not lock the SDK dependency graph: " + locked.stderr)
        original = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8"))["package"]
        exported = tomllib.loads((stage / "Cargo.lock").read_text(encoding="utf-8"))["package"]
        registry = lambda rows: {(row["name"], row["version"], row["source"]): row.get("checksum")
                                 for row in rows if row.get("source")}
        before, after = registry(original), registry(exported)
        if any(before.get(key) != value for key, value in after.items()):
            raise RuntimeError("SDK resolution changed a registry dependency pin")
        # Check every path, not just dependency paths encountered in the current feature set.
        for manifest in stage.rglob("Cargo.toml"):
            parsed = tomllib.loads(manifest.read_text(encoding="utf-8"))
            for section in ("dependencies", "build-dependencies", "dev-dependencies"):
                for dependency in parsed.get(section, {}).values():
                    if isinstance(dependency, dict) and "path" in dependency:
                        target = (manifest.parent / dependency["path"]).resolve()
                        if not target.is_relative_to(stage) or not (target / "Cargo.toml").is_file():
                            raise RuntimeError(f"SDK dependency escapes or is absent: {manifest}: {target}")
        revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
        files = [{"path": file.relative_to(stage).as_posix(), "sha256": sha256(file)}
                 for file in sorted(stage.rglob("*")) if file.is_file()]
        (stage / "SDK-MANIFEST.json").write_text(json.dumps({
            "schema": "ferriton-source-sdk@1", "version": VERSION,
            "repository_revision": revision, "production_cores": len(CORES),
            "builder_sha256": sha256(Path(__file__)), "source_state": "working-tree",
            "source_files": provenance, "files": files,
        }, indent=2) + "\n", encoding="utf-8")
        archive = output / f"{NAME}.zip"
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as bundle:
            for file in sorted(stage.rglob("*")):
                if file.is_file():
                    info = zipfile.ZipInfo(file.relative_to(stage.parent).as_posix(),
                                           date_time=(2026, 1, 1, 0, 0, 0))
                    info.external_attr = 0o100644 << 16
                    info.compress_type = zipfile.ZIP_DEFLATED
                    bundle.writestr(info, file.read_bytes())
        print(json.dumps({"archive": str(archive), "sha256": sha256(archive),
                          "production_cores": len(CORES), "files": len(files) + 1}))
        return archive


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=ROOT / "target/distribution")
    parser.add_argument("--offline", action="store_true", help="Use the existing Cargo index/cache only")
    arguments = parser.parse_args()
    build(arguments.out.resolve(), offline=arguments.offline)
