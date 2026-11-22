"""Run bounded validation phases, retaining every command result and transcript."""
import json
from hashlib import sha256
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
PLANNING = REPO / "rust/symbolic-array-memory-planning"
OLD = [row["unit"].removesuffix(".py").replace("_", "-") for row in json.loads((PLANNING / "port-map.json").read_text())["ports"]]
NEW = "symbolic-array-memory"
TOOL = REPO.parent / "rust-anything/target/debug/rust-anything.exe"
DIRECT = ["architecture-values", "aarch64", "arm32", "concrete-cpu", "ast-foundation", "ast-bitvector", "ast-transform", "ast-predicate", "ast-statement", "ast-array", "path-constraint", "instruction", "path-manager", "symbolic-registry", "symbolic-register", "symbolic-memory", NEW]

def run(name, *command):
    result = subprocess.run([sys.executable, str(HERE / "run.py"), name, "--", *command], cwd=REPO)
    if result.returncode:
        raise SystemExit(result.returncode)

def main():
    phase = sys.argv[1]
    if phase == "retained":
        for unit in OLD:
            crate = f"rust/{unit}-unit"
            run(f"build-{unit}", "rust-anything", "build", crate)
            run(f"diff-{unit}", "rust-anything", "diff", crate, "--json")
    elif phase == "gates":
        expected = json.loads((REPO / "rust/path-constraint-integration/tool.json").read_text())["sha256"]
        actual = sha256(TOOL.read_bytes()).hexdigest()
        assert actual == expected, "Revalidate the documented source-built gate tool before use"
        (HERE / "tool.json").write_text(json.dumps({"executable": str(TOOL), "sha256": actual,
            "reason": "Existing native size_sources support; same executable fingerprint as ADR-027/029",
            "stock_gate_failure_retained": "gate-architecture-values-stock.json"}, indent=2) + "\n")
        for unit in [NEW] + [unit for unit in DIRECT if unit != NEW]:
            run(f"gate-{unit}", str(TOOL), "gate", f"rust/{unit}-unit", "--json")
    elif phase == "workspace":
        run("workspace-fmt", "cargo", "fmt", "--all", "--", "--check")
        run("workspace-check", "cargo", "check", "--workspace", "--all-targets", "--locked", "--offline")
        run("workspace-clippy", "cargo", "clippy", "--workspace", "--all-targets", "--locked", "--offline", "--", "-D", "warnings")
        run("workspace-test", "cargo", "test", "--workspace", "--locked", "--offline")
        run("workspace-release", "cargo", "build", "--workspace", "--release", "--locked", "--offline")
        run("isolated-core-test", "cargo", "test", "-p", "ferriton-ast-foundation-core", "--locked", "--offline")
        run("isolated-observer-check", "cargo", "check", "-p", "ferriton-ast-foundation-observer", "--no-default-features", "--features", "verification", "--locked", "--offline")
    elif phase == "consumer":
        manifest = "rust/symbolic-array-memory-integration/consumer/Cargo.toml"
        run("consumer-fmt", "cargo", "fmt", "--manifest-path", manifest, "--", "--check")
        run("consumer-check", "cargo", "check", "--manifest-path", manifest, "--all-targets", "--locked", "--offline")
        run("consumer-clippy", "cargo", "clippy", "--manifest-path", manifest, "--all-targets", "--locked", "--offline", "--", "-D", "warnings")
        run("consumer-tests", "cargo", "test", "--manifest-path", manifest, "--release", "--locked", "--offline")
        run("consumer-release", "cargo", "build", "--manifest-path", manifest, "--release", "--locked", "--offline")
        run("consumer-small-stack", str(HERE / "consumer/target/release/ferriton-symbolic-array-memory-consumer.exe"), "--small-stack")
        run("consumer-dependencies", "cargo", "tree", "--manifest-path", manifest, "--edges", "normal", "--locked", "--offline")
        run("core-dependencies", "cargo", "tree", "-p", "ferriton-ast-foundation-core", "--edges", "normal", "--locked", "--offline")
    elif phase == "bench-shadow":
        run("benchmark", "rust-anything", "bench", f"rust/{NEW}-unit", "--min-ms", "1500", "--json")
        run("generate-shadow", "rust-anything", "shadow", f"rust/{NEW}-unit")
        run("shadow-replay", sys.executable, str(HERE / "check_shadow.py"))
    else:
        raise SystemExit(f"Unknown validation phase: {phase}")

if __name__ == "__main__":
    main()
