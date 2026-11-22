"""Seal checkpoint documentation after the full implementation audit passes.

Verify all tested artifacts/reports are unchanged; update only document hashes
and their preservation receipt, without repeating completed runtime checks.
"""
import json

from verify import HERE, REPO, digest, preservation, save

path = HERE / "validation.json"
result = json.loads(path.read_text(encoding="utf-8"))
assert result["passed"] and result["checkpoint"] == "ADR-029"
for collection in ("artifacts_sha256", "reports_sha256"):
    for name, expected in result[collection].items():
        assert digest(REPO / name) == expected, ("tested artifact changed", name)
preserved = preservation()
save("preservation.json", preserved)
result["preservation"] = preserved
result["reports_sha256"]["rust/instruction-integration/preservation.json"] = digest(HERE / "preservation.json")
result["checkpoint_docs_sha256"] = {name: digest(REPO / name) for name in result["checkpoint_docs_sha256"]}
result["documentation_sealed"] = True
result["completed_date"] = "2026-11-22"
save("validation.json", result)
print(json.dumps({"passed": True, "checkpoint": result["checkpoint"],
                  "baseline_artifacts": preserved["baseline_artifacts"],
                  "unchanged_artifacts": preserved["unchanged_artifacts"],
                  "documentation_sealed": True}, indent=2))
