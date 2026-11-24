"""Record additive JSON traps without changing the initial native recording or frozen plan."""

import importlib.util
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def inputs():
    """Yield duplicate nonstandard numbers, oversized integers and a deeply nested ignored value."""
    base = '{"arch":"arm32","action":"enable","mode":0,"mask":0,"trigger":"direct","failure":0}'
    for key in ("mode", "mask", "failure"):
        for token in ("NaN", "Infinity", "-Infinity"):
            yield base.replace(f'"{key}":0', f'"{key}":{token},"{key}":0')
    yield base.replace('"mask":0', '"mask":NaN,"\\u006dask":0')
    for ignored in ("1" * 4301, "[" * 1100 + "0" + "]" * 1100):
        yield base.replace('"mask":0', f'"mask":{ignored},"mask":0')


def main():
    """Freeze twelve source-observed extra cases and ten deterministic comparisons each."""
    spec = importlib.util.spec_from_file_location("mode_extra_original", ROOT / "rust/reference/callback_mode.py")
    original = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(original)
    cases = []
    for text in inputs():
        expected = original.scenario(text)
        assert all(original.scenario(text) == expected for _ in range(10))
        cases.append({"fn": "scenario", "args": [text], "ok": expected})
    assert len(cases) == 12
    assert all(case["ok"] != original.INVALID for case in cases[:10])
    assert cases[10]["ok"] == original.INVALID
    content = "".join(json.dumps(case, sort_keys=True, separators=(",", ":")) + "\n" for case in cases)
    path = HERE / "transport-observations.jsonl"
    if path.exists():
        assert path.read_bytes() == content.encode("utf-8")
    else:
        path.write_text(content, encoding="utf-8", newline="\n")
    print("Frozen 12 additive native JSON cases, 120 deterministic comparisons.")


if __name__ == "__main__":
    main()
