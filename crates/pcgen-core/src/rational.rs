//! Exact rational arithmetic for rules values.
//!
//! PCGen rules contain half ranks, 3/4 BAB, fractional saves, and similar
//! values that must not be rounded while the engine is still combining
//! sources.  This type keeps those values exact and only rounds at the
//! display/rule boundary.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Exact rational number backed by a normalized `i64` numerator/denominator.
///
/// Arithmetic is exposed exclusively through checked operations (`checked_add`,
/// `checked_sub`, `checked_mul`, `checked_div`, `checked_neg`) so overflow or
/// division by zero returns `None` instead of panicking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "RawRational")]
pub struct Rational {
    numerator: i64,
    denominator: i64,
}

#[derive(Deserialize)]
struct RawRational {
    numerator: i64,
    denominator: i64,
}

impl TryFrom<RawRational> for Rational {
    type Error = RationalError;

    fn try_from(raw: RawRational) -> Result<Self, Self::Error> {
        Self::new(raw.numerator, raw.denominator)
    }
}

impl Rational {
    pub const ZERO: Self = Self {
        numerator: 0,
        denominator: 1,
    };
    pub const ONE: Self = Self {
        numerator: 1,
        denominator: 1,
    };

    /// Create a normalized rational.  A zero denominator or `i64` range overflow is an error.
    pub fn new(numerator: i64, denominator: i64) -> Result<Self, RationalError> {
        Self::from_i128(i128::from(numerator), i128::from(denominator))
    }

    fn from_i128(numerator: i128, denominator: i128) -> Result<Self, RationalError> {
        if denominator == 0 {
            return Err(RationalError::ZeroDenominator);
        }
        let negative = (numerator < 0) ^ (denominator < 0);
        let abs_n = numerator.unsigned_abs();
        let abs_d = denominator.unsigned_abs();
        let divisor = gcd_u128(abs_n, abs_d).max(1);
        let reduced_n = abs_n / divisor;
        let reduced_d = abs_d / divisor;
        let d = i64::try_from(reduced_d).map_err(|_| RationalError::Overflow)?;
        let n = if negative {
            if reduced_n == (i64::MAX as u128) + 1 {
                i64::MIN
            } else {
                -(i64::try_from(reduced_n).map_err(|_| RationalError::Overflow)?)
            }
        } else {
            i64::try_from(reduced_n).map_err(|_| RationalError::Overflow)?
        };
        Ok(Self {
            numerator: n,
            denominator: d,
        })
    }

    pub const fn from_integer(value: i64) -> Self {
        Self {
            numerator: value,
            denominator: 1,
        }
    }

    pub const fn numerator(self) -> i64 {
        self.numerator
    }

    pub const fn denominator(self) -> i64 {
        self.denominator
    }

    pub fn is_zero(self) -> bool {
        self.numerator == 0
    }

    pub fn is_integer(self) -> bool {
        self.denominator == 1
    }

    /// Floor toward negative infinity.
    pub fn floor(self) -> i64 {
        self.numerator.div_euclid(self.denominator)
    }

    /// Ceiling toward positive infinity.
    pub fn ceil(self) -> i64 {
        let n = i128::from(self.numerator);
        let d = i128::from(self.denominator);
        (n + d - 1).div_euclid(d) as i64
    }

    /// Round half away from zero, matching the common d20 table convention.
    pub fn round(self) -> i64 {
        let n = i128::from(self.numerator);
        let d = i128::from(self.denominator);
        let magnitude = (n.abs() + d / 2) / d;
        let signed = if n < 0 { -magnitude } else { magnitude };
        signed as i64
    }

    pub fn checked_neg(self) -> Option<Self> {
        Some(Self {
            numerator: self.numerator.checked_neg()?,
            denominator: self.denominator,
        })
    }

    pub fn checked_add(self, other: Self) -> Option<Self> {
        let n = i128::from(self.numerator)
            .checked_mul(i128::from(other.denominator))?
            .checked_add(i128::from(other.numerator).checked_mul(i128::from(self.denominator))?)?;
        let d = i128::from(self.denominator).checked_mul(i128::from(other.denominator))?;
        Self::from_i128(n, d).ok()
    }

    pub fn checked_sub(self, other: Self) -> Option<Self> {
        let n = i128::from(self.numerator)
            .checked_mul(i128::from(other.denominator))?
            .checked_sub(i128::from(other.numerator).checked_mul(i128::from(self.denominator))?)?;
        let d = i128::from(self.denominator).checked_mul(i128::from(other.denominator))?;
        Self::from_i128(n, d).ok()
    }

    pub fn checked_mul(self, other: Self) -> Option<Self> {
        let n = i128::from(self.numerator).checked_mul(i128::from(other.numerator))?;
        let d = i128::from(self.denominator).checked_mul(i128::from(other.denominator))?;
        Self::from_i128(n, d).ok()
    }

    pub fn checked_div(self, other: Self) -> Option<Self> {
        if other.is_zero() {
            return None;
        }
        let n = i128::from(self.numerator).checked_mul(i128::from(other.denominator))?;
        let d = i128::from(self.denominator).checked_mul(i128::from(other.numerator))?;
        Self::from_i128(n, d).ok()
    }
}

impl Default for Rational {
    fn default() -> Self {
        Self::ZERO
    }
}

impl fmt::Display for Rational {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.denominator == 1 {
            write!(f, "{}", self.numerator)
        } else {
            write!(f, "{}/{}", self.numerator, self.denominator)
        }
    }
}

impl From<i32> for Rational {
    fn from(value: i32) -> Self {
        Self::from_integer(value as i64)
    }
}

impl From<i64> for Rational {
    fn from(value: i64) -> Self {
        Self::from_integer(value)
    }
}

impl From<Rational> for f64 {
    fn from(value: Rational) -> Self {
        value.numerator as f64 / value.denominator as f64
    }
}

impl PartialOrd for Rational {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Rational {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let left = i128::from(self.numerator) * i128::from(other.denominator);
        let right = i128::from(other.numerator) * i128::from(self.denominator);
        left.cmp(&right)
    }
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }
    a
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RationalError {
    #[error("rational denominator must not be zero")]
    ZeroDenominator,
    #[error("rational value overflows i64 bounds")]
    Overflow,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_rounds_exactly() {
        let half = Rational::new(1, 2).unwrap();
        assert_eq!(half.to_string(), "1/2");
        assert_eq!(half.checked_add(half).unwrap().to_string(), "1");
        assert_eq!(Rational::new(3, 2).unwrap().floor(), 1);
        assert_eq!(Rational::new(3, 2).unwrap().ceil(), 2);
        assert_eq!(Rational::new(-3, 2).unwrap().floor(), -2);
        assert_eq!(Rational::new(-3, 2).unwrap().ceil(), -1);
        assert_eq!(Rational::new(5, 2).unwrap().round(), 3);
        assert_eq!(Rational::new(7, 2).unwrap().round(), 4);
        assert_eq!(Rational::new(-5, 2).unwrap().round(), -3);
        assert_eq!(Rational::new(0, -5).unwrap(), Rational::ZERO);
    }

    #[test]
    fn checked_arithmetic_computes_exact_reduced_results() {
        let half = Rational::new(1, 2).unwrap();
        let third = Rational::new(1, 3).unwrap();
        let three_quarters = Rational::new(3, 4).unwrap();

        assert_eq!(half.checked_add(third), Some(Rational::new(5, 6).unwrap()));
        assert_eq!(half.checked_sub(third), Some(Rational::new(1, 6).unwrap()));
        assert_eq!(third.checked_sub(half), Some(Rational::new(-1, 6).unwrap()));
        assert_eq!(
            three_quarters.checked_mul(Rational::new(2, 3).unwrap()),
            Some(half)
        );
        assert_eq!(
            three_quarters.checked_div(half),
            Some(Rational::new(3, 2).unwrap())
        );
        assert_eq!(half.checked_neg(), Some(Rational::new(-1, 2).unwrap()));
        assert_eq!(Rational::ZERO.checked_neg(), Some(Rational::ZERO));
        // Intermediate values that exceed i64 before reduction still succeed when reduced result fits.
        let half_max = Rational::new(i64::MAX, 2).unwrap();
        assert_eq!(
            half_max.checked_add(half_max),
            Some(Rational::from_integer(i64::MAX))
        );
    }

    #[test]
    fn checked_arithmetic_returns_none_on_overflow_and_divide_by_zero() {
        let max = Rational::from_integer(i64::MAX);
        let min = Rational::from_integer(i64::MIN);
        let one = Rational::ONE;
        let neg_one = Rational::from_integer(-1);

        assert_eq!(max.checked_add(one), None);
        assert_eq!(min.checked_sub(one), None);
        assert_eq!(min.checked_neg(), None);
        assert_eq!(min.checked_mul(neg_one), None);
        assert_eq!(max.checked_mul(Rational::from_integer(2)), None);
        assert_eq!(min.checked_div(neg_one), None);
        assert_eq!(one.checked_div(Rational::ZERO), None);
        assert_eq!(Rational::ZERO.checked_div(Rational::ZERO), None);

        // Coprime large denominators whose LCM exceeds i64::MAX return None cleanly.
        let a = Rational::new(1, i64::MAX).unwrap();
        let b = Rational::new(1, i64::MAX - 1).unwrap();
        assert_eq!(a.checked_add(b), None);
        assert_eq!(a.checked_sub(b), None);
        assert_eq!(a.checked_mul(b), None);
    }

    #[test]
    fn ordering_display_and_conversions_work_at_boundaries() {
        let min = Rational::from_integer(i64::MIN);
        let max = Rational::from_integer(i64::MAX);
        let neg_half = Rational::new(-1, 2).unwrap();
        let half = Rational::new(1, 2).unwrap();

        assert!(min < neg_half);
        assert!(neg_half < Rational::ZERO);
        assert!(Rational::ZERO < half);
        assert!(half < max);
        assert_eq!(Rational::from(3_i32), Rational::from(3_i64));
        assert_eq!(f64::from(half), 0.5);
        assert_eq!(Rational::from(42).to_string(), "42");
        assert_eq!(neg_half.to_string(), "-1/2");
        assert_eq!(max.floor(), i64::MAX);
        assert_eq!(max.ceil(), i64::MAX);
        assert_eq!(max.round(), i64::MAX);
    }

    #[test]
    fn rejects_zero_denominator_and_overflow() {
        assert_eq!(Rational::new(1, 0), Err(RationalError::ZeroDenominator));
        assert_eq!(Rational::new(1, i64::MIN), Err(RationalError::Overflow));
        assert_eq!(Rational::new(i64::MIN, -1), Err(RationalError::Overflow));
        let min_int = Rational::new(i64::MIN, 1).unwrap();
        assert_eq!(min_int.floor(), i64::MIN);
        assert_eq!(min_int.ceil(), i64::MIN);
        assert_eq!(min_int.round(), i64::MIN);
        assert_eq!(min_int.checked_neg(), None);
    }

    #[test]
    fn deserialize_validates_and_normalizes() {
        let bad: Result<Rational, _> = serde_json::from_str(r#"{"numerator":1,"denominator":0}"#);
        assert!(bad.is_err());

        let bad_overflow: Result<Rational, _> =
            serde_json::from_str(&format!(r#"{{"numerator":1,"denominator":{}}}"#, i64::MIN));
        assert!(bad_overflow.is_err());

        let unreduced: Rational =
            serde_json::from_str(r#"{"numerator":2,"denominator":4}"#).unwrap();
        assert_eq!(unreduced, Rational::new(1, 2).unwrap());

        let neg_denom: Rational =
            serde_json::from_str(r#"{"numerator":1,"denominator":-2}"#).unwrap();
        assert_eq!(neg_denom, Rational::new(-1, 2).unwrap());
    }
}
