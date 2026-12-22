"""Replay every recorded call through the original and the port, and compare all three answers.

    python3 checks/replay.py

The recording was made on macOS arm64. The original is asked again, since its last bit depends on
this machine's `log2` and `pow`: the port has to match what the original answers here. Uses only the standard library.
"""

import inspect
import json
import struct
import sys
from collections.abc import Callable
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CRATE = ROOT / "rust" / "ledger-round"
sys.path[:0] = [str(ROOT / "original"), str(CRATE / "python")]

import float_utils  # noqa: E402
import ledger_round  # noqa: E402

UNDEFINED = object()
MAX_SHOWN = 10


def decode(value: object) -> object:
    """A recorded value: JSON, with one-key markers for what JSON cannot hold."""
    if isinstance(value, list):
        return [decode(item) for item in value]
    if not isinstance(value, dict):
        return value
    if len(value) == 1:
        (marker, content), = value.items()
        if marker == "$undefined":
            return UNDEFINED
        if marker == "$int":
            return int(content)
        if marker in ("$float", "$num"):
            return float(content.replace("Infinity", "inf"))
        if marker == "$tuple":
            return tuple(decode(item) for item in content)
    return {key: decode(item) for key, item in value.items()}


def exact(value: object) -> object:
    if isinstance(value, float):
        return "float", "nan" if value != value else struct.pack("<d", value).hex()
    if isinstance(value, tuple):
        return tuple(exact(item) for item in value)
    return type(value).__name__, value


def answer(function: Callable, args: list, kwargs: dict) -> object:
    try:
        return exact(function(*args, **kwargs))
    except Exception as error:  # the class of the error is part of the answer
        return "raised", type(error).__name__


def arguments(case: dict) -> tuple[list, dict]:
    defaults = [p.default for p in inspect.signature(getattr(float_utils, case["fn"])).parameters.values()]
    args = [
        default if value is UNDEFINED else value
        for value, default in zip(map(decode, case["args"]), defaults)
    ]
    kwargs = {name: decode(value) for name, value in case.get("kwargs", {}).items()}
    return args, {name: value for name, value in kwargs.items() if value is not UNDEFINED}


def beyond_i64(args: list, kwargs: dict) -> bool:
    values = [*args, *kwargs.values()]
    return any(type(v) is int and not -(2**63) <= v < 2**63 for v in values)


def main() -> int:
    lines = (CRATE / "cases.jsonl").read_text(encoding="utf-8").splitlines()
    changed = accepted = different = 0
    for case in map(json.loads, lines):
        args, kwargs = arguments(case)
        recorded = (
            ("raised", case["error"].split(":")[0]) if "error" in case else exact(decode(case["ok"]))
        )
        original = answer(getattr(float_utils, case["fn"]), args, kwargs)
        port = answer(getattr(ledger_round, case["fn"]), args, kwargs)
        if original != recorded:
            changed += 1
            print(f"original changed: {case['fn']}{args}{kwargs}: {recorded}, now {original}")
        if port == original:
            continue
        if port == ("raised", "OverflowError") and beyond_i64(args, kwargs):
            accepted += 1
            continue
        different += 1
        if different <= MAX_SHOWN:
            print(f"{case['fn']}{args}{kwargs}: original {original}, port {port}")
    print(
        f"{len(lines)} recorded calls: {different} different, {accepted} accepted "
        f"(an int beyond 64 bits), {changed} where the original no longer gives the recorded answer"
    )
    # A changed original is this machine's math library, not the port: it is shown, not failed.
    return 1 if different or not lines else 0


if __name__ == "__main__":
    sys.exit(main())
