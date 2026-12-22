"""Put known mistakes into a copy of the port and see that the checks report each one.

    python3 checks/mistakes.py

It rebuilds the port once per mistake, so it takes a few minutes the first time.
"""

import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PORT = Path("rust/ledger-round/src/port.rs")
MISTAKES = (
    ("a smaller epsilon", "log2() - 50.0", "log2() - 52.0"),
    ("no epsilon in HALF-UP", "round_half_away(scaled + epsilon.copysign(scaled))", "round_half_away(scaled)"),
    ("a wrong inverse for 0.02", "(2.0, 5.0)", "(2.0, 5.0000000000000009)"),
    ("HALF-EVEN always down", "floor + floor.rem_euclid(2.0)", "floor"),
    ("a truncating division", "div_mod_floor(&divisor)", "div_rem(&divisor)"),
    ("a negative zero from DOWN", "down.trunc() + 0.0", "down.trunc()"),
    ("pow the compiler can rewrite", "black_box(base).powf(black_box(exponent))", "base.powf(exponent)"),
)
# On Linux (glibc 2.36, arm64) the rewritten `pow` gave the same bits in every call we tried.
MACOS_ONLY = "pow the compiler can rewrite"
CHECKS = (["checks/replay.py"], ["checks/random_diff.py", "--calls", "300000"])


def main() -> int:
    source = (ROOT / PORT).read_text(encoding="utf-8")
    missed = 0
    with tempfile.TemporaryDirectory() as folder:
        copy = Path(folder) / "ledger-round"
        shutil.copytree(ROOT, copy, ignore=shutil.ignore_patterns("target", ".git", ".build"))
        environment = {**os.environ, "CARGO_TARGET_DIR": str(Path(folder) / "target")}
        for name, right, wrong in (("the port as it is", "", ""), *MISTAKES):
            if right and source.count(right) != 1:
                raise SystemExit(f"{name}: `{right}` is not in the port exactly once")
            (copy / PORT).write_text(source.replace(right, wrong) if right else source, encoding="utf-8")
            subprocess.run(["./build.sh"], cwd=copy, env=environment, check=True, capture_output=True)
            failed = [
                Path(check[0]).stem
                for check in CHECKS
                if subprocess.run([sys.executable, *check], cwd=copy, capture_output=True).returncode
            ]
            expected = bool(right) and (name != MACOS_ONLY or sys.platform == "darwin")
            ok = bool(failed) == expected or (name == MACOS_ONLY and bool(failed))
            missed += not ok
            print(f"{'ok  ' if ok else 'FAIL'} {name}: {'reported by ' + ', '.join(failed) if failed else 'no difference'}", flush=True)
    return 1 if missed else 0


if __name__ == "__main__":
    sys.exit(main())
