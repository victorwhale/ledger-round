"""Compare the port with the original, bit for bit, on random amounts.

    python3 checks/random_diff.py [--calls 1000000] [--seed 1]

Half the amounts sit on a tie or a few representable doubles away from one: that is where the
last bit of a logarithm decides a cent.
"""

import argparse
import math
import random
import struct
import sys
from collections.abc import Callable, Iterator
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path[:0] = [str(ROOT / "original"), str(ROOT / "rust" / "ledger-round" / "python")]

import float_utils  # noqa: E402
import ledger_round  # noqa: E402

METHODS = ("HALF-UP", "HALF-DOWN", "HALF-EVEN", "UP", "DOWN")
STEPS = (0.01, 0.05, 0.1, 0.5, 0.25, 0.02, 0.001, 0.125, 0.03, 0.07, 1.0, 1, 5, 5.0, 10, 100.0, 3)
MAX_SHOWN = 10


def exact(value: object) -> object:
    """A value that tells -0.0 from 0.0, 3 from 3.0, and every double from its neighbours."""
    if isinstance(value, float):
        return "float", struct.pack("<d", value)
    if isinstance(value, tuple):
        return tuple(exact(item) for item in value)
    return type(value).__name__, value


def answer(function: Callable, args: tuple) -> object:
    try:
        return exact(function(*args))
    except Exception as error:  # the class of the error is part of the answer
        return "raised", type(error).__name__


def amount(rng: random.Random, step: float) -> float | int:
    kind = rng.random()
    if kind < 0.5:
        tie = (rng.randrange(-(10 ** rng.randint(1, 13)), 10 ** rng.randint(1, 13)) + 0.5) * step
        for _ in range(rng.randint(0, 4)):
            tie = math.nextafter(tie, rng.choice((-math.inf, math.inf)))
        return tie
    if kind < 0.8:
        return round(rng.uniform(-1, 1) * 10 ** rng.randint(0, 9), rng.randint(0, 6))
    if kind < 0.9:
        return rng.randint(-(2**53), 2**53) >> rng.randint(0, 53)  # callers pass ints too
    if kind < 0.95:
        return struct.unpack("<d", rng.randbytes(8))[0]
    return rng.choice((0.0, -0.0, math.inf, -math.inf, math.nan, 5e-324, -1.7976931348623157e308))


def calls(rng: random.Random, count: int) -> Iterator[tuple[str, tuple]]:
    for _ in range(count):
        digits = rng.randint(0, 6)
        step = rng.choice(STEPS)
        precision = (digits,) if rng.random() < 0.5 else (None, step)
        grid = 10.0**-digits if len(precision) == 1 else step
        value = amount(rng, grid)
        name = rng.choice(float_utils.__all__)
        if name == "float_round":
            yield name, (value, *(precision + (None,))[:2], rng.choice(METHODS))
        elif name in ("float_compare", "float_div"):
            yield name, (value, amount(rng, grid), *precision)
        elif name == "float_is_zero":
            yield name, (rng.choice((value, value * 1e-6, grid / 2)), *precision)
        else:
            yield name, (value, digits)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--calls", type=int, default=1_000_000)
    parser.add_argument("--seed", type=int, default=1)
    options = parser.parse_args()
    different = raised = 0
    for name, args in calls(random.Random(options.seed), options.calls):
        expected = answer(getattr(float_utils, name), args)
        actual = answer(getattr(ledger_round, name), args)
        raised += expected[0] == "raised"
        if expected != actual:
            different += 1
            if different <= MAX_SHOWN:
                print(f"{name}{args}: original {expected}, port {actual}")
    print(f"{options.calls} calls, {raised} of them errors, {different} different")
    return 1 if different else 0


if __name__ == "__main__":
    sys.exit(main())
