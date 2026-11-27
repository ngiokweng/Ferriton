"""Build an isolated branch-counting native DLL without changing the pinned source/build."""

import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
BUILD = ROOT / "target/arm-instruction-forms-trace"
NATIVE = ROOT / "rust/oracle-native/triton-pinned"
OLD = ROOT / "rust/oracle-native/triton-507-build/src/libtriton"


def main():
    """Instrument condition results/case entries in copies, then reuse unchanged native objects."""
    BUILD.mkdir(parents=True, exist_ok=True)
    points, objects = [], []
    for arch in ("aarch64", "arm32"):
        path = NATIVE / f"src/libtriton/arch/arm/{arch}/{arch}Semantics.cpp"
        source = path.read_text(encoding="utf-8")
        edits = []
        for match in re.finditer(r"\bif\s*\(", source):
            start = match.end()
            depth, end = 1, start
            while depth:
                if source[end] == "(": depth += 1
                elif source[end] == ")": depth -= 1
                end += 1
            cond = source[start:end - 1]
            if "*/" in cond or "/*" in cond:
                continue
            index = len(points)
            points.append({"id": index, "arch": arch, "line": source.count("\n", 0, match.start()) + 1,
                           "kind": "condition", "source": cond.strip()})
            edits.extend(((start, f"forms_branch({index}, ("), (end - 1, "))")))
        for match in re.finditer(r"^[ \t]*(?:case\s+[A-Za-z0-9_:]+|default)\s*:", source, re.MULTILINE):
            index = len(points)
            points.append({"id": index, "arch": arch, "line": source.count("\n", 0, match.start()) + 1,
                           "kind": "case", "source": match[0].strip()})
            edits.append((match.end(), f" forms_hit({index});"))
        for position, text in sorted(edits, reverse=True):
            source = source[:position] + text + source[position:]
        copy = BUILD / f"{arch}Semantics.cpp"
        copy.write_text('#include "forms_trace.hpp"\n' + source, encoding="utf-8")
        output = BUILD / f"{arch}Semantics.obj"
        objects.append(output)
        args = ["cl", "/nologo", "/c", "/O2", "/MD", "/EHsc", "/bigobj", "/std:c++17", "/DBUILDING_DLL", "/Dtriton_EXPORTS", "/DNDEBUG",
                "/I" + str(NATIVE / "src/libtriton/includes"), "/I" + str(OLD / "includes"),
                "/I" + str(ROOT / "rust/context-lea-planning/native-build/venv/Lib/site-packages/capstone/include"),
                "/Fo" + str(output), str(copy)]
        # Compile below after the shared declaration has been written.
        (BUILD / (arch + "-compile.json")).write_text(json.dumps(args), encoding="utf-8")
    (BUILD / "forms_trace.hpp").write_text('bool forms_branch(unsigned int, bool);\nvoid forms_hit(unsigned int);\n', encoding="utf-8")
    (BUILD / "forms_trace.cpp").write_text('''#include <cstring>
static thread_local unsigned int counts[4096][2];
bool forms_branch(unsigned int id, bool value) { ++counts[id][value ? 1 : 0]; return value; }
void forms_hit(unsigned int id) { ++counts[id][1]; }
extern "C" __declspec(dllexport) void forms_reset() { std::memset(counts, 0, sizeof(counts)); }
extern "C" __declspec(dllexport) const unsigned int* forms_counts() { return &counts[0][0]; }
''', encoding="utf-8")
    commands = [json.loads((BUILD / (arch + "-compile.json")).read_text()) for arch in ("aarch64", "arm32")]
    counter = BUILD / "forms_trace.obj"
    commands.append(["cl", "/nologo", "/c", "/O2", "/MD", "/Fo" + str(counter), str(BUILD / "forms_trace.cpp")])
    for index, command in enumerate(commands):
        result = subprocess.run(command, cwd=BUILD, capture_output=True)
        (BUILD / f"compile-{index}.log").write_bytes(result.stdout + result.stderr)
        if result.returncode:
            raise RuntimeError((result.stdout + result.stderr).decode(errors="replace")[-5000:])
    source = (OLD / "triton.dir/Release/triton.tlog/link.command.1.tlog").read_text(encoding="utf-16")
    command = "\n".join(source.splitlines()[1:])
    for flag, name in (("OUT", "triton.dll"), ("PDB", "triton.pdb"), ("IMPLIB", "triton.lib")):
        command = re.sub(r"/" + flag + r':"[^"]+"', lambda _: '/' + flag + ':"' + str(BUILD / name) + '"', command, flags=re.IGNORECASE)
    def object_path(match):
        """Resolve original object paths while substituting only instrumented semantics copies."""
        name = match[1]
        replacement = next((path for path in objects if path.name.lower() == name.lower()), None)
        return '"' + str(replacement or OLD / "triton.dir/Release" / name) + '"'
    command = re.sub(r"TRITON\.DIR\\RELEASE\\([^\s]+\.OBJ)", object_path, command, flags=re.IGNORECASE)
    response = BUILD / "link.rsp"
    response.write_text(command + '\n"' + str(counter) + '"\n', encoding="utf-8")
    result = subprocess.run(["link", "@" + str(response)], cwd=BUILD, capture_output=True)
    (BUILD / "link.log").write_bytes(result.stdout + result.stderr)
    if result.returncode:
        raise RuntimeError((result.stdout + result.stderr).decode(errors="replace")[-5000:])
    shutil.copyfile(BUILD / "triton.dll", BUILD / "triton.pyd")
    (HERE / "trace-points.json").write_text(json.dumps(points, indent=2) + "\n", encoding="utf-8")
    receipt = {"points": len(points), "dll_sha256": hashlib.sha256((BUILD / "triton.dll").read_bytes()).hexdigest(),
               "limits": "Test-only condition/case instrumentation; equivalence to original recordings must be independently checked."}
    (HERE / "trace-build.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(receipt)


if __name__ == "__main__":
    main()
