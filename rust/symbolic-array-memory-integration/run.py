"""Run one validation command and preserve its output and exit status."""
import json
from pathlib import Path
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]

def main():
    name, *command = sys.argv[1:]
    if command and command[0] == "--":
        command.pop(0)
    started = time.monotonic()
    result = subprocess.run(command, cwd=REPO, capture_output=True, encoding="utf-8")
    (HERE / f"{name}.log").write_text(result.stdout + result.stderr, encoding="utf-8")
    value = None
    try:
        value = json.loads(result.stdout)
    except ValueError:
        pass
    if value is not None:
        (HERE / f"{name}.json").write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    path = HERE / "commands.json"
    commands = json.loads(path.read_text()) if path.exists() else {}
    commands[name] = {"command": command, "exit_code": result.returncode, "seconds": round(time.monotonic() - started, 3)}
    path.write_text(json.dumps(commands, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({"name": name, **commands[name]}))
    if isinstance(value, dict):
        print(json.dumps({k: v for k, v in value.items() if k not in ("mismatches", "checks")}, ensure_ascii=False)[:3000])
        if value.get("mismatches"):
            print(json.dumps(value["mismatches"][:1], ensure_ascii=False)[:2500])
        if value.get("checks"):
            print(json.dumps(value["checks"], ensure_ascii=False)[:5000])
    elif result.returncode:
        print((result.stdout + result.stderr)[-10000:])
    else:
        print((result.stdout + result.stderr)[-1200:])
    raise SystemExit(result.returncode)

if __name__ == "__main__":
    main()
