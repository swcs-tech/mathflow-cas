//! Eigen-data of a 2×2 matrix, in the form Q1 decided: exact eigenvalues as
//! radicals, and unnormalised eigenvectors rather than unit ones.
//!
//! The device answers decimals and unit-norm columns; that is measured, and it is
//! *not* what this module produces, by decision (`decision.md`, Q1 = B). Both
//! sub-decisions are now decided: a vector's sign is fixed by the first non-zero
//! component being positive, and a defective matrix is an error rather than the
//! device's duplicate column with `1.E-15` of noise.

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};
use study_calc_parse::BinOp;
use study_calc_value::{radical_parts, Expr, Literal, Matrix, Number, NumberMode, Settings};

use crate::EvalError;

/// `p + q√m`, the only shape a 2×2 characteristic polynomial produces.
#[derive(Clone)]
struct Surd {
    /// The rational part.
    rational: BigRational,
    /// The coefficient of the radical; zero when the value is plainly rational.
    radical: BigRational,
    /// The squarefree radicand; one when there is no radical.
    radicand: i64,
}

impl Surd {
    fn rational(value: BigRational) -> Self {
        Surd {
            rational: value,
            radical: BigRational::zero(),
            radicand: 1,
        }
    }

    fn integer(value: i64) -> Self {
        Surd::rational(BigRational::from_integer(BigInt::from(value)))
    }

    fn radical(coefficient: BigRational, radicand: i64) -> Self {
        Surd {
            rational: BigRational::zero(),
            radical: coefficient,
            radicand,
        }
    }

    fn is_zero(&self) -> bool {
        // A surd with a nonzero radical over a squarefree radicand is irrational,
        // so it can never cancel its rational part.
        self.radical.is_zero() && self.rational.is_zero()
    }

    /// The sign, exactly: when the parts disagree the larger square decides, and
    /// `p² = q²m` cannot happen while `m` is squarefree.
    fn sign(&self) -> i32 {
        if self.radical.is_zero() {
            return if self.rational.is_positive() {
                1
            } else if self.rational.is_negative() {
                -1
            } else {
                0
            };
        }
        if self.rational.is_zero() {
            return if self.radical.is_negative() { -1 } else { 1 };
        }
        if self.rational.is_positive() == self.radical.is_positive() {
            return if self.rational.is_positive() { 1 } else { -1 };
        }
        let squares = &self.rational * &self.rational;
        let scaled =
            &self.radical * &self.radical * BigRational::from_integer(BigInt::from(self.radicand));
        if squares > scaled {
            if self.rational.is_positive() {
                1
            } else {
                -1
            }
        } else if self.radical.is_positive() {
            1
        } else {
            -1
        }
    }

    fn scale(self: &Surd, factor: &BigRational) -> Self {
        if self.is_zero() {
            return Surd::rational(BigRational::zero());
        }
        Surd {
            rational: &self.rational * factor,
            radical: &self.radical * factor,
            radicand: self.radicand,
        }
    }

    fn negate(&self) -> Self {
        self.scale(&BigRational::from_integer(BigInt::from(-1)))
    }

    fn add(&self, other: &Surd) -> Self {
        // A rational added to a surd keeps the surd's radicand; two rationals keep
        // the empty one.
        if self.radical.is_zero() {
            return Surd {
                rational: &self.rational + &other.rational,
                radical: other.radical.clone(),
                radicand: other.radicand,
            };
        }
        if other.radical.is_zero() {
            return Surd {
                rational: &self.rational + &other.rational,
                radical: self.radical.clone(),
                radicand: self.radicand,
            };
        }
        debug_assert_eq!(self.radicand, other.radicand);
        Surd {
            rational: &self.rational + &other.rational,
            radical: &self.radical + &other.radical,
            radicand: self.radicand,
        }
    }

    fn sub(&self, other: &Surd) -> Self {
        self.add(&other.negate())
    }

    /// The value as the device's answer: an exact rational, a radical, or a
    /// decimal when the mode asks for one.
    fn to_number(&self, settings: &Settings) -> Number {
        if self.radical.is_zero() {
            return Number::rational(self.rational.clone());
        }
        if matches!(settings.mode, NumberMode::Approximate) {
            let rational = self.rational.to_f64().unwrap_or(f64::NAN);
            let radical = self.radical.to_f64().unwrap_or(f64::NAN);
            return Number::approx(rational + radical * (self.radicand as f64).sqrt());
        }
        Number::symbolic(self.to_expr())
    }

    /// `(P ± Q√m)/L`, with the common denominator taken out: `(5 − √33)/2`.
    fn to_expr(&self) -> Expr {
        let divisor = self
            .rational
            .denom()
            .lcm(self.radical.denom())
            .to_i64()
            .unwrap_or(1);
        let scale = BigRational::from_integer(BigInt::from(divisor));
        let rational = (self.rational.clone() * &scale).to_integer();
        let radical = (self.radical.clone() * &scale).to_integer();
        let magnitude = radical.abs();
        let root = Expr::nth_root(2, Expr::integer(self.radicand));
        let term = if magnitude.is_one() {
            root
        } else {
            Expr::Bin(
                BinOp::Mul,
                Box::new(Expr::Literal(Literal::Integer(magnitude))),
                Box::new(root),
            )
        };
        let numerator = if rational.is_zero() {
            if radical.is_negative() {
                Expr::Neg(Box::new(term))
            } else {
                term
            }
        } else {
            let partial = Expr::Literal(Literal::Integer(rational));
            let operation = if radical.is_negative() {
                BinOp::Sub
            } else {
                BinOp::Add
            };
            Expr::Bin(operation, Box::new(partial), Box::new(term))
        };
        if divisor == 1 {
            numerator
        } else {
            Expr::Bin(
                BinOp::Div,
                Box::new(numerator),
                Box::new(Expr::integer(divisor)),
            )
        }
    }
}

/// `eigVl` / `eigVc` of a 2×2 matrix with whole-number entries.
///
/// `Ok(None)` means "not mine": a larger matrix, a non-integer entry, or a
/// discriminant too large to factor exactly. The caller then hands the question
/// to the algebra system, which is what the device does numerically anyway.
pub(crate) fn native_eigen(
    expression: &Expr,
    settings: &Settings,
) -> Result<Option<Number>, EvalError> {
    let Expr::Call(name, args) = expression else {
        return Ok(None);
    };
    if !matches!(name.as_str(), "eigVl" | "eigVc") || args.len() != 1 {
        return Ok(None);
    }
    let Expr::Matrix(rows) = &args[0] else {
        return Ok(None);
    };
    if rows.len() != 2 || rows.iter().any(|row| row.len() != 2) {
        return Ok(None);
    }
    let mut entries = Vec::with_capacity(4);
    for row in rows {
        for cell in row {
            let Some(value) = whole_number(cell) else {
                return Ok(None);
            };
            entries.push(value);
        }
    }
    let (a, b, c, d) = (entries[0], entries[1], entries[2], entries[3]);
    let Some((lower, upper)) = spectrum(a, b, c, d)? else {
        return Ok(None);
    };
    match name.as_str() {
        "eigVl" => Ok(Some(Number::List(vec![
            lower.to_number(settings),
            upper.to_number(settings),
        ]))),
        _ => eigenvectors(a, b, c, d, &lower, &upper, settings).map(Some),
    }
}

/// `λ−` and `λ+`, ascending, as Q1 asks. `Ok(None)` when the discriminant is too
/// large to factor; a negative discriminant is the device's non-real answer.
fn spectrum(a: i64, b: i64, c: i64, d: i64) -> Result<Option<(Surd, Surd)>, EvalError> {
    let trace = BigRational::from_integer(BigInt::from(a + d));
    let determinant = BigRational::from_integer(BigInt::from(a * d - b * c));
    let discriminant = &trace * &trace - BigRational::from_integer(BigInt::from(4)) * determinant;
    if discriminant.is_negative() {
        // Measured: `eigVl([0,-1;1,0])` is `"Error: Non-real result"`.
        return Err(EvalError::NonReal);
    }
    let half = BigRational::new(BigInt::one(), BigInt::from(2));
    let centre = Surd::rational(&trace * &half);
    if discriminant.is_zero() {
        return Ok(Some((centre.clone(), centre)));
    }
    if let Some(root) = perfect_root(&discriminant) {
        return Ok(Some((
            Surd::rational((&trace - &root) * &half),
            Surd::rational((&trace + &root) * &half),
        )));
    }
    let Some((coefficient, radicand)) = radical_parts(&discriminant) else {
        return Ok(None);
    };
    let offset = Surd::radical(&coefficient * &half, radicand);
    Ok(Some((centre.sub(&offset), centre.add(&offset))))
}

/// `eigVc`: the vectors as columns, each scaled to the smallest whole numbers and
/// signed by the rule Q1 proposes.
fn eigenvectors(
    a: i64,
    b: i64,
    c: i64,
    d: i64,
    lower: &Surd,
    upper: &Surd,
    settings: &Settings,
) -> Result<Number, EvalError> {
    let discriminant = (a + d) * (a + d) - 4 * (a * d - b * c);
    // Decided (Q1): the device answers duplicate columns plus `1.E-15` of noise,
    // which is not an answer, so a defective matrix is refused instead.
    if discriminant == 0 && (b != 0 || c != 0) {
        return Err(EvalError::NotDiagonalisable);
    }
    let (first, second) = if b == 0 && c == 0 {
        // Diagonal: the axes are the eigenvectors, whatever the values are.
        (
            (Surd::integer(1), Surd::integer(0)),
            (Surd::integer(0), Surd::integer(1)),
        )
    } else {
        (
            eigenvector(a, b, c, d, lower),
            eigenvector(a, b, c, d, upper),
        )
    };
    let rows = vec![
        vec![first.0.to_number(settings), second.0.to_number(settings)],
        vec![first.1.to_number(settings), second.1.to_number(settings)],
    ];
    Matrix::new(rows)
        .map(|matrix| Number::Matrix(Box::new(matrix)))
        .map_err(EvalError::Math)
}

/// One eigenvector for `lambda`, as `(x, y)`.
///
/// The off-diagonal entry gives it directly: `(A − λI)v = 0` is satisfied by
/// `2·(b, λ − a)`, which has whole coefficients. What is left is the sign rule.
fn eigenvector(a: i64, b: i64, c: i64, d: i64, lambda: &Surd) -> (Surd, Surd) {
    let whole = |value: i64| Surd::rational(BigRational::from_integer(BigInt::from(value)));
    let two = BigRational::from_integer(BigInt::from(2));
    let taken = if b != 0 {
        // `v = (b, λ − a)`, doubled so the halved radical coefficient is whole.
        let offset = lambda.sub(&whole(a));
        (Surd::integer(2 * b), offset.scale(&two))
    } else {
        // `v = (λ − d, c)`, doubled the same way.
        let offset = lambda.sub(&whole(d));
        (offset.scale(&two), Surd::integer(2 * c))
    };
    // Decided (Q1): the smallest positive rational scaling that clears the
    // denominators, then the first non-zero component positive.
    let divided = divide_by_shared_factor(&taken);
    if first_sign(&divided) < 0 {
        return (divided.0.negate(), divided.1.negate());
    }
    divided
}

/// The sign of the first component that is not zero, the one the rule turns positive.
fn first_sign(vector: &(Surd, Surd)) -> i32 {
    let first = vector.0.sign();
    if first != 0 {
        first
    } else {
        vector.1.sign()
    }
}

fn divide_by_shared_factor(vector: &(Surd, Surd)) -> (Surd, Surd) {
    let factor = shared_factor(vector);
    if factor <= 1 {
        return (vector.0.clone(), vector.1.clone());
    }
    let factor = BigRational::from_integer(BigInt::from(factor));
    (
        vector.0.scale(&factor.recip()),
        vector.1.scale(&factor.recip()),
    )
}

fn shared_factor(vector: &(Surd, Surd)) -> i64 {
    let parts = [
        &vector.0.rational,
        &vector.0.radical,
        &vector.1.rational,
        &vector.1.radical,
    ];
    if parts.iter().any(|part| !part.is_integer()) {
        return 1;
    }
    parts
        .iter()
        .map(|part| part.numer().to_i64().unwrap_or(1))
        .fold(0, |shared, value| shared.gcd(&value))
        .abs()
}

/// A whole number written as itself, or with `-` in front of one.
fn whole_number(expression: &Expr) -> Option<i64> {
    match expression {
        Expr::Literal(Literal::Integer(value)) => value.to_i64(),
        Expr::Neg(inner) => Some(-whole_number(inner)?),
        _ => None,
    }
}

/// The exact root of a rational, when it has one.
fn perfect_root(value: &BigRational) -> Option<BigRational> {
    if value.is_negative() {
        return None;
    }
    let numerator = value.numer().sqrt();
    let denominator = value.denom().sqrt();
    (&numerator * &numerator == *value.numer() && &denominator * &denominator == *value.denom())
        .then(|| BigRational::new(numerator, denominator))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(expression: &str, settings: &Settings) -> String {
        let parsed = study_calc_parse::parse(expression).expect("parses");
        let value = native_eigen(&parsed, settings)
            .expect("evaluates")
            .unwrap_or_else(|| panic!("{expression} should be native"));
        study_calc_value::format(&value, settings)
    }

    #[test]
    fn eigenvalues_are_radicals_in_ascending_order() {
        let settings = Settings::default();
        // The memo's reference case, exactly as Q1 decided it.
        assert_eq!(
            shown("eigVl([1,2;3,4])", &settings),
            "{(5 - √33) / 2, (5 + √33) / 2}"
        );
        // A perfect discriminant stays rational, and still ascending.
        assert_eq!(shown("eigVl([1,1;0,2])", &settings), "{1, 2}");
        assert_eq!(shown("eigVl([2,0;0,3])", &settings), "{2, 3}");
    }

    #[test]
    fn eigenvectors_are_unnormalised_and_signed_by_the_rule() {
        let settings = Settings::default();
        assert_eq!(
            shown("eigVc([1,2;3,4])", &settings),
            "[4, 4; 3 - √33, 3 + √33]"
        );
        // Integer vectors are not normalised: `(1, 1)`, not `(0.707, 0.707)`.
        assert_eq!(shown("eigVc([1,1;0,2])", &settings), "[1, 1; 0, 1]");
        assert_eq!(shown("eigVc([2,0;0,3])", &settings), "[1, 0; 0, 1]");
    }

    #[test]
    fn anything_else_falls_through_to_the_algebra_system() {
        let settings = Settings::default();
        for input in [
            "eigVl([1,2,3;4,5,6;7,8,9])",
            "eigVl([1,2;3.5,4])",
            "eigVl(identity(2))",
        ] {
            let parsed = study_calc_parse::parse(input).expect("parses");
            assert_eq!(native_eigen(&parsed, &settings), Ok(None), "{input}");
        }
    }

    #[test]
    fn a_complex_spectrum_and_a_defective_one_are_errors() {
        let settings = Settings::default();
        let complex = study_calc_parse::parse("eigVl([0,-1;1,0])").expect("parses");
        assert_eq!(native_eigen(&complex, &settings), Err(EvalError::NonReal));
        // Decided (Q1): a defective matrix is refused, and its values are still fine.
        let defective = study_calc_parse::parse("eigVc([1,1;0,1])").expect("parses");
        assert_eq!(
            native_eigen(&defective, &settings),
            Err(EvalError::NotDiagonalisable)
        );
        // Its values are still fine: a list does not need a basis.
        assert_eq!(shown("eigVl([1,1;0,1])", &settings), "{1, 1}");
    }
}
