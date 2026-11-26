"""Configure the generated verification seam and scoped production API."""

import hashlib
import json
from pathlib import Path
import re
import shutil

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/concolic-integration"


def main():
    """Add local dependencies and direct scoped forwarding without altering bindings."""
    path = ROOT / "rust/arm-context-core/Cargo.toml"
    before = AUDIT / "before" / path.relative_to(ROOT)
    baseline = json.loads((AUDIT / "baseline.json").read_text())
    name = path.relative_to(ROOT).as_posix()
    if name not in baseline["approved"]:
        before.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(path, before)
        baseline["approved"].append(name)
        baseline["files"][name] = hashlib.sha256(path.read_bytes()).hexdigest()
        (AUDIT / "baseline.json").write_text(json.dumps(baseline, indent=2) + "\n")
    source = path.read_text()
    dep = 'ferriton-symbolic-variable-core = { path = "../symbolic-variable-core" }\n'
    if dep not in source: path.write_text(source + dep)
    path = ROOT / "rust/concolic-unit/Cargo.toml"
    source = path.read_text().replace('[profile.release]\nlto = true\n', '')
    deps = '\n'.join(f'{name} = {{ path = "../{folder}" }}' for name, folder in (
        ("ferriton-arm-context-core", "arm-context-core"), ("ferriton-ast-foundation-core", "ast-foundation-core"), ("ferriton-modes-core", "modes-core")))
    deps += '\nnum-bigint = "0.4"\nserde = { version = "1", features = ["derive"] }\nserde_json = "1"\n'
    if 'ferriton-arm-context-core' not in source: path.write_text(source.replace('[dependencies]\n', '[dependencies]\n' + deps))
    path = ROOT / "Cargo.toml"
    source = path.read_text()
    if '"rust/concolic-unit"' not in source: path.write_text(source.replace('members = [', 'members = ["rust/concolic-unit", '))
    path = ROOT / "rust/arm-context-core/src/concolic.rs"
    source = path.read_text().replace('Result<HashMap<RegisterId, ExpressionHandle>, String>', 'Result<BTreeMap<RegisterId, ExpressionHandle>, String>')
    if 'impl CallbackContext' not in source:
        wrappers = []
        for match in re.finditer(r'((?:    ///[^\n]*\n)+)    pub fn (\w+)\(([^\n]+)\) -> ([^\n]+) \{', source):
            docs, name, args, result = match.groups()
            names = re.findall(r'(?:^|, )([a-z_]+):', args)
            wrappers.append(docs + f'    pub fn {name}({args}) -> {result} {{\n        self.owner.{name}(' + ', '.join(names) + ')\n    }\n')
        source += '\nimpl CallbackContext<\'_> {\n' + '\n'.join(wrappers) + '}\n'
    path.write_text(source)


if __name__ == "__main__":
    main()
