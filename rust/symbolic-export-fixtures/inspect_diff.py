"""Show the first actual byte difference without dumping entire exported programs."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
data = json.loads((ROOT / "rust/symbolic-export-integration/logs/diff.log").read_text(encoding="utf-8"))
print({key: data[key] for key in ("passed", "failed", "total")})
for mismatch in data["mismatches"][:3]:
    print(mismatch["args"])
    before, after = mismatch["expected"]["ok"], mismatch["actual"]["ok"]
    for index, (old, new) in enumerate(zip(before, after)):
        if old != new:
            print(index, repr(before[max(0, index-30):index+90]), repr(after[max(0, index-30):index+90]))
            break
    print("lengths", len(before), len(after))
    original, port = json.loads(before), json.loads(after)
    print("nested equality", original == port)
