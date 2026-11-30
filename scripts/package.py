"""Package Ferriton sources and optionally check the extracted workspace."""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import tempfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, default=ROOT / "target/distribution")
    parser.add_argument("--verify", action="store_true")
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--all-features", action="store_true")
    args = parser.parse_args()
    version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
    name = f"ferriton-{version}"
    args.out.mkdir(parents=True, exist_ok=True)
    archive = args.out.resolve() / f"{name}.zip"
    files = [ROOT / filename for filename in
             ("Cargo.toml", "Cargo.lock", "README.md", "README.zh-MO.md", "LICENSE", "NOTICE",
              ".gitignore", ".gitattributes")]
    for folder in ("src", "crates", "tests", "examples", "docs", "scripts", "vendor"):
        files.extend(p for p in (ROOT / folder).rglob("*") if p.is_file()
                     and not any(part in {"target", ".git", "__pycache__"}
                                 for part in p.relative_to(ROOT / folder).parts))
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as bundle:
        for path in sorted(files):
            entry = zipfile.ZipInfo(f"{name}/{path.relative_to(ROOT).as_posix()}",
                                    date_time=(2026, 1, 1, 0, 0, 0))
            entry.external_attr = 0o100644 << 16
            entry.compress_type = zipfile.ZIP_DEFLATED
            bundle.writestr(entry, path.read_bytes())
    print(f"Created {archive} ({len(files)} source files)", flush=True)
    if not args.verify:
        return
    with tempfile.TemporaryDirectory(prefix="ferriton-source-") as temporary:
        installation = Path(temporary).resolve()
        if installation.is_relative_to(ROOT):
            raise RuntimeError("Distribution verification must use an independent directory")
        with zipfile.ZipFile(archive) as bundle:
            bundle.extractall(installation)
        workspace = installation / name
        environment = dict(os.environ)
        environment.pop("PYTHONPATH", None)
        environment["CARGO_TARGET_DIR"] = str(ROOT / "target/distribution-check")
        flags = ["--locked"]
        if args.offline:
            flags.append("--offline")
        if args.all_features:
            flags.append("--all-features")
        for command in (["cargo", "check", "--workspace", *flags],
                        ["cargo", "run", "--example", "execute", *flags]):
            subprocess.run(command, cwd=workspace, env=environment, check=True)
    print("Extracted source distribution builds and executes successfully.")


if __name__ == "__main__":
    main()
