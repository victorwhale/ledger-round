# ledger-round

The rounding that decides the cents on an Odoo invoice, ported to Rust and checked against the
original Python, bit for bit.

```python
>>> round(2.675, 2)              # Python: 2.675 is stored as 2.67499999999999982...
2.67
>>> ledger_round.float_round(2.675, 2)
2.68
```

This is a port of [`odoo/tools/float_utils.py`](original/float_utils.py): `float_round`,
`float_compare`, `float_is_zero`, `float_div`, `float_repr`, `float_split` and
`float_split_str`. It is an independent project, not affiliated with or endorsed by Odoo S.A.

## Check it yourself

You need Rust 1.97 or later and Python 3.10 or later.

```sh
./build.sh
python3 checks/odoo_tests.py     # Odoo's own test file, against the original and the port
python3 checks/replay.py         # 8,436 recorded calls, original and port
python3 checks/random_diff.py    # a million random calls, compared bit for bit
python3 checks/mistakes.py       # puts seven mistakes into the port and sees each one reported
```

## What was compared

| Check | Result |
|---|---|
| Odoo's own test file, unchanged | 5 of 5 test methods pass on the port |
| Recorded calls (amounts, ties, odd steps, errors) | 8,424 of 8,436 identical, 12 accepted (below) |
| Random calls, half of them on or next to a tie, macOS arm64 | 40,000,000 (seeds 1 to 8), none different |
| The same on Linux arm64 (glibc 2.36) | 3,000,000 (seed 5), none different |
| The same in [CI](https://github.com/victorwhale/ledger-round/actions), on Linux x86-64, Linux arm64 and macOS arm64 | 3,000,000 on each, none different |
| Seven mistakes put into the port on purpose | all seven reported on macOS, six on Linux, where the seventh changes nothing |

"Identical" means the same bits, the same type (`3` is not `3.0`, `-0.0` is not `0.0`) and the
same class of error. Error messages are not compared. This is a test result, not a proof.

## What the comparison taught us

- **`pow` is not `exp2`.** Written the obvious way, the compiler may turn `pow(2, x)` into
  `exp2(x)`. The last bit can change, and here the last bit decides which way a tie goes. On
  macOS two recorded calls caught it and 300,000 random ones did not. On Linux it changed nothing.
- **The original depends on the machine.** At 20 digits, `float_split(100.0, 20)` ends in
  `7105427` on macOS and `9947598` on Linux: the last bit of the C library's `log2` or `pow`
  differs. That is 2 of the 8,436 recorded calls, none of them at a precision used for money. The
  port calls the same C library, and gives the original's answer on both.
- **A `float` that is an `int`.** `float_round(2.5, 0, rounding_method="UP")` returns `3`, not
  `3.0`, although the signature says `float`. The port does the same.
- **Rounding once, not twice.** With an int step, `float_div` works on exact ints. A first version
  of the port went through a double and was one bit off in 7 of 20 million calls.

## Is it faster?

About twice per call on an Apple laptop (1.7 to 2.8 times, `python3 checks/speed.py`), which saves
less than two microseconds. We have not measured a whole Odoo workload, so do not expect a faster server from
this. The point is the method: a port you can check rather than trust.

## Limits

The comparison covers floats, and ints up to 2^53. Outside of that the port is not a drop-in:

- An int precision beyond 64 bits raises `OverflowError`, where the original answers or raises
  another error. Those are the 12 accepted differences.
- An int amount or an int step beyond 2^53 is converted to a double first, so the answer can differ.
- Types are checked. `float_round(Decimal("2.675"), 2)` gives `2.68` where the original raises
  `TypeError`, and a `Decimal` or `Fraction` step raises `TypeError` where the original accepts it.
- `float_split` with thousands of digits answers where Python refuses to parse such a long int.
- `json_float_round` is not ported: the module does not list it in `__all__`.
- Not checked on Windows.

## How it was made

The bindings and the recording come from
[rust-anything](https://github.com/erkamyaman/rust-anything). The port was written with an AI
assistant, and every result above comes from running the checks. The original is Odoo's file at commit
[`58511ae6`](https://github.com/odoo/odoo/blob/58511ae6c7113cc3c5c5231cbd87c118e99aa8f1/odoo/tools/float_utils.py).

## License

LGPL-3.0, like the original. See [LICENSE](LICENSE) and [COPYRIGHT](COPYRIGHT). `original/float_utils.py` and
`tests/upstream_test_float_utils.py` are Odoo's files, unchanged.
