"""Diagnose preservation mismatches without altering any source or recording."""
import hashlib
import json
from pathlib import Path
import subprocess

ROOT=Path(__file__).resolve().parents[2]


def main():
    """Compare every frozen byte fingerprint and inspect independent Git copies."""
    audit=ROOT / "rust/engine-lifecycle-integration"
    baseline=json.loads((audit / "baseline.json").read_text())
    mismatches=[]
    for name,wanted in baseline["files"].items():
        path=audit / "before" / name if name in baseline["approved"] else ROOT / name
        raw=path.read_bytes();actual=hashlib.sha256(raw).hexdigest()
        if actual!=wanted:mismatches.append(dict(path=name,wanted=wanted,actual=actual,size=len(raw),nulls=raw.count(b"\0"),crlf=raw.count(b"\r\n"),lf=raw.count(b"\n")))
    report=dict(mismatches=mismatches)
    name="rust/memory-area-symbolization-unit/cases.jsonl"
    git=subprocess.run(["git","show","HEAD:"+name],cwd=ROOT,capture_output=True,check=True).stdout
    report["git_recording"]=dict(sha256=hashlib.sha256(git).hexdigest(),size=len(git),nulls=git.count(b"\0"),crlf=git.count(b"\r\n"),lf=git.count(b"\n"))
    (audit / "entry-diagnostic.json").write_text(json.dumps(report,indent=2)+"\n")
    print(json.dumps(report,indent=2),flush=True)


if __name__=="__main__":main()
