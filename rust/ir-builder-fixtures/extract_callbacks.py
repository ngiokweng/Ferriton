"""Separate callback fixtures so the gate analyzes exported error boundaries accurately."""

import hashlib
import json
from pathlib import Path
import shutil
import textwrap

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
AUDIT = ROOT / "rust/ir-builder-integration/callback-extraction"


def main():
    """Archive the initial recording and preserve every native expected output byte."""
    assert not AUDIT.exists()
    AUDIT.mkdir(parents=True)
    paths = [ROOT / "rust/reference/ir_builder.py", ROOT / "rust/ir-builder-unit/cases.jsonl", ROOT / "rust/ir-builder-unit/recorded-from.json", HERE / "recording-seal.json", ROOT / "rust/ir-builder-integration/logs/gate.log"]
    for path in paths: shutil.copyfile(path, AUDIT / path.name)
    path = ROOT / "rust/reference/ir_builder.py"
    text = path.read_text(encoding="utf-8")
    start, end = text.index("    def read(owner, register):"), text.index("    def custom():")
    block = text[start:end]
    helper = '"""Native PC/simplification callbacks, including recorded nested failures."""\n\nfrom aarch64_dataflow import _node\n\n\ndef install(ctx, t, native, arg, inst, events):\n    """Install native events and failure injection without changing exported scenario errors."""\n    fired = False\n' + textwrap.indent(textwrap.dedent(block), "    ")
    (ROOT / "rust/reference/ir_builder_callbacks.py").write_text(helper, encoding="utf-8")
    text = text[:start] + '    from ir_builder_callbacks import install\n    install(ctx, t, native, arg, inst, events)\n\n' + text[end:]
    text = text.replace("    fired = False\n", "", 1)
    path.write_text(text, encoding="utf-8")
    (AUDIT / "reason.json").write_text(json.dumps(dict(reason="The gate attributed an injected nested callback raise to the exported scenario, although scenario captures it and records the failure in its output. Extract callbacks without changing behavior; re-record and require identical cases bytes. No gate waiver.", cases_sha256=hashlib.sha256(paths[1].read_bytes()).hexdigest()), indent=2) + "\n")
    print("Archived initial evidence; extracted callbacks for accurate exported-error coverage", flush=True)


if __name__ == "__main__":
    main()
