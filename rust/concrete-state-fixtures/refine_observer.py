"""Separate caught callback failures from exported observer failures and rerecord natively."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
AUDIT = ROOT / "rust/concrete-state-integration"
UNIT = ROOT / "rust/concrete-state-unit"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def main():
    """Keep every expected byte, restructure instrumentation and prove both recordings unchanged."""
    assert not (HERE / "observer-seal.json").exists()
    for name in ("concrete_state.py","concrete_state_complete.py"):
        source=ROOT / "rust/reference" / name
        snapshot=HERE / ("initial-"+name)
        if not snapshot.exists():shutil.copyfile(source,snapshot)
        text=snapshot.read_text(encoding="utf-8")
        start,end=text.index("    def install("),text.index('    if arg["hook"] != 4:')
        callback=text[start:end]
        callback=callback.replace("    def install(owner, label):","def install(owner, label, arg, regs, events, t):")
        callback="\n".join(line[4:] if line.startswith("    ") else line for line in callback.splitlines())
        # The function header was already dedented; only its former body loses one level.
        (ROOT / "rust/reference/concrete_state_callbacks.py").write_text('"""Native callback fixtures with failures caught by the public observers."""\n\n'+callback+'\n',encoding="utf-8")
        text=text[:start]+text[end:]
        for owner,label in (("source","source"),("target","target"),("third","third")):
            text=text.replace(f'install({owner}, "{label}")',f'install({owner}, "{label}", arg, regs, events, t)')
        text=text.replace("from aarch64_dataflow import _native","from aarch64_dataflow import _native\nfrom concrete_state_callbacks import install")
        source.write_text(text,encoding="utf-8")
    os.environ["PYO3_PYTHON"]=sys.executable
    os.environ["PATH"]=str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts")+os.pathsep+str(Path(sys.executable).parent)+os.pathsep+os.environ["PATH"]
    for fn,inputs,expected in (("scenario","inputs.jsonl",HERE / "initial-cases.jsonl"),("complete","complete-inputs.jsonl",AUDIT / "complete-record/cases.jsonl")):
        target=AUDIT / ("refined-"+fn)
        target.mkdir(exist_ok=True)
        manifest=json.loads((UNIT / "rust-anything.json").read_text())
        manifest["exports"]=[item for item in manifest["exports"] if item["name"]==fn]
        manifest["unit"]=manifest["exports"][0]["file"]
        (target / "rust-anything.json").write_text(json.dumps(manifest,indent=2)+"\n")
        result=subprocess.run([str(TOOL),"record",str(target),"--inputs",str(HERE / inputs)],cwd=ROOT,capture_output=True,text=True,encoding="utf-8")
        (HERE / ("refined-"+fn+".log")).write_text(result.stdout+result.stderr)
        if result.returncode:raise RuntimeError(result.stdout+result.stderr)
        assert (target / "cases.jsonl").read_bytes()==expected.read_bytes(),fn
        print(f"Refined {fn}: every recorded byte unchanged",flush=True)
    shutil.copyfile(UNIT / "recorded-from.json",HERE / "pre-refined-recorded-from.json")
    shutil.copyfile(AUDIT / "refined-complete/recorded-from.json",UNIT / "recorded-from.json")
    paths=[ROOT / "rust/reference" / name for name in ("concrete_state.py","concrete_state_complete.py","concrete_state_callbacks.py")]
    paths+=[UNIT / "recorded-from.json",UNIT / "cases.jsonl",UNIT / "rust-anything.json"]
    (HERE / "observer-seal.json").write_text(json.dumps(dict(expected_bytes_unchanged=True,native_rerecorded=True,sha256={p.relative_to(ROOT).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}),indent=2)+"\n")


if __name__ == "__main__":main()
