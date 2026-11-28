"""Regressions for contract drift and dishonest denominator acceptance."""
from copy import deepcopy
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import contracts


class ContractValidationTests(unittest.TestCase):
    def setUp(self):
        self.contract = contracts.load(contracts.CONTRACTS)
        self.inventory = contracts.load(contracts.INVENTORY)

    def test_current_reviewed_inventory_validates_without_original_runtime(self):
        result = contracts.validate(self.contract, self.inventory, None)
        self.assertTrue(result["passed"], result["errors"])
        self.assertFalse(result["native_header_contents_checked"])
        self.assertEqual(result["status_count"], 15)

    def test_production_source_change_is_rejected(self):
        changed = deepcopy(self.inventory["production"])
        changed[0]["sources"][0]["sha256_lf"] = "0" * 64
        with patch.object(contracts, "production_inventory", return_value=changed):
            result = contracts.validate(self.contract, self.inventory, None)
        self.assertFalse(result["passed"])
        self.assertTrue(any("source/declaration inventory changed" in error
                            for error in result["errors"]))

    def test_missing_public_capability_anchor_is_rejected(self):
        changed = deepcopy(self.contract)
        changed["contracts"][0]["rust_anchors"][0]["text"] = "pub fn removed_contract_api("
        result = contracts.validate(changed, self.inventory, None)
        self.assertFalse(result["passed"])
        self.assertTrue(any("Rust anchor absent" in error for error in result["errors"]))

    def test_new_original_header_cannot_be_silently_omitted(self):
        with tempfile.TemporaryDirectory(prefix="ferriton-contract-header-") as directory:
            native = Path(directory)
            includes = native / "src/libtriton/includes/triton"
            includes.mkdir(parents=True)
            for name in contracts.header_classification(self.contract):
                (includes / name).touch()
            (includes / "newPublicApi.hpp").touch()
            with self.assertRaisesRegex(ValueError, "unclassified=.*newPublicApi"):
                contracts.native_inventory(native, self.contract)

    def test_new_original_caller_cannot_be_silently_omitted(self):
        with tempfile.TemporaryDirectory(prefix="ferriton-contract-caller-") as directory:
            native = Path(directory)
            includes = native / "src/libtriton/includes/triton"
            includes.mkdir(parents=True)
            for name in contracts.header_classification(self.contract):
                (includes / name).touch()
            tests = native / "src/testers/unittests"
            tests.mkdir(parents=True)
            for row in self.contract["original_caller_tests"]:
                (native / row["path"]).touch()
            (tests / "test_new_caller.py").touch()
            with patch.object(contracts.subprocess, "check_output",
                              return_value=self.contract["native_revision"]):
                with self.assertRaisesRegex(ValueError, "unclassified=.*test_new_caller"):
                    contracts.native_inventory(native, self.contract)


if __name__ == "__main__":
    unittest.main()
