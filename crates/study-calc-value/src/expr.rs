//! The expression tree: what a typed line parses to, and what a symbolic answer
//! is. It lives here, in the leaf crate, so a value can hold one.
//!
//! It is shared by the parser (which builds it), the evaluator (which returns it
//! for exact answers the device keeps symbolic) and the display (which prints it
//! back unambiguously).

use std::fmt;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, ToPrimitive, Zero};

/// A binary operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    /// `+`
    Add,
    /// `-`
    Sub,
    /// `*`, written: the keypad's `×`, which the device prints as a sign.
    Mul,
    /// A product written by juxtaposition: `2x`, `3√2`, `(1+2)(3+4)`. It multiplies
    /// like [`BinOp::Mul`] and prints with no sign, which is what the device shows.
    Implicit,
    /// `/`
    Div,
    /// `^`, right-associative.
    Pow,
}

impl BinOp {
    /// The character the display prints for this operator.
    #[must_use]
    pub fn symbol(self) -> char {
        match self {
            BinOp::Add => '+',
            BinOp::Sub => '-',
            BinOp::Mul => '*',
            // A product written side by side has no sign on the screen, and this text
            // keeps a sign so that it reads back as the same tree.
            BinOp::Implicit => '*',
            BinOp::Div => '/',
            BinOp::Pow => '^',
        }
    }

    /// Printing precedence: how tightly the operator binds.
    fn precedence(self) -> u8 {
        match self {
            BinOp::Add | BinOp::Sub => 1,
            BinOp::Mul | BinOp::Implicit | BinOp::Div => 2,
            BinOp::Pow => 3,
        }
    }
}

/// A number as it was typed. A decimal literal is not a fraction: the device
/// keeps `1.5` as a decimal in Auto mode and only reads it exactly in Exact mode.
#[derive(Clone, Debug, PartialEq)]
pub enum Literal {
    /// Digits with no point: exact in every mode.
    Integer(BigInt),
    /// A decimal literal, kept as typed (`1.5`, `1.5e-2`).
    Decimal(String),
}

impl Literal {
    /// An exact integer literal.
    #[must_use]
    pub fn integer(value: i64) -> Self {
        Literal::Integer(BigInt::from(value))
    }

    /// The value this literal has in Exact (`exact`) or Auto / Approximate mode.
    ///
    /// Measured on the device: `1.5` is `3/2` in Exact mode and a decimal `1.5`
    /// in Auto, where `1.5-3/2` then prints `0.`.
    #[must_use]
    pub fn as_number(&self, exact: bool) -> crate::Number {
        match self {
            Literal::Integer(digits) => {
                crate::Number::rational(BigRational::from_integer(digits.clone()))
            }
            Literal::Decimal(text) if exact => crate::Number::rational(decimal_to_rational(text)),
            Literal::Decimal(text) => {
                crate::Number::approx(text.parse::<f64>().unwrap_or(f64::NAN))
            }
        }
    }
}

/// `1.5` is `3/2`, `1.5e-2` is `3/200`: the decimal read exactly.
fn decimal_to_rational(text: &str) -> BigRational {
    let (mantissa, exponent) = match text.find(['e', 'E']) {
        Some(position) => (
            &text[..position],
            text[position + 1..].parse::<i32>().unwrap_or(0),
        ),
        None => (text, 0),
    };
    let (whole, fraction) = match mantissa.split_once('.') {
        Some((whole, fraction)) => (whole, fraction),
        None => (mantissa, ""),
    };
    let digits: String = format!("{whole}{fraction}");
    let numerator = digits.parse::<BigInt>().unwrap_or_else(|_| BigInt::from(0));
    let scale = fraction.len() as i32 - exponent;
    let ten = BigRational::from_integer(BigInt::from(10));
    let mut value = BigRational::from_integer(numerator);
    if scale > 0 {
        value /= ten.pow(scale);
    } else if scale < 0 {
        value *= ten.pow(-scale);
    }
    value
}

impl fmt::Display for Literal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Literal::Integer(digits) => f.write_str(&digits.to_string()),
            Literal::Decimal(text) => f.write_str(text),
        }
    }
}

/// An expression as typed, or an exact answer the device keeps symbolic.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    /// A number literal.
    Literal(Literal),
    /// A leading minus.
    Neg(Box<Expr>),
    /// `left op right`.
    Bin(BinOp, Box<Expr>, Box<Expr>),
    /// `name(args)`.
    Call(String, Vec<Expr>),
    /// A bare name: a constant, or a variable.
    Name(String),
    /// A list, as the device writes it: `{1, 2, 3}`.
    List(Vec<Expr>),
    /// A matrix, as the device writes it: `[1, 2; 3, 4]`.
    Matrix(Vec<Vec<Expr>>),
}

impl Expr {
    /// A whole number, without going through a literal's text.
    #[must_use]
    pub fn integer(value: i64) -> Self {
        Expr::Literal(Literal::integer(value))
    }

    /// The coefficient `q` when the expression is `q·π`, else `None`.
    ///
    /// Only the shapes a typed entry produces are handled: `π`, `-π`, `q·π`, `π/q`,
    /// and the rational literal on either side of a product.
    #[must_use]
    pub fn pi_multiple(&self) -> Option<crate::BigRational> {
        use crate::BigRational;
        match self {
            Expr::Name(name) if name == "pi" => {
                Some(BigRational::from_integer(crate::BigInt::from(1)))
            }
            Expr::Neg(inner) => inner.pi_multiple().map(|q| -q),
            Expr::Bin(op, left, right) => match op {
                BinOp::Mul | BinOp::Implicit => {
                    if let (Some(q), Some(r)) = (left.pi_multiple(), right.as_rational()) {
                        return Some(q * r);
                    }
                    match (right.pi_multiple(), left.as_rational()) {
                        (Some(q), Some(r)) => Some(q * r),
                        _ => None,
                    }
                }
                BinOp::Div => match (left.pi_multiple(), right.as_rational()) {
                    (Some(q), Some(r)) if !r.is_zero() => Some(q / r),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        }
    }

    /// The value when the expression is an exact rational, else `None`.
    #[must_use]
    pub fn as_rational(&self) -> Option<crate::BigRational> {
        match self {
            Expr::Literal(literal) => match literal.as_number(true) {
                crate::Number::Exact(rational) => Some(rational),
                _ => None,
            },
            Expr::Neg(inner) => inner.as_rational().map(|value| -value),
            Expr::Bin(op, left, right) => {
                let (left, right) = (left.as_rational()?, right.as_rational()?);
                match op {
                    BinOp::Add => Some(left + right),
                    BinOp::Sub => Some(left - right),
                    BinOp::Mul | BinOp::Implicit => Some(left * right),
                    BinOp::Div if !right.is_zero() => Some(left / right),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// An exact rational, as a division of integer literals when it is not whole.
    #[must_use]
    pub fn rational(value: &BigRational) -> Self {
        if value.is_integer() {
            return Expr::Literal(Literal::Integer(value.numer().clone()));
        }
        Expr::Bin(
            BinOp::Div,
            Box::new(Expr::Literal(Literal::Integer(value.numer().clone()))),
            Box::new(Expr::Literal(Literal::Integer(value.denom().clone()))),
        )
    }

    /// `π`, which the device prints as a name rather than a number.
    #[must_use]
    pub fn pi() -> Self {
        Expr::Name("pi".to_string())
    }

    /// `√inner`.
    #[must_use]
    pub fn square_root(inner: Expr) -> Self {
        Expr::Call("sqrt".to_string(), vec![inner])
    }

    /// `degree√inner`, kept symbolic: `2^(1/3)` is `∛2` on our side (Q3).
    #[must_use]
    pub fn nth_root(degree: i64, inner: Expr) -> Self {
        Expr::Call("nthRoot".to_string(), vec![Expr::integer(degree), inner])
    }

    /// Whether this is the literal `1`.
    #[must_use]
    pub fn is_one(&self) -> bool {
        matches!(self, Expr::Literal(Literal::Integer(digits)) if digits.is_one())
    }

    /// Whether this is the literal `0`.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        matches!(self, Expr::Literal(Literal::Integer(digits)) if digits.is_zero())
    }
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_expr(self, f, 0)
    }
}

/// The inside of a radical, parenthesised when it needs it: `√(2 + 3)`.
fn write_radicand(inner: &Expr, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let needs_parens = matches!(inner, Expr::Bin(..) | Expr::Neg(_));
    if needs_parens {
        f.write_str("(")?;
    }
    write_expr(inner, f, 0)?;
    if needs_parens {
        f.write_str(")")?;
    }
    Ok(())
}

/// A root's degree as the device writes it in the radical's notch: `ⁿ√`.
fn superscript_digits(value: &BigInt) -> String {
    value
        .to_string()
        .chars()
        .map(|digit| match digit {
            '0' => '⁰',
            '1' => '¹',
            '2' => '²',
            '3' => '³',
            '4' => '⁴',
            '5' => '⁵',
            '6' => '⁶',
            '7' => '⁷',
            '8' => '⁸',
            '9' => '⁹',
            other => other,
        })
        .collect()
}

/// A root's degree as the device writes it: `√` for 2, `∛` and `∜`, then `ⁿ√`.
///
/// Shared by the printer and the lexer, so what we print is what we can read back.
#[must_use]
pub fn radical_glyph(degree: i64) -> String {
    match degree {
        2 => "√".to_string(),
        3 => "∛".to_string(),
        4 => "∜".to_string(),
        other => format!("{}√", superscript_digits(&BigInt::from(other))),
    }
}

/// Past this radicand, factoring out squares costs more than it is worth and the
/// radical is left whole.
const SQUAREFREE_LIMIT: i64 = 1_000_000_000_000;

/// `√(a/b)` in the normal form Q2 fixed: `(s/b)·√m`, where `ab = s²·m` and `m`
/// is squarefree and greater than one.
///
/// `None` when the root is rational (`m = 1`, which the caller has already
/// answered exactly) or when the radicand is too large to factor.
#[must_use]
pub fn radical_of(value: &BigRational) -> Option<Expr> {
    let (coefficient, radicand) = radical_parts(value)?;
    let root = Expr::nth_root(2, Expr::integer(radicand));
    let reduced = reduce(coefficient)?;
    let (numerator, denominator) = reduced;
    let scaled = if numerator == 1 {
        root
    } else {
        Expr::Bin(
            BinOp::Mul,
            Box::new(Expr::integer(numerator)),
            Box::new(root),
        )
    };
    Some(if denominator == 1 {
        scaled
    } else {
        Expr::Bin(
            BinOp::Div,
            Box::new(scaled),
            Box::new(Expr::integer(denominator)),
        )
    })
}

/// The parts of a radical, for callers that build their own tree: `√(5/3)` is
/// `(1/3)·√15`, so the coefficient is `1/3` and the radicand `15`.
#[must_use]
pub fn radical_parts(value: &BigRational) -> Option<(BigRational, i64)> {
    // Step 1: bring the denominator out of the root. `√(a/b) = √(ab)/b`.
    let product = value.numer() * value.denom();
    let product = product.to_i64()?;
    if product.abs() > SQUAREFREE_LIMIT {
        // shortcut: no factorisation past this size, so a huge radicand keeps
        // its denominator inside the root; upgrade if such inputs ever matter.
        return None;
    }
    // Step 2: `ab = s²·m`.
    let (square, radicand) = split_square(product);
    if radicand == 1 {
        return None;
    }
    let divisor = value.denom().to_i64()?;
    // Step 3: `(s/b)·√m`.
    Some((
        BigRational::new(BigInt::from(square), BigInt::from(divisor)),
        radicand,
    ))
}

/// A rational as a whole-number numerator and denominator, with the common
/// factor taken out.
fn reduce(value: BigRational) -> Option<(i64, i64)> {
    let common = gcd(value.numer().to_i64()?, value.denom().to_i64()?);
    Some((
        value.numer().to_i64()? / common,
        value.denom().to_i64()? / common,
    ))
}

fn gcd(left: i64, right: i64) -> i64 {
    let (mut a, mut b) = (left.abs(), right.abs());
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }
    a.max(1)
}

/// `value = s²·m` with `m` squarefree: `24` is `2²·6`.
fn split_square(value: i64) -> (i64, i64) {
    let (mut square, mut rest) = (1, value.abs());
    let mut divisor = 2;
    while divisor * divisor <= rest {
        while rest % (divisor * divisor) == 0 {
            square *= divisor;
            rest /= divisor * divisor;
        }
        divisor += 1;
    }
    (square, rest)
}

/// Whether this is a bare radical, which prints without a separator: `2√2`.
fn is_radical(expression: &Expr) -> bool {
    matches!(expression, Expr::Call(name, _) if name == "nthRoot" || name == "sqrt")
}

/// Whether this is a whole-number literal, the coefficient of a radical.
fn is_whole_literal(expression: &Expr) -> bool {
    matches!(expression, Expr::Literal(Literal::Integer(_)))
}

fn write_expr(expression: &Expr, f: &mut fmt::Formatter<'_>, minimum: u8) -> fmt::Result {
    let level = match expression {
        Expr::Bin(op, ..) => op.precedence(),
        Expr::Neg(_) => 3,
        _ => 0,
    };
    let parenthesised = level != 0 && level < minimum;
    if parenthesised {
        f.write_str("(")?;
    }

    match expression {
        Expr::Bin(op, left, right) => {
            write_expr(left, f, if *op == BinOp::Pow { level + 1 } else { level })?;
            // `2√2`, not `2 * √2`: the coefficient of a radical sits beside it. A
            // juxtaposed product prints its sign here even though the display has
            // none: this text has to read back as the same tree, and `2x` next to a
            // name or `1001e-4` would not. The screen is `mathbox`'s job.
            let juxtaposed = matches!(op, BinOp::Mul | BinOp::Implicit)
                && is_whole_literal(left)
                && is_radical(right);
            if !juxtaposed {
                write!(f, " {} ", op.symbol())?;
            }
            write_expr(right, f, if *op == BinOp::Pow { level } else { level + 1 })?;
        }
        Expr::Neg(inner) => {
            f.write_str("-")?;
            write_expr(inner, f, 3)?;
        }
        Expr::Literal(literal) => f.write_str(&literal.to_string())?,
        // The device shows these two as `π` and `√x`, so we print them that way.
        Expr::Name(name) if name == "pi" => f.write_str("π")?,
        Expr::Call(name, args) if name == "sqrt" && args.len() == 1 => {
            f.write_str("√")?;
            write_radicand(&args[0], f)?;
        }
        // Q3: the keypad's radical glyph, `∛` / `∜` / `ⁿ√`.
        Expr::Call(name, args) if name == "nthRoot" && args.len() == 2 => {
            match &args[0] {
                Expr::Literal(Literal::Integer(degree)) => {
                    f.write_str(&radical_glyph(degree.to_i64().unwrap_or(2)))?;
                }
                // Not produced by us; a degree is always a whole number here.
                _ => f.write_str("√")?,
            }
            write_radicand(&args[1], f)?;
        }
        Expr::Call(name, args) => {
            write!(f, "{name}(")?;
            for (index, arg) in args.iter().enumerate() {
                if index > 0 {
                    f.write_str(", ")?;
                }
                write_expr(arg, f, 0)?;
            }
            f.write_str(")")?;
        }
        Expr::Name(name) => f.write_str(name)?,
        Expr::List(items) => {
            f.write_str("{")?;
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    f.write_str(", ")?;
                }
                write_expr(item, f, 0)?;
            }
            f.write_str("}")?;
        }
        Expr::Matrix(rows) => {
            f.write_str("[")?;
            for (index, row) in rows.iter().enumerate() {
                if index > 0 {
                    f.write_str("; ")?;
                }
                for (position, cell) in row.iter().enumerate() {
                    if position > 0 {
                        f.write_str(", ")?;
                    }
                    write_expr(cell, f, 0)?;
                }
            }
            f.write_str("]")?;
        }
    }

    if parenthesised {
        f.write_str(")")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn printing_keeps_the_grouping_that_parsing_gives_it() {
        let sum = Expr::Bin(
            BinOp::Add,
            Box::new(Expr::integer(3)),
            Box::new(Expr::integer(4)),
        );
        let product = Expr::Bin(BinOp::Mul, Box::new(Expr::integer(2)), Box::new(sum));
        assert_eq!(product.to_string(), "2 * (3 + 4)");
    }

    #[test]
    fn power_and_minus_keep_the_device_reading() {
        let power = Expr::Bin(
            BinOp::Pow,
            Box::new(Expr::integer(2)),
            Box::new(Expr::integer(2)),
        );
        assert_eq!(Expr::Neg(Box::new(power)).to_string(), "-2 ^ 2");
    }

    #[test]
    fn symbols_print_as_the_device_prints_them() {
        assert_eq!(Expr::pi().to_string(), "π");
        assert_eq!(Expr::square_root(Expr::integer(2)).to_string(), "√2");
        assert_eq!(
            Expr::Bin(
                BinOp::Div,
                Box::new(Expr::square_root(Expr::integer(2))),
                Box::new(Expr::integer(2)),
            )
            .to_string(),
            "√2 / 2"
        );
    }

    #[test]
    fn a_list_prints_with_braces_as_the_device_writes_it() {
        let list = Expr::List(vec![Expr::integer(-2), Expr::integer(2)]);
        assert_eq!(list.to_string(), "{-2, 2}");
    }

    #[test]
    fn a_fraction_of_integers_prints_as_itself() {
        let half = BigRational::new(BigInt::from(1), BigInt::from(2));
        assert_eq!(Expr::rational(&half).to_string(), "1 / 2");
        let whole = BigRational::new(BigInt::from(4), BigInt::from(2));
        assert_eq!(Expr::rational(&whole).to_string(), "2");
    }
}
