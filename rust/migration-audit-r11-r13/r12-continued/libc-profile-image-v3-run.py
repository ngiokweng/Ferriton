"""Build and measure only the sealed diagnostic snapshot, preserving its provenance."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import time

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).parent
SDK = ROOT / "target/r12-libc-profile/ferriton-0.1.0-sdk"
ARTIFACTS = ROOT / "target/r12-libc-profile-artifacts"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--profile", choices=("release", "thin", "instrumented", "image"), required=True)
    parser.add_argument("--build-only", action="store_true")
    parser.add_argument("--skip-build", action="store_true")
    parser.add_argument("--repeats", type=int, default=3)
    args = parser.parse_args()
    image_profile = args.profile == "image"
    snapshot = ROOT / "target/r12-libc-profile-image-v3/ferriton-0.1.0-sdk" if image_profile else SDK
    artifact_dir = ROOT / "target/r12-libc-profile-image-v3-artifacts" if image_profile else ARTIFACTS
    environment = dict(os.environ, CARGO_TARGET_DIR=str(artifact_dir))
    identity_path = HERE / ("libc-profile-image-v3-snapshot.json" if image_profile else "libc-profile-snapshot.json")
    identity = json.loads(identity_path.read_text(encoding="utf-8"))
    receipt_path = HERE / ("libc-profile-image-v3.json" if image_profile else f"libc-profile-{args.profile}.json")
    if not args.skip_build:
        subprocess.run(["cargo", "update", "--workspace", "--offline"], cwd=snapshot, env=environment, check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        sources = {p.relative_to(snapshot).as_posix(): digest(p) for p in snapshot.rglob("*") if p.is_file()}
        commands = ["cargo", "build", "-p", "ferriton-libc-profile", "--profile", args.profile, "--locked", "--offline", "--message-format=json"]
        if image_profile:
            commands[commands.index(args.profile)] = "image-instrumented"
            commands[commands.index("-p") + 1] = "ferriton-libc-profile"
        if args.profile in {"instrumented", "image"}:
            commands += ["--features", "stage-profile"]
        print("Building " + args.profile, flush=True)
        begin = time.monotonic()
        result = subprocess.run(commands, cwd=snapshot, env=environment, capture_output=True, text=True, encoding="utf-8", errors="replace")
        (HERE / f"libc-profile-{args.profile}-build.txt").write_text(result.stderr, encoding="utf-8")
        (HERE / f"libc-profile-{args.profile}-build.jsonl").write_text(result.stdout, encoding="utf-8")
        if result.returncode:
            print(result.stderr[-16000:], flush=True)
            print(result.stdout[-16000:], flush=True)
            raise RuntimeError("Diagnostic build failed")
        executable = None
        for line in result.stdout.splitlines():
            row = json.loads(line)
            if row.get("reason") == "compiler-artifact" and row.get("target", {}).get("name") == "ferriton-libc-profile" and row.get("executable"):
                executable = Path(row["executable"])
        if executable is None:
            raise RuntimeError("Cargo did not report the diagnostic executable")
        after = {p.relative_to(snapshot).as_posix(): digest(p) for p in snapshot.rglob("*") if p.is_file()}
        if sources != after:
            raise RuntimeError("Diagnostic snapshot changed during compilation")
        receipt = {"passed": False, "sdk_archive_sha256": identity["sdk_archive_sha256"], "snapshot": str(snapshot),
                   "adapter_sources_at_copy": identity["adapter_sources_at_copy"], "build_command": commands,
                   "build_seconds": time.monotonic() - begin, "compiled_source_sha256": sources,
                   "artifact": str(executable), "artifact_sha256": digest(executable), "profile": args.profile,
                   "bridge_included": False, "instrumented": args.profile in {"instrumented", "image"}}
        receipt_path.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    else:
        receipt = json.loads(receipt_path.read_text(encoding="utf-8"))
        executable = Path(receipt["artifact"])
        if digest(executable) != receipt["artifact_sha256"]:
            raise RuntimeError("Diagnostic executable changed")
    if args.build_only:
        print(json.dumps({"built": True, "artifact": str(executable), "receipt": str(receipt_path)}), flush=True)
        return
    results = {}
    selected = ("libc",) if args.profile == "instrumented" else ("libc", "ast")
    for workload in selected:
        unit = "libc-stubs-execution-unit" if workload == "libc" else "ast-lowlevel-unit"
        corpus = ROOT / "rust" / unit / "cases.jsonl"
        command = [str(executable), workload, str(corpus), str(args.repeats)]
        print("Measuring " + workload + " (" + args.profile + ")", flush=True)
        process = subprocess.run(command, env=environment, capture_output=True, text=True, encoding="utf-8", errors="replace")
        if process.returncode:
            print(process.stderr[-12000:], flush=True)
            raise RuntimeError("Diagnostic correctness/timing run failed")
        observed = json.loads(process.stdout)
        observed.update(corpus_sha256=digest(corpus), command=command)
        results[workload] = observed
    receipt["workloads"] = results
    receipt["passed"] = True
    receipt["runner_sha256"] = digest(Path(__file__))
    receipt_path.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"passed": True, "profile": args.profile, "results": results}, indent=2), flush=True)


if __name__ == "__main__":
    main()
