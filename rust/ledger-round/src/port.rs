// Ported in December 2026 from Odoo's odoo/tools/float_utils.py, Copyright Odoo S.A.
// Licensed under the GNU Lesser General Public License, version 3. See the LICENSE file.

//! The Rust port of `original/float_utils.py`.
//!
//! The original computes in IEEE-754 doubles and calls the platform's `log2` and `pow`. The
//! port makes the same calls in the same order, because the last bit of either decides which
//! way a tie goes.

#![forbid(unsafe_code)]

use crate::pynum::Num;
use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{FromPrimitive, ToPrimitive, Zero};
use serde_json::{Value, json};
use std::hint::black_box;

/// How a value halfway between two steps, or anywhere between them, is rounded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    HalfUp,
    HalfEven,
    HalfDown,
    Up,
    Down,
}

impl Method {
    fn parse(value: Option<&Value>) -> Result<Self, String> {
        let Some(value) = value else {
            return Ok(Self::HalfUp);
        };
        match value.as_str() {
            Some("HALF-UP") => Ok(Self::HalfUp),
            Some("HALF-EVEN") => Ok(Self::HalfEven),
            Some("HALF-DOWN") => Ok(Self::HalfDown),
            Some("UP") => Ok(Self::Up),
            Some("DOWN") => Ok(Self::Down),
            Some(other) => Err(format!("ValueError: unknown rounding method: {other}")),
            None => Err(format!("ValueError: unknown rounding method: {value}")),
        }
    }
}

/// C's `pow`, as CPython calls it. With a constant operand LLVM would turn `pow(2, x)` into
/// `exp2(x)` and `pow(x, 2)` into `x * x`, which can differ from `pow` in the last bit.
fn pow(base: f64, exponent: f64) -> f64 {
    black_box(base).powf(black_box(exponent))
}

/// The step to round to, from exactly one of the two ways to give it. It is an int where the
/// original's is: when the caller gives an int, or asks for no digits (`10 ** -0` is `1`).
fn step(digits: Option<Num>, rounding: Option<Num>) -> Result<Num, String> {
    match (digits, rounding) {
        (None, Some(rounding)) if rounding.f() > 0.0 => Ok(rounding),
        (None, Some(rounding)) => Err(format!(
            "AssertionError: precision_rounding must be positive, got {:?}",
            rounding.f()
        )),
        (Some(Num::Int(0)), None) => Ok(Num::Int(1)),
        (Some(digits), None) if digits.f() >= 0.0 && digits.f().fract() == 0.0 => {
            Ok(Num::Float(pow(10.0, -digits.f())))
        }
        (Some(digits), None) => Err(format!(
            "AssertionError: precision_digits must be a non-negative integer, got {:?}",
            digits.f()
        )),
        _ => Err(
            "AssertionError: exactly one of precision_digits and precision_rounding must be specified"
                .into(),
        ),
    }
}

/// Python refuses to make an int from an infinity or a NaN.
fn finite(x: f64) -> Result<f64, String> {
    if x.is_nan() {
        Err("ValueError: cannot convert float NaN to integer".into())
    } else if x.is_infinite() {
        Err("OverflowError: cannot convert float infinity to integer".into())
    } else {
        Ok(x)
    }
}

/// The original's `round`: ties away from zero, and the sign of zero is kept.
fn round_half_away(x: f64) -> Result<f64, String> {
    let nearest = finite(x)?.round_ties_even();
    if (x + 1.0).round_ties_even() - nearest != 1.0 {
        return Ok(x + 0.5_f64.copysign(x));
    }
    Ok(nearest.copysign(x))
}

/// The original's `float_invert`: exact for the steps currencies use.
fn invert(x: f64) -> Result<f64, String> {
    let text = format!("{x:.15e}");
    let (coefficient, exponent) = text.split_once('e').ok_or("ValueError: not a number")?;
    let parse = |s: &str| s.parse::<f64>().map_err(|e| format!("ValueError: {e}"));
    let exponent: i32 = exponent.parse().map_err(|e| format!("ValueError: {e}"))?;
    if (-10..=-1).contains(&exponent) {
        for (digit, inverse) in [(1.0, 10.0), (2.0, 5.0), (5.0, 2.0)] {
            // 1e-3 -> 1e3, 2e-3 -> 5e2, 5e-3 -> 2e2: only for the double the literal gives.
            if x == parse(&format!("{digit}e{exponent}"))? {
                return parse(&format!("{inverse}e{}", -exponent - 1));
            }
        }
    }
    Ok(parse(&format!("{coefficient}e{}", -exponent))? / pow(parse(coefficient)?, 2.0))
}

/// A rounded value, and its number of steps where the original counts them with an int.
struct Rounded {
    value: f64,
    counted: Option<f64>,
}

/// `value` rounded to a multiple of `step`, which is not negative.
fn round_to(value: f64, step: f64, method: Result<Method, String>) -> Result<Rounded, String> {
    if step == 0.0 || value == 0.0 {
        return Ok(Rounded {
            value: 0.0,
            counted: None,
        });
    }
    // Multiplying by the inverse of a small step loses less than dividing by the step.
    let (factor, inverted) = if step < 1.0 {
        (invert(step)?, true)
    } else {
        (step, false)
    };
    let scaled = if inverted {
        value * factor
    } else {
        value / factor
    };
    let (steps, counted) = whole_steps(scaled, method)?;
    let value = if inverted {
        steps / factor
    } else {
        steps * factor
    };
    Ok(Rounded {
        value,
        counted: counted.then_some(steps),
    })
}

/// `scaled` rounded to a whole number, and whether the original has that number as an int.
fn whole_steps(scaled: f64, method: Result<Method, String>) -> Result<(f64, bool), String> {
    if scaled == 0.0 {
        return Err("ValueError: expected a positive input, got 0.0".into());
    }
    // 2.675 is stored as 2.67499999999999982236431605997495353221893310546875. An epsilon of
    // its own magnitude tips such a value over the tie it was written as.
    let epsilon = pow(2.0, scaled.abs().log2() - 50.0);
    Ok(match method? {
        Method::HalfUp => (round_half_away(scaled + epsilon.copysign(scaled))?, false),
        Method::HalfDown => (round_half_away(scaled - epsilon.copysign(scaled))?, false),
        Method::HalfEven => {
            let floor = finite(scaled)?.floor();
            if (0.5 - (scaled - floor).abs()).abs() < epsilon {
                (floor + floor.rem_euclid(2.0), true)
            } else {
                (round_half_away(scaled)?, false)
            }
        }
        // The original goes through an int here, which has no negative zero.
        Method::Up => {
            let up = finite(scaled + (1.0 - epsilon).copysign(scaled))?;
            (up.trunc() + 0.0, true)
        }
        Method::Down => {
            let down = finite(scaled + epsilon.copysign(scaled))?;
            (down.trunc() + 0.0, true)
        }
    })
}

fn half_up(value: f64, step: f64) -> Result<f64, String> {
    if step > 0.0 {
        Ok(round_to(value, step, Ok(Method::HalfUp))?.value)
    } else {
        // 10 ** -400 is 0.0, which the original refuses once it is given as a step.
        Err(format!(
            "AssertionError: precision_rounding must be positive, got {step:?}"
        ))
    }
}

fn is_zero(value: f64, step: f64) -> Result<bool, String> {
    Ok(value == 0.0 || half_up(value, step)?.abs() < step)
}

/// A Python int: as a number when it fits 64 bits, else as the marker recordings use.
fn int(value: &BigInt) -> Value {
    value
        .to_i64()
        .map_or_else(|| json!({"$int": value.to_string()}), |small| json!(small))
}

/// A Python float. JSON has no infinity, which the original gives near the largest double.
fn float(value: f64) -> Value {
    if value.is_finite() {
        json!(value)
    } else {
        crate::js::number(value)
    }
}

fn tuple(first: Value, second: Value) -> Value {
    json!({"$tuple": [first, second]})
}

/// Port of `float_round` (`original/float_utils.py:72`).
///
/// `precision_digits` defaults to `None` in the source.
///
/// `precision_rounding` defaults to `None` in the source.
///
/// `rounding_method` defaults to `'HALF-UP'` in the source.
pub fn float_round(
    value: f64,
    precision_digits: Option<Num>,
    precision_rounding: Option<Num>,
    rounding_method: Option<Value>,
) -> Result<Value, String> {
    let step = step(precision_digits, precision_rounding)?;
    let rounded = round_to(value, step.f(), Method::parse(rounding_method.as_ref()))?;
    // An int count of steps times an int step stays an int in the original, so
    // `float_round(2.5, 0, rounding_method="UP")` is `3`, not `3.0`.
    match (rounded.counted, step) {
        (Some(steps), Num::Int(step)) => BigInt::from_f64(steps)
            .map(|steps| int(&(steps * step)))
            .ok_or_else(|| "OverflowError: cannot convert float infinity to integer".into()),
        _ => Ok(float(rounded.value)),
    }
}

/// Port of `float_is_zero` (`original/float_utils.py:170`).
///
/// `precision_digits` defaults to `None` in the source.
///
/// `precision_rounding` defaults to `None` in the source.
pub fn float_is_zero(
    value: f64,
    precision_digits: Option<Num>,
    precision_rounding: Option<Num>,
) -> Result<bool, String> {
    is_zero(value, step(precision_digits, precision_rounding)?.f())
}

/// Port of `float_compare` (`original/float_utils.py:216`).
///
/// `precision_digits` defaults to `None` in the source.
///
/// `precision_rounding` defaults to `None` in the source.
pub fn float_compare(
    value1: f64,
    value2: f64,
    precision_digits: Option<Num>,
    precision_rounding: Option<Num>,
) -> Result<i64, String> {
    let step = step(precision_digits, precision_rounding)?.f();
    if value1 == value2 {
        return Ok(0);
    }
    let delta = half_up(value1, step)? - half_up(value2, step)?;
    Ok(if is_zero(delta, step)? {
        0
    } else if delta < 0.0 {
        -1
    } else {
        1
    })
}

/// Port of `float_div` (`original/float_utils.py:279`).
///
/// `precision_digits` defaults to `None` in the source.
///
/// `precision_rounding` defaults to `None` in the source.
pub fn float_div(
    value1: f64,
    value2: f64,
    precision_digits: Option<Num>,
    precision_rounding: Option<Num>,
) -> Result<Value, String> {
    let given = step(precision_digits, precision_rounding)?;
    let step = given.f();
    let scale = |value: f64| -> Result<BigInt, String> {
        let rounded = half_up(value, step)?;
        BigInt::from_f64(finite(rounded / step)?.round_ties_even())
            .ok_or_else(|| "OverflowError: cannot convert float infinity to integer".into())
    };
    let (dividend, divisor) = (scale(value1)?, scale(value2)?);
    if divisor.is_zero() {
        return Err("ZeroDivisionError: division by zero".into());
    }
    let (quotient, remainder) = dividend.div_mod_floor(&divisor);
    let remainder = remainder
        .to_f64()
        .ok_or("OverflowError: int too large to convert to float")?;
    let remainder = match given {
        // The original multiplies and divides by an int step exactly, so only the whole count
        // of steps is ever rounded to a double.
        Num::Int(_) if remainder == 0.0 => 0.0,
        Num::Int(_) => whole_steps(remainder, Ok(Method::HalfUp))?.0 * step,
        Num::Float(_) => half_up(remainder * step, step)?,
    };
    Ok(tuple(int(&quotient), float(remainder)))
}

/// Port of `float_repr` (`original/float_utils.py:313`).
pub fn float_repr(value: f64, precision_digits: i64) -> Result<String, String> {
    let step = step(Some(Num::Int(precision_digits)), None)?.f();
    let value = if is_zero(value, step)? { 0.0 } else { value };
    let digits = i32::try_from(precision_digits)
        .map_err(|_| "OverflowError: Python int too large to convert to C int")?;
    Ok(match u16::try_from(digits) {
        Ok(digits) => format!("{value:.*}", usize::from(digits)),
        // Only zero gets here: any other value was refused with its step of 0.0.
        Err(_) => format!("0.{}", "0".repeat(digits as usize)),
    })
}

fn split(value: f64, digits: i64) -> Result<(String, String), String> {
    let rounded = round_to(
        value,
        step(Some(Num::Int(digits)), None)?.f(),
        Ok(Method::HalfUp),
    )?;
    let text = float_repr(rounded.value, digits)?;
    Ok(match text.split_once('.') {
        Some((units, cents)) => (units.into(), cents.into()),
        None => (text, String::new()),
    })
}

/// Port of `float_split_str` (`original/float_utils.py:332`).
pub fn float_split_str(value: f64, precision_digits: i64) -> Result<Value, String> {
    let (units, cents) = split(value, precision_digits)?;
    Ok(tuple(json!(units), json!(cents)))
}

/// Port of `float_split` (`original/float_utils.py:358`).
pub fn float_split(value: f64, precision_digits: i64) -> Result<Value, String> {
    let (units, cents) = split(value, precision_digits)?;
    let parse = |digits: &str| {
        digits
            .parse::<BigInt>()
            .map_err(|e| format!("ValueError: {e}"))
    };
    let cents = if cents.is_empty() { "0" } else { &cents };
    Ok(tuple(int(&parse(&units)?), int(&parse(cents)?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cents(value: f64, method: &str) -> f64 {
        float_round(value, Some(Num::Int(2)), None, Some(json!(method)))
            .unwrap()
            .as_f64()
            .unwrap()
    }

    #[test]
    fn a_price_stored_just_below_the_tie_rounds_as_written() {
        assert_eq!(cents(2.675, "HALF-UP"), 2.68);
        assert_eq!(cents(-2.675, "HALF-UP"), -2.68);
        assert_eq!(cents(2.675, "HALF-DOWN"), 2.67);
        assert_eq!(cents(5.025, "HALF-EVEN"), 5.02);
        assert_eq!(cents(5.015, "HALF-EVEN"), 5.02);
        assert_eq!(cents(2.671, "UP"), 2.68);
        assert_eq!(cents(2.679, "DOWN"), 2.67);
    }

    #[test]
    fn rounding_to_no_digits_gives_an_int_where_the_original_does() {
        let units =
            |method: &str| float_round(2.5, Some(Num::Int(0)), None, Some(json!(method))).unwrap();
        assert_eq!(units("UP"), json!(3));
        assert_eq!(units("HALF-EVEN"), json!(2));
        assert_eq!(units("HALF-UP"), json!(3.0));
        let fives = |step: Num| float_round(457.5, None, Some(step), Some(json!("UP"))).unwrap();
        assert_eq!(fives(Num::Int(5)), json!(460));
        assert_eq!(fives(Num::Float(5.0)), json!(460.0));
    }

    #[test]
    fn steps_invert_exactly() {
        for (step, inverse) in [
            (0.01, 100.0),
            (0.05, 20.0),
            (0.02, 50.0),
            (0.5, 2.0),
            (1e-10, 1e10),
        ] {
            assert_eq!(invert(step).unwrap(), inverse);
        }
    }

    #[test]
    fn one_precision_is_required() {
        for (digits, rounding) in [
            (None, None),
            (Some(Num::Int(2)), Some(Num::Float(0.01))),
            (Some(Num::Int(-1)), None),
            (Some(Num::Float(0.5)), None),
            (None, Some(Num::Float(0.0))),
        ] {
            assert!(
                float_is_zero(0.0, digits, rounding)
                    .unwrap_err()
                    .starts_with("AssertionError")
            );
        }
    }

    #[test]
    fn values_without_an_integer_are_refused() {
        assert!(cents_of(f64::INFINITY).starts_with("OverflowError"));
        assert!(cents_of(f64::NAN).starts_with("ValueError"));
        assert!(
            float_div(1.0, 0.0, Some(Num::Int(2)), None)
                .unwrap_err()
                .starts_with("ZeroDivisionError")
        );
        assert!(Method::parse(Some(&json!("NEAREST"))).is_err());
        let past_the_largest = float_round(f64::MIN, None, Some(Num::Int(5)), None).unwrap();
        assert_eq!(past_the_largest, crate::js::number(f64::NEG_INFINITY));
    }

    fn cents_of(value: f64) -> String {
        float_round(value, Some(Num::Int(2)), None, None).unwrap_err()
    }

    #[test]
    fn division_and_splitting_leave_no_stray_cents() {
        assert_eq!(
            float_div(50.4, 16.8, Some(Num::Int(2)), None).unwrap(),
            json!({"$tuple": [3, 0.0]})
        );
        assert_eq!(float_split(-2.675, 2).unwrap(), json!({"$tuple": [-2, 68]}));
        assert_eq!(
            float_split_str(13.0, 0).unwrap(),
            json!({"$tuple": ["13", ""]})
        );
        assert_eq!(
            float_compare(2.675, 2.68, None, Some(Num::Float(0.01))),
            Ok(0)
        );
        assert_eq!(float_repr(-0.001, 2).unwrap(), "0.00");
        // -1.8002478945862523e20 + 23730433.64, to a step of 5: rounded once, not twice.
        assert_eq!(
            float_div(23730433.64, -1.8002478945862523e20, None, Some(Num::Int(5))).unwrap(),
            json!({"$tuple": [-1, f64::from_le_bytes(*b"\xe6\x98f\x10\xb1\x84#\xc4")]})
        );
    }
}
