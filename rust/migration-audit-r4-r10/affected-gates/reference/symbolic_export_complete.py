"""Retain initial Python-binding observations and add full native C++ export coverage."""

import json
from pathlib import Path
import sys
from symbolic_export import _build, _native, _programs, scenario as scenario


def full_scenario(request: str) -> str:
    """Observe full pinned C++ export arguments, preserving native string lengths and failure modes."""
    try:
        arg = json.loads(request)
        if not isinstance(arg, dict) or set(arg) != {"case", "representation", "comments", "assertions"}: return '"invalid request"'
        if type(arg["case"]) is not int or not 0 <= arg["case"] < len(_programs()) + 2: return '"invalid request"'
        if type(arg["representation"]) is not int or not 0 <= arg["representation"] < 3: return '"invalid request"'
        if type(arg["comments"]) is not bool or type(arg["assertions"]) is not bool: return '"invalid request"'
    except (ValueError, TypeError):
        return '"invalid request"'
    t, _ = _native()
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "symbolic-export-fixtures/native-build/Release"))
    import _symbolic_export_oracle as native
    fixture = _programs()[arg["case"]] if arg["case"] < len(_programs()) else {}
    if fixture:
        ctx, expr, owners = _build(fixture, t)
    else:
        ctx = t.TritonContext(t.ARCH.AARCH64) if arg["case"] == len(_programs()) else t.TritonContext()
        expr = None
    if fixture.get("name") == "comments":
        native.metadata(expr, fixture["ops"][-1][-1], "0x4000: mov x0, #42\x00尾端")
    ctx.setAstRepresentationMode(arg["representation"])
    exports = []
    for python in (True, False, True):
        try:
            row = {"text": native.export_expression(ctx, expr, python, arg["assertions"], arg["comments"])}
        except Exception as error:
            row = {"error": str(error)}
        row["mode"] = ctx.getAstRepresentationMode()
        exports.append(row)
    return json.dumps({"exports": exports}, ensure_ascii=False, separators=(",", ":"))
