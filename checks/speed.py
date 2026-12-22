"""Time one call of each function, original against port.

    python3 checks/speed.py
"""

import sys
import timeit
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path[:0] = [str(ROOT / "original"), str(ROOT / "rust" / "ledger-round" / "python")]

import float_utils  # noqa: E402
import ledger_round  # noqa: E402

CALLS = {
    "float_round": (2.675, 2),
    "float_compare": (2.675, 2.68, 2),
    "float_is_zero": (0.004, 2),
    "float_div": (50.4, 16.8, 2),
    "float_repr": (2.675, 2),
    "float_split_str": (2.675, 2),
    "float_split": (2.675, 2),
}
NUMBER = 200_000


def nanoseconds(function, args) -> float:
    return min(timeit.repeat(lambda: function(*args), number=NUMBER, repeat=5)) / NUMBER * 1e9


if __name__ == "__main__":
    print(f"{'function':<16}{'Python':>10}{'Rust':>10}{'ratio':>8}")
    for name, args in CALLS.items():
        before, after = (nanoseconds(getattr(m, name), args) for m in (float_utils, ledger_round))
        print(f"{name:<16}{before:>7.0f} ns{after:>7.0f} ns{before / after:>7.1f}x")
