"""Prepare one capability's immutable inputs and preserve historical entry bytes."""

import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
AUDIT = ROOT / "rust/symbolic-export-integration"


def write(path, value):
    """Write UTF-8 JSON evidence or fixture data."""
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def main():
    """Freeze old recordings, bindings and production sources before implementation."""
    assert not (AUDIT / "baseline.json").exists()
    approved = ["Cargo.toml", "Cargo.lock", "rust/MAP.md", "rust/HANDOFF.md",
                "rust/DECISIONS.md", "rust/GLOSSARY.md", "rust/delivery-plan.md",
                "rust/ast-foundation-unit/src/port.rs", "rust/arm-context-core/src/lib.rs"]
    paths = {ROOT / p for p in approved}
    for folder in (ROOT / "rust").glob("*-unit"):
        paths.update(p for p in folder.glob("*") if p.is_file())
        paths.update(p for sub in ("src", "python", "shadow") for p in (folder / sub).rglob("*")
                     if p.is_file() and p.suffix in (".rs", ".py"))
    paths.update((ROOT / "rust/arm-context-core/src").glob("*.rs"))
    paths.update(p for p in (ROOT / "rust/reference").glob("*.py") if p.name != "symbolic_export.py")
    files = {p.relative_to(ROOT).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
             for p in sorted(paths)}
    for name in approved:
        dest = AUDIT / "before" / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / name, dest)
    write(AUDIT / "baseline.json", {"approved": approved, "files": files})

    fixtures = []
    def add(name, ops, target="e", **extra):
        fixtures.append(dict(name=name, ops=ops, target=target, **extra))

    for width in (1, 8, 16, 32, 64, 128, 256, 512):
        for alias in ("", "input", "資料_🙂", "a\x00b\n;comment"):
            ops = [["var", "x", width, alias], ["bv", "one", "1", width],
                   ["bvadd", "sum", "x", "one"], ["expr", "first", "sum", "stage α"],
                   ["ref", "r", "first"], ["bvxor", "mix", "r", "x"],
                   ["expr", "dead", "one", "unused"], ["expr", "e", "mix", "result"]]
            add(f"chain-{width}-{len(fixtures)}", ops)
    for op in ("bvadd", "bvsub", "bvmul", "bvand", "bvor", "bvxor", "bvnand", "bvnor", "bvxnor",
               "bvudiv", "bvsdiv", "bvurem", "bvsrem", "bvsmod", "bvshl", "bvlshr", "bvashr",
               "equal", "distinct", "bvsge", "bvsgt", "bvsle", "bvslt", "bvuge", "bvugt", "bvule", "bvult"):
        add(op, [["var", "x", 64, "source"], ["bv", "y", "3", 64],
                 [op, "z", "x", "y"], ["expr", "e", "z", ""]])
    for op in ("bvneg", "bvnot", "bswap"):
        add(op, [["var", "x", 64, "source"], [op, "z", "x"], ["expr", "e", "z", ""]])
    common = [["var", "x", 8, "x"], ["var", "y", 8, "y"], ["equal", "p", "x", "y"],
              ["distinct", "q", "x", "y"]]
    for op in ("land", "lor", "lxor", "iff"):
        add(op, common + [[op, "z", "p", "q"], ["expr", "e", "z", "logic"]])
    add("nested-conjuncts", common + [["land", "a", "p", "q"], ["land", "z", "a", "p"], ["expr", "e", "z", ""]])
    add("referenced-conjuncts", common + [["land", "a", "p", "q"], ["expr", "aexpr", "a", ""],
                                         ["ref", "r", "aexpr"], ["land", "z", "r", "p"], ["expr", "e", "z", ""]])
    add("forward-id-root", common + [["expr", "e", "p", "old root"], ["expr", "later", "q", "later"],
                                     ["ref", "r", "later"], ["replace", "e", "r"]])
    add("ite", common + [["ite", "z", "p", "x", "y"], ["expr", "e", "z", "choice"]])
    add("forall", common + [["forall", "z", "x", "p"], ["expr", "e", "z", "quantified"]])
    add("lnot", common + [["lnot", "z", "p"], ["expr", "e", "z", ""]])
    for op, number in (("sx", 8), ("zx", 8), ("bvrol", 3), ("bvror", 3)):
        add(op, [["var", "x", 8, "v"], [op, "z", number, "x"], ["expr", "e", "z", ""]])
    add("extract-concat", [["var", "x", 16, "wide"], ["extract", "lo", 7, 0, "x"],
                            ["concat", "z", "lo", "lo"], ["expr", "e", "z", ""]])
    for width in (8, 32, 64):
        base = [["array", "a", width], ["var", "v", 8, "byte"], ["store", "s", "a", 4, "v"],
                ["expr", "saved", "s", "array"], ["ref", "r", "saved"]]
        add(f"array-read-{width}", base + [["select", "z", "r", 4], ["expr", "e", "z", ""]])
        add(f"array-root-{width}", [["array", "a", width], ["expr", "e", "a", "memory"]])
    add("multiple-arrays", [["array", "a", 32], ["array", "b", 64], ["select", "a0", "a", 0],
                            ["select", "b0", "b", 0], ["bvadd", "z", "a0", "b0"], ["expr", "e", "z", ""]])
    add("unconfigured", [["bv", "x", "1", 8], ["expr", "e", "x", ""]], unconfigured=True)
    for comment in ("", "hello", "註解🙂\nnext\x00line"):
        add("comments", [["bv", "x", "42", 8], ["expr", "e", "x", comment]])
    for arch, thumb, code, register in (("aarch64", False, ["20040091", "000001ca"], "x0"),
                                        ("arm32", False, ["051080e2", "002021e0"], "r2"),
                                        ("arm32", True, ["0130", "4040"], "r0")):
        for mode in (0, 1, 2):
            add(f"program-{arch}-{thumb}-{mode}", [], arch=arch, thumb=thumb,
                code=code, register=register, mode=mode)
    write(HERE / "programs.json", fixtures)
    inputs = []
    for index in range(len(fixtures)):
        for representation in range(3):
            for comments in (False, True):
                for assertions in (False, True):
                    inputs.append({"fn": "scenario", "args": [json.dumps(dict(case=index, representation=representation,
                        comments=comments, assertions=assertions), separators=(",", ":"))]})
    (HERE / "inputs.jsonl").write_text("".join(json.dumps(x, ensure_ascii=False) + "\n" for x in inputs), encoding="utf-8")
    print(f"Preserved {len(files)} artifacts; {len(fixtures)} fixture programs; {len(inputs)} structured requests")


if __name__ == "__main__":
    main()
