"""Write the recorded inputs: Odoo's own test amounts, exact ties, and unusual steps.

    python3 checks/make_inputs.py > rust/inputs/float_utils.jsonl
"""

import json
import random

METHODS = ["HALF-UP", "HALF-DOWN", "HALF-EVEN", "UP", "DOWN"]
STEPS = [0.01, 0.05, 0.1, 0.5, 0.25, 0.125, 0.2, 0.02, 0.001, 0.0001, 1.0, 3.0, 5.0, 10.0, 100.0, 0.03, 0.07, 1 / 3]
AMOUNTS = [
    2.674, 2.675, 0.001, 0.0049, 0.005, 6.6 * 0.175, 5.015, 5.025, 2.6735, 2.6745, 2.6744, 0.0004,
    357.4555, 457.4554, 8.175, 8.1751, 6.0, 1.8, 2.425, 2.4249, 2.5, 457.444, 457.3, 457.5, 457.1,
    1.005, 1.015, 1.115, 0.285, 1.255, 10.235, 1234567.895, 99999999.995, 4503599627370495.5,
    0.0, 5e-324, 2.2250738585072014e-308, 1.7976931348623157e308, 2**49 + 0.5, 2**52 + 0.5,
]
PAIRS = [
    (50.4, 16.8), (0.3, 0.1), (7.35, 1.05), (0.1 + 0.2, 0.1), (50.5, 16.8), (0.25, 0.1), (0.07, 0.1),
    (1.0, 0.05), (4.35, 0.05), (0.95, 0.1), (2.55, 0.1), (2.675, 2.68), (2.676, 2.68), (557.4555, 557.4556),
    (657.4444, 657.445), (0.006, 0.002), (1e300, 0.01), (1.0, 0.0), (0.001, 0.002), (3.0, 2.68),
]


def cases():
    for amount in AMOUNTS:
        for value in (amount, -amount):
            for method in METHODS:
                for digits in (0, 2, 3):
                    yield "float_round", [value, digits, None, method]
                yield "float_round", [value, None, 0.05, method]
            for digits in (0, 1, 2, 3, 6, 15):
                yield "float_is_zero", [value, digits]
                yield "float_repr", [value, digits]
                yield "float_split", [value, digits]
                yield "float_split_str", [value, digits]
    for first, second in PAIRS:
        for a, b in ((first, second), (-first, second), (first, -second), (second, first)):
            for digits in (0, 2, 3):
                yield "float_compare", [a, b, digits]
                yield "float_div", [a, b, digits]
            for step in (0.05, 0.1, 5.0):
                yield "float_compare", [a, b, None, step]
                yield "float_div", [a, b, None, step]
    rng = random.Random(20261222)
    for step in STEPS:
        for method in METHODS:
            for _ in range(8):
                tie = (rng.randrange(-10**6, 10**6) + 0.5) * step
                yield "float_round", [tie, None, step, method]
    # An int step gives an int back for some methods, and a float number of digits is accepted.
    for amount in (457.5, 457.1, -457.3, 2.5, 3.5, -0.4, 1e17, 1e300):
        for method in METHODS:
            for step in (1, 3, 5, 100, 10**15):
                yield "float_round", [amount, None, step, method]
            for digits in (0.0, 2.0, 0.5, -1):
                yield "float_round", [amount, digits, None, method]
        for step in (1, 5):
            yield "float_div", [amount, 5.0, None, step]
            yield "float_is_zero", [amount, None, step]
            yield "float_compare", [amount, 457.0, None, step]
    # An int step divides exact ints in the original, which rounds to a double only once.
    for a, b, step in ((23730433.64, -1.8002478945862523e20, 5), (12204059295505.5, -2.9563810279628517e24, 3),
                       (1.5202426630678592e268, 7.89107305018927e31, 10)):
        yield "float_div", [a, b, None, step]
    # Rounding the largest double to a coarse step passes the largest double.
    for step in (5, 5.0, 10, 100.0):
        for method in METHODS:
            yield "float_round", [-1.7976931348623157e308, None, step, method]
    yield "float_round", [1.0, 2, 0.01]
    yield "float_round", [1.0]
    yield "float_round", [1.0, 2, None, "NEAREST"]


if __name__ == "__main__":
    for name, args in cases():
        print(json.dumps({"fn": name, "args": args}))
