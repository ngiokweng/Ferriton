"""Probe every native lifetime scenario twice in isolated processes before recording."""

from hashlib import sha256
import itertools
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def main():
    """Retain deterministic native output and exact inputs without editing old recordings."""
    requests = []
    for arch, mutation, kind in itertools.product(range(2), range(2), range(5)):
        requests.append([0, arch, kind, mutation, 0])
        if kind == 4:
            requests.append([0, arch, kind, mutation, 1])
    requests += [[1, arch, seed, 0, 0] for arch, seed in itertools.product(range(2), range(8))]
    observations = []
    for request in requests:
        script = "import sys;sys.path.insert(0,'rust/reference');import lifetime_audit;print(lifetime_audit.scenario(sys.argv[1]))"
        outputs = []
        for _ in range(2):
            result = subprocess.run([sys.executable, "-c", script, json.dumps(request)], cwd=ROOT,
                                    capture_output=True, text=True, encoding="utf-8", timeout=20)
            if result.returncode:
                raise RuntimeError(f"Native probe {request}: exit {result.returncode}: {result.stderr}")
            outputs.append(result.stdout.strip())
        if outputs[0] != outputs[1]:
            raise RuntimeError(f"Unstable native output for {request}: {outputs}")
        observations.append({"request": request, "output": json.loads(outputs[0]), "runs": 2})
    inputs = [{"fn": "scenario", "args": [json.dumps(request, separators=(",", ":"))]} for request in requests]
    (HERE / "inputs.jsonl").write_text("".join(json.dumps(value) + "\n" for value in inputs), encoding="utf-8", newline="\n")
    paths = [HERE / "native/observe.cpp", ROOT / "rust/reference/lifetime_audit.py",
             HERE / "native-build/Release/lifetime_audit_oracle.dll",
             HERE / "native-build/Release/triton.dll", HERE / "native-build/Release/capstone.dll"]
    boundaries = []
    for arch in range(2):
        script = ("import ctypes,sys;sys.path.insert(0,'rust/reference');import lifetime_audit;"
                  "lifetime_audit._observer();"
                  "call=ctypes.CDLL(str(lifetime_audit.Path('rust/lifetime-audit-fixtures/native-build/Release/lifetime_audit_oracle.dll').resolve())).observe_lifetime_boundaries;"
                  "call.argtypes=(ctypes.c_uint,);call.restype=ctypes.c_char_p;print(call(int(sys.argv[1])).decode())")
        outputs = []
        for _ in range(2):
            result = subprocess.run([sys.executable, "-c", script, str(arch)], cwd=ROOT,
                                    capture_output=True, text=True, encoding="utf-8", timeout=20)
            if result.returncode: raise RuntimeError(f"Boundary probe {arch}: {result.returncode}: {result.stderr}")
            outputs.append(json.loads(result.stdout))
        if outputs[0] != outputs[1]: raise RuntimeError(f"Unstable boundary observation: {outputs}")
        assert outputs[0] == [0, 0, 1, 1, 7, 0], outputs
        boundaries.append({"architecture": arch, "output": outputs[0], "runs": 2})
    seal = {str(path.relative_to(ROOT)).replace("\\", "/"): sha256(path.read_bytes()).hexdigest() for path in paths}
    (HERE / "native-probes.json").write_text(json.dumps({"passed": True, "processes": 2 * len(requests),
        "observations": observations, "boundary_processes": 4, "boundaries": boundaries,
        "sha256": seal}, indent=2) + "\n", encoding="utf-8", newline="\n")
    print(f"{len(requests)} native lifetime requests passed in {2 * len(requests)} isolated processes")


if __name__ == "__main__":
    main()
