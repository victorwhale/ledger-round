"""Run Odoo's own test file against the original and against the Rust port.

    python3 checks/odoo_tests.py

The test file is Odoo's, unchanged. Only its two imports are provided here, since these tests
need neither a database nor the rest of Odoo.
"""

import runpy
import sys
import types
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TESTS = ROOT / "tests" / "upstream_test_float_utils.py"


def run(tools: types.ModuleType) -> bool:
    common = types.ModuleType("odoo.tests.common")
    common.TransactionCase = unittest.TestCase
    common.tagged = lambda *_tags: lambda case: case
    sys.modules.update({
        "odoo": types.ModuleType("odoo"),
        "odoo.tests": types.ModuleType("odoo.tests"),
        "odoo.tests.common": common,
        "odoo.tools": tools,
    })
    case = runpy.run_path(str(TESTS))["TestFloatPrecision"]
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(case)
    print(f"{tools.__name__}: {suite.countTestCases()} test methods", flush=True)
    result = unittest.TextTestRunner(verbosity=1).run(suite)
    return result.wasSuccessful() and result.testsRun > 0


if __name__ == "__main__":
    sys.path[:0] = [str(ROOT / "original"), str(ROOT / "rust" / "ledger-round" / "python")]
    import float_utils
    import ledger_round

    outcomes = [run(module) for module in (float_utils, ledger_round)]
    sys.exit(0 if all(outcomes) else 1)
