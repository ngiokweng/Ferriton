"""Record fields not exposed by Triton's Python wrappers using the native CPU seam."""
import json
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROBE = HERE.parent / "oracle-native/cpu-probe-build/Release/cpu_probe.exe"
INPUTS = [
    (False, "0x1002", "04001fe5"),  # ARM PC+8, four-byte alignment
    (False, "0x100001002", "04001fe5"),  # the source mask truncates to 32 bits
    (False, "0x1000", "020011e7"),  # subtracted index register
    (False, "0x1000", "040011e4"),  # subtracted post-index immediate
    (False, "0x1000", "610020e0"),  # RRX register operand
    (True, "0x1002", "0048"),  # Thumb PC+4, four-byte alignment
    (True, "0x1002", "dfe800f0"),  # TBB: no PC alignment
    (True, "0x100001002", "dfe810f0"),  # TBH: no 32-bit mask
]


def main():
    rows = []
    for thumb, address, code in INPUTS:
        command = [str(PROBE), "--arm32-decode", "thumb" if thumb else "arm", address, code]
        left = json.loads(subprocess.check_output(command, text=True))
        right = json.loads(subprocess.check_output(command, text=True))
        if left != right:
            raise RuntimeError(f"unstable native result: {command}")
        if "operands" not in left:
            raise RuntimeError("rebuild the native probe with --arm32-decode support first")
        rows.append(dict(thumb=thumb, address=address, code=code, expected=left))
    # Keep the existing native CPU/exclusive-tag checks in this recording workflow too.
    subprocess.run([str(PROBE)], check=True, capture_output=True)
    path = HERE / "native-cases.json"
    path.write_text(json.dumps(rows, indent=2) + "\n", encoding="utf-8")
    print(f"recorded {len(rows)} native disassembly cases twice; CPU probe passed")


if __name__ == "__main__":
    main()
