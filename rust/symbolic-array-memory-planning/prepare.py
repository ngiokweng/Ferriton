"""Preserve the pre-ADR-037 workspace and create an independent native seam."""

from hashlib import sha256
import json
import os
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
SKIP_DIRS = {".git", "target", "vendor", "__pycache__", ".pytest_cache", ".rust-anything",
             "before", "native-build", "oracle-native", "rust"}


def main():
    baseline_path = HERE / "baseline.json"
    if not baseline_path.exists():
        paths = [REPO / "Cargo.toml", REPO / "Cargo.lock", REPO / ".gitignore"]
        for root, dirs, files in os.walk(REPO / "rust"):
            dirs[:] = [name for name in dirs if name not in SKIP_DIRS
                       and name != HERE.name and not name.endswith("-build")]
            for name in files:
                path = Path(root) / name
                if name in {"MAP.md", "HANDOFF.md", "DECISIONS.md", "PORT_MAP.md"}:
                    continue
                if path.suffix in {".rs", ".py", ".md", ".toml", ".lock", ".json", ".jsonl"}:
                    paths.append(path)
        baseline = {path.relative_to(REPO).as_posix(): sha256(path.read_bytes()).hexdigest()
                    for path in sorted(set(paths))}
        baseline_path.write_text(json.dumps(baseline, indent=2) + "\n", encoding="utf-8")
    seam = REPO / "rust/reference/symbolic_array_memory.py"
    if seam.exists():
        raise SystemExit("Native seam exists; inspect it instead of overwriting it")
    source = (REPO / "rust/reference/symbolic_memory.py").read_text(encoding="utf-8")
    source = source.replace('"""Observe byte-backed SymbolicEngine memory with the pinned Triton module."""',
                            '"""Observe fixed-address MEMORY_ARRAY behavior in the pinned native Context."""')
    source = source.replace('"kind": node.getType(), "width": node.getBitvectorSize(),',
                            '"kind": node.getType(), "width": node.getBitvectorSize(),\n'
                            '        "array": node.isArray(), "logical": node.isLogical(),')
    source = source.replace('triton.MODE.AST_OPTIMIZATIONS):',
                            'triton.MODE.AST_OPTIMIZATIONS, triton.MODE.MEMORY_ARRAY,\n'
                            '                                    triton.MODE.SYMBOLIZE_LOAD, triton.MODE.SYMBOLIZE_STORE):')
    source = source.replace('                case "write":',
                            '                case "representation":\n'
                            '                    ctx.setAstRepresentationMode(getattr(triton.AST_REPRESENTATION, op["name"]))\n'
                            '                case "write":')
    seam.write_text(source, encoding="utf-8", newline="\n")
    print(f"Preserved {len(json.loads(baseline_path.read_text()))} prior files; created {seam.name}")


if __name__ == "__main__":
    main()
