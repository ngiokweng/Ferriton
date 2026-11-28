"""Extract and build a real consumer outside the repository, checking every source hash."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
import zipfile

ROOT = Path(__file__).resolve().parents[2]


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def verify(archive: Path, receipt: Path, all_features: bool = False) -> None:
    started = time.time()
    with tempfile.TemporaryDirectory(prefix="ferriton-installed-sdk-") as temporary:
        installation = Path(temporary).resolve()
        if installation.is_relative_to(ROOT):
            raise RuntimeError("Installation validation must run outside the source checkout")
        with zipfile.ZipFile(archive) as bundle:
            for name in bundle.namelist():
                if not (installation / name).resolve().is_relative_to(installation):
                    raise RuntimeError(f"Unsafe archive path: {name}")
            bundle.extractall(installation)
        sdk = next(installation.glob("ferriton-*-sdk"))
        inventory = json.loads((sdk / "SDK-MANIFEST.json").read_text(encoding="utf-8"))
        for file in inventory["files"]:
            if digest(sdk / file["path"]) != file["sha256"]:
                raise RuntimeError(f"SDK checksum differs: {file['path']}")
        for source in inventory["source_files"]:
            if digest(ROOT / source["source"]) != source["sha256"]:
                raise RuntimeError(f"SDK source changed; rebuild the archive: {source['source']}")
        app = installation / "consumer"
        (app / "src").mkdir(parents=True)
        (app / "Cargo.toml").write_text(
            '[package]\nname = "ferriton-installed-consumer"\nversion = "0.0.0"\n'
            'edition = "2024"\n\n[dependencies]\nferriton = { path = '
            '"../' + sdk.name + '/rust/ferriton" }\n\n[workspace]\n', encoding="utf-8")
        (app / "src/main.rs").write_bytes((ROOT / "rust/distribution/consumer.rs").read_bytes())
        environment = dict(os.environ)
        environment["CARGO_TARGET_DIR"] = str(ROOT / "target/sdk-verification")
        # Removing Python/Triton lookup state makes accidental runtime fallback visible.
        environment.pop("PYTHONPATH", None)
        commands = []

        def run(arguments: list[str]) -> str:
            process = subprocess.run(arguments, cwd=app, env=environment,
                                     capture_output=True, text=True, encoding="utf-8", errors="replace")
            commands.append({"command": arguments, "exit_code": process.returncode,
                             "stdout": process.stdout, "stderr": process.stderr})
            if process.returncode:
                raise RuntimeError(f"Command failed: {arguments}\n{process.stderr}")
            return process.stdout

        metadata = json.loads(run(["cargo", "metadata", "--offline", "--format-version=1"]))
        local = [package for package in metadata["packages"] if package["source"] is None]
        for package in local:
            manifest = Path(package["manifest_path"]).resolve()
            if not manifest.is_relative_to(installation):
                raise RuntimeError(f"Consumer still uses an external local source: {manifest}")
        dependency_names = {package["name"] for package in metadata["packages"]}
        if any(name in dependency_names for name in ("pyo3", "numpy", "triton")):
            raise RuntimeError("Production SDK unexpectedly includes a characterization runtime")
        # Do not put a large metadata document into a receipt.
        commands[0]["stdout"] = f"{len(metadata['packages'])} packages, {len(local)} local packages"
        output = run(["cargo", "run", "--offline", "--locked", "--release"])
        run(["cargo", "clippy", "--offline", "--locked", "--", "-D", "warnings"])
        run(["cargo", "run", "--manifest-path", str(sdk / "rust/ferriton/Cargo.toml"),
             "--offline", "--locked", "--release", "--example", "execute"])
        if all_features:
            enabled = json.loads(run(["cargo", "metadata", "--manifest-path", str(sdk / "Cargo.toml"),
                                      "--offline", "--locked", "--all-features", "--format-version=1"]))
            for package in enabled["packages"]:
                if package["source"] is None and not Path(package["manifest_path"]).resolve().is_relative_to(sdk):
                    raise RuntimeError("Enabled SDK backend still uses an external local source")
            commands[-1]["stdout"] = f"{len(enabled['packages'])} packages with all backend features"
            run(["cargo", "check", "--manifest-path", str(sdk / "rust/ferriton/Cargo.toml"),
                 "--offline", "--locked", "--all-features"])
        result = {
            "schema": "ferriton-sdk-installation@1", "passed": True,
            "archive": str(archive.relative_to(ROOT)) if archive.is_relative_to(ROOT) else str(archive),
            "archive_sha256": digest(archive), "checked_files": len(inventory["files"]),
            "production_cores": inventory["production_cores"],
            "consumer_sha256": digest(ROOT / "rust/distribution/consumer.rs"),
            "verifier_sha256": digest(Path(__file__)),
            "isolated_source_tree": True, "python_runtime_required": False,
            "all_features_checked": all_features,
            "local_packages": sorted(package["name"] for package in local),
            "cargo_version": run(["cargo", "--version"]).strip(),
            "commands": commands, "elapsed_seconds": time.time() - started,
        }
        receipt.parent.mkdir(parents=True, exist_ok=True)
        receipt.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
        print(output.strip())
        print(json.dumps({"passed": True, "receipt": str(receipt),
                          "checked_files": result["checked_files"]}))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", type=Path,
                        default=ROOT / "target/distribution/ferriton-0.1.0-sdk.zip")
    parser.add_argument("--receipt", type=Path,
                        default=ROOT / "rust/migration-audit-r11-r13/sdk-installation.json")
    parser.add_argument("--all-features", action="store_true", help="Also check all backends using configured native SDKs")
    args = parser.parse_args()
    verify(args.archive.resolve(), args.receipt.resolve(), all_features=args.all_features)
