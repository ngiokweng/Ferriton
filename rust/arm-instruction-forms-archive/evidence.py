"""Pack or restore byte-exact ARM recordings that exceed practical Git blob sizes."""

import argparse
import gzip
import hashlib
import json
from pathlib import Path
import shutil
import tempfile

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
MANIFEST = HERE / "manifest.json"


def digest(path):
    """Return the SHA256 of a file's original bytes without loading the corpus into memory."""
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def target(name):
    """Resolve a manifest path only inside the ARM module's three evidence directories."""
    path = (ROOT / name).resolve()
    roots = [ROOT / "rust" / ("arm-instruction-forms-" + suffix) for suffix in ("unit", "fixtures", "integration")]
    if not any(path.is_relative_to(folder.resolve()) for folder in roots):
        raise ValueError(f"Unexpected evidence path: {name}")
    return path


def check(row):
    """Verify one compressed file and its complete uncompressed hash, returning its archive path."""
    path = HERE / (row["sha256"] + ".jsonl.gz")
    if digest(path) != row["archive_sha256"]:
        raise ValueError(f"Compressed evidence changed: {path.name}")
    with gzip.open(path, "rb") as source:
        if hashlib.file_digest(source, "sha256").hexdigest() != row["sha256"]:
            raise ValueError(f"Uncompressed evidence changed: {row['path']}")
    return path


def pack():
    """Create deterministic gzip files and verify every original recording before staging."""
    if MANIFEST.exists():
        raise FileExistsError("The sealed archive manifest already exists; use --check")
    paths = []
    for suffix in ("unit", "fixtures", "integration"):
        folder = ROOT / "rust" / ("arm-instruction-forms-" + suffix)
        paths.extend(path for path in folder.rglob("*.jsonl")
                     if path.stat().st_size > 16 * 1024 * 1024
                     and not any(part in path.parts for part in ("gated", "native-build", "native-preflight", ".rust-anything")))
    rows = []
    for path in sorted(paths):
        sha = digest(path)
        archive = HERE / (sha + ".jsonl.gz")
        if not archive.exists():
            with path.open("rb") as source, archive.open("wb") as output:
                # Fixed header metadata makes equal recording bytes produce equal archive bytes.
                with gzip.GzipFile(filename="", mode="wb", compresslevel=6, mtime=0, fileobj=output) as compressed:
                    shutil.copyfileobj(source, compressed)
        row = dict(path=path.relative_to(ROOT).as_posix(), bytes=path.stat().st_size,
                   sha256=sha, archive_sha256=digest(archive), archive_bytes=archive.stat().st_size)
        check(row)
        rows.append(row)
    MANIFEST.write_text(json.dumps(dict(format="arm-form-evidence/gzip@1", files=rows), indent=2) + "\n", encoding="utf-8")
    ignored = {suffix: [] for suffix in ("unit", "fixtures", "integration")}
    for row in rows:
        path = target(row["path"])
        for suffix in ignored:
            folder = ROOT / "rust" / ("arm-instruction-forms-" + suffix)
            if path.is_relative_to(folder):
                ignored[suffix].append("/" + path.relative_to(folder).as_posix())
    for suffix, names in ignored.items():
        path = ROOT / "rust" / ("arm-instruction-forms-" + suffix) / ".gitignore"
        prefix = path.read_text(encoding="utf-8") if path.exists() else ""
        extra = ["", "# Byte-exact recordings are retained in ../arm-instruction-forms-archive/.", *names]
        if suffix == "integration":
            extra += ["", "# Regenerated per-shard output; the combined native recording is archived.", "/native-preflight/"]
        path.write_text(prefix.rstrip() + "\n" + "\n".join(extra) + "\n", encoding="utf-8")
    print(f"Archived and verified {len(rows)} recordings: {sum(row['bytes'] for row in rows)} original bytes")


def restore(verify_only):
    """Validate all archives, or restore missing originals while refusing to replace changed files."""
    rows = json.loads(MANIFEST.read_text(encoding="utf-8"))["files"]
    for row in rows:
        archive = check(row)
        path = target(row["path"])
        if path.exists():
            if path.stat().st_size != row["bytes"] or digest(path) != row["sha256"]:
                raise ValueError(f"Existing recording differs: {row['path']}")
        elif not verify_only:
            path.parent.mkdir(parents=True, exist_ok=True)
            with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as output:
                temporary = Path(output.name)
                try:
                    with gzip.open(archive, "rb") as source:
                        shutil.copyfileobj(source, output)
                except BaseException:
                    output.close()
                    temporary.unlink(missing_ok=True)
                    raise
            temporary.replace(path)
    print(f"Verified {len(rows)} immutable archives" + ("" if verify_only else "; missing recordings restored"))


def main():
    """Dispatch one archive operation; default to safe restoration of missing recordings."""
    parser = argparse.ArgumentParser(description=__doc__)
    options = parser.add_mutually_exclusive_group()
    options.add_argument("--pack", action="store_true")
    options.add_argument("--check", action="store_true")
    args = parser.parse_args()
    if args.pack:
        pack()
    else:
        restore(args.check)


if __name__ == "__main__":
    main()
