"""Check that caught-raise coverage cannot accept unexecuted or mismatching paths."""

from pathlib import Path
import tempfile
from trace_errors import coverage

with tempfile.TemporaryDirectory() as folder:
    path=Path(folder) / "sample.py"
    path.write_text("def scenario(x):\n    try:\n        if x: raise ValueError('bad')\n        return 'ok'\n    except ValueError: return 'caught'\n")
    sites=[["scenario","sample.py",3]]
    assert coverage(folder,[dict(fn="scenario",args=[True],ok="caught")],sites)==["scenario"]
    assert coverage(folder,[dict(fn="scenario",args=[False],ok="ok")],sites)==[]
    assert coverage(folder,[dict(fn="scenario",args=[True],ok="wrong")],sites)==[]
    assert coverage(folder,[dict(fn="scenario",args=[True],ok="caught")],[["scenario","sample.py",4]])==[]
print("4 caught-raise coverage checks passed")
