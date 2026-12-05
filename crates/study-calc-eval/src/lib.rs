//! Evaluation: an expression in, a value out, under the document's settings.
//!
//! The rules that matter here are the device's: exact input stays exact until
//! something in the expression cannot be exact (a transcendental function, a
//! root that does not come out even), and angles follow the document's unit.
//!
//! ```
//! use study_calc_eval::evaluate_str;
//! use study_calc_value::{format, Settings};
//!
//! let value = evaluate_str("sin(30)", &Settings::degrees()).expect("evaluates");
//! assert_eq!(format(&value, &Settings::degrees()), "1/2");
//! ```

#![deny(missing_docs)]

use std::fmt;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};
use study_calc_cas::{Answer, Cas, Command, Request};
use study_calc_parse::{parse, BinOp, Expr};
use study_calc_value::{
    radical_of, AngleUnit, ComplexFormat, FloatMode, MathError, Number, NumberMode, Settings,
    SIGNIFICANT_DIGITS,
};

mod eigen;
mod variables;

pub use variables::Variables;

/// Why an expression has no value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EvalError {
    /// A mathematical impossibility: a zero divisor, a root of a negative.
    Math(MathError),
    /// A name that is not a constant (variables arrive with the store).
    UnknownName(String),
    /// A function the calculator does not have.
    UnknownFunction(String),
    /// A function called with the wrong number of arguments.
    BadArity {
        /// The function's name.
        name: String,
        /// How many arguments it takes.
        expected: usize,
        /// How many were given.
        got: usize,
    },
    /// The input is not valid entry syntax.
    Syntax(String),
    /// The result is past what the calculator can show.
    Overflow,
    /// The device's `"Error: Non-real result"`, e.g. `sqrt(-1)` in Real format.
    NonReal,
    /// A list has no value yet: the list type arrives with P2.
    ListNotSupported,
    /// A function was given a value of the wrong kind (a non-integer factorial).
    NotAWholeNumber(String),
    /// A list function was given something that is not a list.
    NotAList(String),
    /// A list-taking finance function was given a scalar. Measured: the device
    /// answers `"Error: Argument must be a list"` — a string, not a bare word like
    /// `undef`.
    ArgumentMustBeList,
    /// A rate solver whose function never changes sign, so it has no root.
    /// Measured: `tvmI(360,200000,0,0,12,12)` answers `"Error: No sign change."`
    NoSignChange,
    /// A unit symbol the calculator does not know.
    UnknownUnit(String),
    /// A matrix function was given something that is not a matrix.
    NotAMatrix(String),
    /// An argument outside the range the function accepts. Measured: the device
    /// answers `"Error: Domain error"`, which is **not** the `undef` it prints for
    /// `1/0`.
    DomainError,
    /// A command was typed without the argument it needs.
    LexicalError,
    /// The algebra system refused or failed.
    Cas(String),
    /// `eigVc` of a matrix that has no eigenbasis. Measured on the device: it
    /// answers duplicate columns plus `1.E-15` of noise instead.
    NotDiagonalisable,
    /// Two units whose dimensions do not match.
    IncompatibleUnits(String, String),
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EvalError::Math(MathError::DivisionByZero | MathError::Domain) => f.write_str("undef"),
            EvalError::UnknownName(name) => write!(f, "unknown name: {name}"),
            EvalError::UnknownFunction(name) => write!(f, "unknown function: {name}"),
            EvalError::BadArity {
                name,
                expected,
                got,
            } => {
                write!(f, "{name} takes {expected} argument(s), got {got}")
            }
            EvalError::Syntax(message) => write!(f, "{message}"),
            EvalError::Overflow => f.write_str("overflow"),
            EvalError::NonReal => f.write_str("\"Error: Non-real result\""),
            EvalError::ListNotSupported => f.write_str("lists are not supported yet"),
            EvalError::NotAWholeNumber(name) => {
                write!(f, "{name} needs whole numbers")
            }
            EvalError::NotAList(name) => write!(f, "{name} needs a list"),
            EvalError::ArgumentMustBeList => f.write_str("\"Error: Argument must be a list\""),
            EvalError::NoSignChange => f.write_str("\"Error: No sign change.\""),
            EvalError::UnknownUnit(name) => write!(f, "unknown unit: {name}"),
            EvalError::NotAMatrix(name) => write!(f, "{name} needs a matrix"),
            EvalError::DomainError => f.write_str("\"Error: Domain error\""),
            EvalError::LexicalError => f.write_str("that command needs an argument"),
            EvalError::Cas(message) => f.write_str(message),
            EvalError::NotDiagonalisable => f.write_str("\"Error: Matrix is not diagonalisable\""),
            EvalError::IncompatibleUnits(a, b) => {
                write!(f, "incompatible units: {a} and {b}")
            }
        }
    }
}

impl std::error::Error for EvalError {}

impl From<MathError> for EvalError {
    fn from(error: MathError) -> Self {
        EvalError::Math(error)
    }
}

/// Reads and evaluates `input` in one step.
pub fn evaluate_str(input: &str, settings: &Settings) -> Result<Number, EvalError> {
    let expression = parse(input).map_err(|error| EvalError::Syntax(error.to_string()))?;
    evaluate(&expression, settings)
}

/// Parses `input` and evaluates it, letting an algebra system answer the commands
/// it offers: `factor(x^2-1)`, `solve(x^2-4=0)` and the calculus signs.
pub fn evaluate_input(
    input: &str,
    settings: &Settings,
    system: &mut dyn Cas,
) -> Result<Number, EvalError> {
    let expression = parse(input).map_err(|error| EvalError::Syntax(error.to_string()))?;
    evaluate_with(&expression, settings, system)
}

/// [`evaluate_input`] with the document's variables in scope.
///
/// A command still goes to the algebra system whole; only the evaluator's own
/// answers see the store, so `factor(x^2-1)` stays the CAS's job while `x^2`
/// reads the value `x` holds.
pub fn evaluate_input_in(
    input: &str,
    settings: &Settings,
    system: &mut dyn Cas,
    scope: &Scope<'_>,
) -> Result<Number, EvalError> {
    let expression = parse(input).map_err(|error| EvalError::Syntax(error.to_string()))?;
    evaluate_with_scope(&expression, settings, system, scope)
}

/// Evaluates with an algebra system on hand, so `factor(x^2-1)` typed at the
/// entry line works like the device's menu command.
///
/// Only a command at the top of the expression goes to the CAS, which is how the
/// device works too; the CAS's own answer becomes a value or a symbol.
pub fn evaluate_with(
    expression: &Expr,
    settings: &Settings,
    system: &mut dyn Cas,
) -> Result<Number, EvalError> {
    evaluate_with_scope(expression, settings, system, &Scope::default())
}

/// [`evaluate_with`] with the document's variables in scope.
pub fn evaluate_with_scope(
    expression: &Expr,
    settings: &Settings,
    system: &mut dyn Cas,
    scope: &Scope<'_>,
) -> Result<Number, EvalError> {
    if let Expr::Call(name, args) = expression {
        // Q1: a 2x2 matrix is answered exactly here, before the algebra system
        // sees it, because the CAS returns radicals only sometimes and never in
        // the unnormalised form Q1 asks for.
        if let Some(answer) = eigen::native_eigen(expression, settings)? {
            return Ok(answer);
        }
        if let Some(command) = cas_command(name) {
            let text: Vec<String> = args.iter().map(ToString::to_string).collect();
            // `lim(f, x, a)` carries a point instead of bounds, and the optional
            // fourth argument is the side it approaches from: measured,
            // `lim(sin(x)/x, x, 0, -1)` prints `lim(x→0⁻)` and answers `1`.
            if command == Command::Limit {
                let input = text.first().cloned().unwrap_or_default();
                let variable = text.get(1).cloned().unwrap_or_else(|| "x".to_string());
                let point = text.get(2).cloned().unwrap_or_else(|| "0".to_string());
                let direction = text.get(3).cloned();
                let request = Request {
                    command,
                    input: &input,
                    variable: Some(variable.as_str()),
                    bounds: None,
                    point: Some(point.as_str()),
                    step: None,
                    direction: direction.as_deref(),
                };
                return match system.run(request) {
                    Ok(Answer::Value(value)) => Ok(value),
                    Ok(Answer::Symbolic(symbol)) => Ok(Number::Symbolic(Box::new(symbol))),
                    Err(error) => Err(EvalError::Cas(error.to_string())),
                };
            }
            let (input, variable, low, high, step) = match (command.takes_variable(), text.len()) {
                // `seq(f, k, low, high, step)`: measured, `seq(k^2,k,1,5,2)` → `{1, 9, 25}`.
                (true, 5) => (
                    text[0].clone(),
                    text[1].clone(),
                    Some(text[2].clone()),
                    Some(text[3].clone()),
                    Some(text[4].clone()),
                ),
                // A definite integral or a sum names its bounds.
                (true, 4) => (
                    text[0].clone(),
                    text[1].clone(),
                    Some(text[2].clone()),
                    Some(text[3].clone()),
                    None,
                ),
                (true, 2..=3) => (text[0].clone(), text[1].clone(), None, None, None),
                (true, _) => (
                    text.first().cloned().unwrap_or_default(),
                    "x".to_string(),
                    None,
                    None,
                    None,
                ),
                (false, _) => (
                    text.first().cloned().unwrap_or_default(),
                    String::new(),
                    None,
                    None,
                    None,
                ),
            };
            let bounds = match (low.as_deref(), high.as_deref()) {
                (Some(low), Some(high)) => Some((low, high)),
                _ => None,
            };
            let request = Request {
                command,
                input: &input,
                variable: if command.takes_variable() {
                    Some(variable.as_str())
                } else {
                    None
                },
                bounds,
                point: None,
                step: step.as_deref(),
                direction: None,
            };
            return match system.run(request) {
                Ok(Answer::Value(value)) => Ok(value),
                Ok(Answer::Symbolic(symbol)) => Ok(Number::Symbolic(Box::new(symbol))),
                Err(error) => Err(EvalError::Cas(error.to_string())),
            };
        }
    }
    evaluate_in(expression, settings, scope)
}

/// The command a typed name asks the CAS for, when it is one.
fn cas_command(name: &str) -> Option<Command> {
    // The device's calculus signs are their commands, whatever the evaluator has.
    match name {
        "∫" => return Some(Command::Integrate),
        "Σ" | "∑" => return Some(Command::Sum),
        "∏" | "Π" => return Some(Command::Product),
        _ => {}
    }
    // A bare name routes to the CAS only when the evaluator has no such function,
    // so `sum(list)` stays the list function and `factor(x)` goes to Giac.
    Command::ALL
        .iter()
        .copied()
        .find(|command| command.name() == name)
        .filter(|_| function(name).is_none())
}

/// The document's variables: a name and the value stored under it.
///
/// A borrowed slice rather than a map, so graphing can bind `x` once and sample a
/// curve without allocating. Names are matched exactly, and a binding shadows a
/// constant of the same name — which is what the device's `π := 3` does.
#[derive(Clone, Debug, Default)]
pub struct Scope<'a> {
    bindings: Vec<(&'a str, Number)>,
}

impl<'a> Scope<'a> {
    /// A scope with one name bound.
    #[must_use]
    pub fn of(name: &'a str, value: Number) -> Self {
        Scope {
            bindings: vec![(name, value)],
        }
    }

    /// The value stored under `name`, if any.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Number> {
        self.bindings
            .iter()
            .rev()
            .find(|(known, _)| *known == name)
            .map(|(_, value)| value)
    }

    /// Stores `value` under `name`, replacing an earlier binding of it.
    pub fn set(&mut self, name: &'a str, value: Number) {
        self.bindings.retain(|(known, _)| *known != name);
        self.bindings.push((name, value));
    }

    /// The names bound here, in the order they were first stored.
    #[must_use]
    pub fn names(&self) -> Vec<&'a str> {
        self.bindings.iter().map(|(name, _)| *name).collect()
    }
}

/// Evaluates a parsed expression with variable bindings in scope.
///
/// `evaluate_in(expr, settings, &Scope::of("x", Number::approx(0.5)))` answers the
/// value of the expression at `x = 0.5`, which is what sampling a graph needs.
pub fn evaluate_in(
    expression: &Expr,
    settings: &Settings,
    scope: &Scope<'_>,
) -> Result<Number, EvalError> {
    finish(evaluate_exact(expression, settings, scope)?, settings)
}

/// Evaluates a parsed expression under `settings`.
pub fn evaluate(expression: &Expr, settings: &Settings) -> Result<Number, EvalError> {
    evaluate_in(expression, settings, &Scope::default())
}

/// The finishing step both entry points share.
fn finish(value: Number, settings: &Settings) -> Result<Number, EvalError> {
    let value = match settings.mode {
        // A truth value has no decimal form, so Approximate leaves it alone:
        // `isPrime(2)` is `true` in every mode (the device is unmeasured here,
        // but `true.` has no meaning to fall back to).
        NumberMode::Approximate => match &value {
            Number::Symbolic(expression) if is_truth_value(expression) => value,
            _ => Number::approx(value.to_f64()),
        },
        NumberMode::Auto | NumberMode::Exact => value,
    };
    // Only a float can be infinite; an exact integer of 3 000 digits is fine.
    if matches!(&value, Number::Approx(number) if !number.is_finite()) {
        return Err(EvalError::Overflow);
    }
    Ok(value)
}

/// Whether this symbol is one of the two truth values, which never become decimals.
fn is_truth_value(expression: &Expr) -> bool {
    matches!(expression, Expr::Name(name) if name == "true" || name == "false")
}

fn evaluate_exact(
    expression: &Expr,
    settings: &Settings,
    scope: &Scope,
) -> Result<Number, EvalError> {
    match expression {
        Expr::Literal(literal) => Ok(literal.as_number(settings.mode.reads_decimals_exactly())),
        Expr::Neg(inner) => Ok(evaluate_exact(inner, settings, scope)?.neg()),
        Expr::Bin(op, left, right) => {
            let left = evaluate_exact(left, settings, scope)?;
            let right = evaluate_exact(right, settings, scope)?;
            match op {
                BinOp::Add | BinOp::Sub => {
                    if let (Some(a), Some(b)) = (left.as_quantity(), right.as_quantity()) {
                        if a.unit.dims != b.unit.dims {
                            return Err(EvalError::IncompatibleUnits(
                                a.unit.to_string(),
                                b.unit.to_string(),
                            ));
                        }
                    }
                    if *op == BinOp::Add {
                        Ok(left.add(&right))
                    } else {
                        Ok(left.sub(&right))
                    }
                }
                BinOp::Mul | BinOp::Implicit => Ok(left.mul(&right)),
                BinOp::Div => Ok(left.div(&right)?),
                BinOp::Pow => power(&left, &right, settings),
            }
        }
        Expr::Call(name, args) => {
            // The same exact 2x2 eigen-data, for callers with no algebra system.
            if let Some(answer) = eigen::native_eigen(expression, settings)? {
                return Ok(answer);
            }
            let values = args
                .iter()
                .map(|arg| evaluate_exact(arg, settings, scope))
                .collect::<Result<Vec<_>, _>>()?;
            call(name, &values, settings)
        }
        Expr::Name(name) => scope
            .get(name)
            .cloned()
            .map_or_else(|| constant(name, settings), Ok),
        Expr::List(items) => items
            .iter()
            .map(|item| evaluate_exact(item, settings, scope))
            .collect::<Result<Vec<_>, _>>()
            .map(Number::List),
        Expr::Matrix(rows) => {
            let mut evaluated = Vec::with_capacity(rows.len());
            for row in rows {
                evaluated.push(
                    row.iter()
                        .map(|cell| evaluate_exact(cell, settings, scope))
                        .collect::<Result<Vec<_>, _>>()?,
                );
            }
            study_calc_value::Matrix::new(evaluated)
                .map(|matrix| Number::Matrix(Box::new(matrix)))
                .map_err(EvalError::Math)
        }
    }
}

/// The largest exponent raised exactly; past it the answer is a float, and a
/// float that overflows is an error rather than a hanging process.
const MAX_EXACT_EXPONENT: i32 = 10_000;

/// `(-8)^(1/3)` is `-2` on the device: a negative base with an odd denominator
/// takes the real root, not a complex principal one. `(-8)^(1/2)` stays a domain
/// error, which is measured too.
fn odd_root_power(base: &BigRational, exponent: &BigRational) -> Option<Number> {
    if !base.is_negative() || exponent.denom() % 2 == BigInt::zero() {
        return None;
    }
    let magnitude = -base.clone();
    let exact = perfect_root(magnitude.numer(), exponent.denom().to_u32()?)
        .zip(perfect_root(magnitude.denom(), exponent.denom().to_u32()?));
    let power = exponent.numer().to_i32()?;
    if let Some((numerator, denominator)) = exact {
        let root = BigRational::new(-numerator, denominator);
        return Some(Number::rational(root.pow(power)));
    }
    // Not a perfect root: the real value, with the sign the numerator decides.
    let magnitude = magnitude.to_f64()?.powf(exponent.to_f64()?);
    let sign = if exponent.numer() % 2 == BigInt::zero() {
        1.0
    } else {
        -1.0
    };
    Some(Number::approx(sign * magnitude))
}

/// `8^(1/3)` is `2` on the device: a positive exact base raised to a fractional
/// power is exact whenever the base is a perfect `q`-th power.
fn perfect_root_power(base: &BigRational, exponent: &BigRational) -> Option<Number> {
    let degree = exponent.denom().to_u32()?;
    let numerator = perfect_root(base.numer(), degree)?;
    let denominator = perfect_root(base.denom(), degree)?;
    let power = exponent.numer().to_i32()?;
    Some(Number::rational(
        BigRational::new(numerator, denominator).pow(power),
    ))
}

/// The exact `degree`-th root of a whole number, when it has one.
fn perfect_root(value: &BigInt, degree: u32) -> Option<BigInt> {
    let root = num_integer::Roots::nth_root(value, degree);
    (&root.pow(degree) == value).then_some(root)
}

fn power(base: &Number, exponent: &Number, settings: &Settings) -> Result<Number, EvalError> {
    // `2^0.5` in Exact mode is `√2` on the device, not a float.
    if !matches!(settings.mode, NumberMode::Approximate) {
        if let Number::Exact(half) = exponent {
            if half == &BigRational::new(BigInt::from(1), BigInt::from(2)) && base.is_exact() {
                let root = square_root(base, settings)?;
                if matches!(root, Number::Symbolic(_)) {
                    return Ok(root);
                }
            }
        }
    }
    if let (Number::Exact(base_rational), Number::Exact(exponent_rational)) = (base, exponent) {
        if let Some(answered) = odd_root_power(base_rational, exponent_rational) {
            return Ok(answered);
        }
        // Q3: a fractional power of an exact base is exact for a perfect root and
        // symbolic otherwise -- `2^(1/3)` must not fall to a float.
        if !exponent_rational.is_integer()
            && !base_rational.is_negative()
            && !(base_rational.is_zero() && exponent_rational.is_negative())
        {
            if let Some(answered) = perfect_root_power(base_rational, exponent_rational) {
                return Ok(answered);
            }
            if !matches!(settings.mode, NumberMode::Approximate) {
                if let Some(degree) = exponent_rational.denom().to_i64() {
                    return Ok(Number::symbolic(Expr::nth_root(degree, base.to_expr())));
                }
            }
        }
    }
    if let Some(integer) = exponent.as_integer() {
        if let Some(exponent) = integer.to_i32() {
            if exponent.abs() > MAX_EXACT_EXPONENT {
                return float_power(base, f64::from(exponent));
            }
            return Ok(base.pow_integer(exponent)?);
        }
        // Too large to raise: fall through to floats.
    }
    float_power(base, exponent.to_f64())
}

/// `∛x` is `x^(1/3)`, so the exactness rules stay in one place: an exact
/// radicand gives an exact root when it is a perfect one, and a symbol otherwise.
fn nth_root(degree: &Number, value: &Number, settings: &Settings) -> Result<Number, EvalError> {
    let Number::Exact(degree) = degree else {
        return Err(EvalError::Math(MathError::Domain));
    };
    // A degree is the small whole number counted off the radical's notch.
    let Some(whole) = degree
        .is_integer()
        .then(|| degree.to_integer())
        .and_then(|d| d.to_u32())
    else {
        return Err(EvalError::Math(MathError::Domain));
    };
    if whole < 2 {
        return Err(EvalError::Math(MathError::Domain));
    }
    let exponent = Number::rational(BigRational::new(BigInt::one(), BigInt::from(whole)));
    power(value, &exponent, settings)
}

fn float_power(base: &Number, exponent: f64) -> Result<Number, EvalError> {
    let base = base.to_f64();
    if base == 0.0 && exponent < 0.0 {
        return Err(EvalError::Math(MathError::DivisionByZero));
    }
    if base < 0.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    let value = base.powf(exponent);
    if !value.is_finite() {
        return Err(EvalError::Overflow);
    }
    Ok(Number::approx(value))
}

/// A physical constant: its value in SI, and its dimensions.
fn physical(value: f64, dims: [i8; 7]) -> Result<Number, EvalError> {
    Ok(Number::Quantity(Box::new(study_calc_value::Quantity::new(
        Number::approx(value),
        study_calc_value::unit::Unit::new(dims, 1.0, None),
    ))))
}

fn constant(name: &str, settings: &Settings) -> Result<Number, EvalError> {
    match name {
        // Measured: Auto and Exact print `π`; only Approximate prints a decimal.
        "pi" => Ok(match settings.mode {
            NumberMode::Approximate => Number::approx(std::f64::consts::PI),
            NumberMode::Auto | NumberMode::Exact => Number::symbolic(Expr::pi()),
        }),
        // The `∞β°` key's own constant. Symbolic like `π`, so Auto and Exact print
        // the glyph the key carries rather than a decimal it does not have.
        "∞" => Ok(Number::symbolic(Expr::Name("∞".to_string()))),
        "e" => Ok(match settings.mode {
            NumberMode::Approximate => Number::approx(std::f64::consts::E),
            NumberMode::Auto | NumberMode::Exact => Number::symbolic(Expr::Name("e".to_string())),
        }),
        // Measured: with Real or Complex Format = Real, a non-real answer is an
        // error; with Rectangular it is `i`.
        // Measured on the device: `_c` prints `2.99792E8·_m/_s`, so a constant is
        // an approximate value carrying a unit, and its name starts with `_` like
        // any unit symbol -- which is why these arms come first.
        "_c" => physical(2.997_924_58e8, [1, -1, 0, 0, 0, 0, 0]),
        "_g" => physical(9.806_65, [1, -2, 0, 0, 0, 0, 0]),
        "_h" => physical(6.626_070_15e-34, [2, -1, 1, 0, 0, 0, 0]),
        "_G" => physical(6.674_3e-11, [3, -2, -1, 0, 0, 0, 0]),
        // `10_m` is ten times the metre: a unit is a value like any other.
        unit if unit.starts_with('_') => match study_calc_value::unit::unit(&unit[1..]) {
            Some(found) => Ok(Number::Quantity(Box::new(study_calc_value::Quantity::new(
                Number::integer(1),
                found,
            )))),
            None => Err(EvalError::UnknownUnit(unit.to_string())),
        },
        "i" => match settings.complex {
            ComplexFormat::Real => Err(EvalError::NonReal),
            ComplexFormat::Rectangular | ComplexFormat::Polar => {
                Ok(Number::Complex(Box::new(study_calc_value::Complex::i())))
            }
        },
        other => Err(EvalError::UnknownName(other.to_string())),
    }
}

/// How many arguments a function takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arity {
    /// Exactly this many.
    Fixed(usize),
    /// Between these two, inclusive.
    Range(usize, usize),
    /// This many or more.
    AtLeast(usize),
}

impl Arity {
    fn accepts(self, count: usize) -> bool {
        match self {
            Arity::Fixed(expected) => count == expected,
            Arity::Range(low, high) => (low..=high).contains(&count),
            Arity::AtLeast(low) => count >= low,
        }
    }

    /// The number the error message names: the expected one, or the lowest.
    fn expected(self) -> usize {
        match self {
            Arity::Fixed(expected) | Arity::Range(expected, _) | Arity::AtLeast(expected) => {
                expected
            }
        }
    }
}

/// One entry of the function library.
pub struct Function {
    /// The name the device uses.
    pub name: &'static str,
    /// How many arguments it takes.
    pub arity: Arity,
    /// What it computes under the document's settings.
    pub eval: fn(&[Number], &Settings) -> Result<Number, EvalError>,
}

/// The library, in the device's menu families.
pub const FUNCTIONS: &[Function] = &[
    // Trigonometry.
    Function {
        name: "sin",
        arity: Arity::Fixed(1),
        eval: |a, s| trig(Trig::Sin, &a[0], s),
    },
    Function {
        name: "cos",
        arity: Arity::Fixed(1),
        eval: |a, s| trig(Trig::Cos, &a[0], s),
    },
    Function {
        name: "tan",
        arity: Arity::Fixed(1),
        eval: |a, s| trig(Trig::Tan, &a[0], s),
    },
    Function {
        name: "arcsin",
        arity: Arity::Fixed(1),
        eval: |a, s| inverse_trig(InverseTrig::Asin, &a[0], s),
    },
    Function {
        name: "arccos",
        arity: Arity::Fixed(1),
        eval: |a, s| inverse_trig(InverseTrig::Acos, &a[0], s),
    },
    Function {
        name: "arctan",
        arity: Arity::Fixed(1),
        eval: |a, s| inverse_trig(InverseTrig::Atan, &a[0], s),
    },
    Function {
        name: "sinh",
        arity: Arity::Fixed(1),
        eval: |a, _| approximate(a[0].to_f64().sinh()),
    },
    Function {
        name: "cosh",
        arity: Arity::Fixed(1),
        eval: |a, _| approximate(a[0].to_f64().cosh()),
    },
    Function {
        name: "tanh",
        arity: Arity::Fixed(1),
        eval: |a, _| approximate(a[0].to_f64().tanh()),
    },
    // Powers, roots, logarithms.
    Function {
        name: "sqrt",
        arity: Arity::Fixed(1),
        eval: |a, s| square_root(&a[0], s),
    },
    // The glyphs `∛` `∜` `ⁿ√` parse to this call, and it accepts the same name
    // typed out. The function is ours, not the device's.
    Function {
        name: "nthRoot",
        arity: Arity::Fixed(2),
        eval: |a, s| nth_root(&a[0], &a[1], s),
    },
    Function {
        name: "exp",
        arity: Arity::Fixed(1),
        eval: |a, _| approximate(a[0].to_f64().exp()),
    },
    Function {
        name: "ln",
        arity: Arity::Fixed(1),
        eval: |a, _| logarithm(&a[0], std::f64::consts::E),
    },
    Function {
        name: "log",
        arity: Arity::Range(1, 2),
        eval: |a, _| {
            let base = if a.len() == 2 { a[1].to_f64() } else { 10.0 };
            logarithm(&a[0], base)
        },
    },
    // Rounding and signs.
    Function {
        name: "floor",
        arity: Arity::Fixed(1),
        eval: |a, _| integer_like(&a[0], floor_rational),
    },
    Function {
        name: "ceil",
        arity: Arity::Fixed(1),
        eval: |a, _| integer_like(&a[0], ceil_rational),
    },
    Function {
        name: "ceiling",
        arity: Arity::Fixed(1),
        eval: |a, _| integer_like(&a[0], ceil_rational),
    },
    Function {
        name: "round",
        arity: Arity::Range(1, 2),
        eval: rounded,
    },
    Function {
        name: "sign",
        arity: Arity::Fixed(1),
        eval: |a, _| {
            if a[0].is_zero() {
                Ok(Number::integer(0))
            } else if a[0].to_f64() < 0.0 {
                Ok(Number::integer(-1))
            } else {
                Ok(Number::integer(1))
            }
        },
    },
    // Number theory, exact where it can be.
    Function {
        name: "mod",
        arity: Arity::Fixed(2),
        eval: |a, _| modulus(&a[0], &a[1]),
    },
    Function {
        name: "gcd",
        arity: Arity::AtLeast(2),
        eval: |a, _| greatest_common_divisor(a),
    },
    Function {
        name: "lcm",
        arity: Arity::AtLeast(2),
        eval: |a, _| least_common_multiple(a),
    },
    Function {
        name: "factorial",
        arity: Arity::Fixed(1),
        eval: |a, _| factorial(&a[0]),
    },
    Function {
        name: "gamma",
        arity: Arity::Fixed(1),
        eval: |a, _| gamma_of(&a[0]),
    },
    Function {
        name: "variance",
        arity: Arity::Fixed(1),
        eval: |a, _| variance_of(&a[0]),
    },
    Function {
        name: "varSamp",
        arity: Arity::Fixed(1),
        eval: |a, _| variance_of(&a[0]),
    },
    Function {
        name: "poissonPdf",
        arity: Arity::Fixed(2),
        eval: |a, _| poisson_probability(a),
    },
    Function {
        name: "poissPdf",
        arity: Arity::Fixed(2),
        eval: |a, _| poisson_probability(a),
    },
    Function {
        name: "geometricPdf",
        arity: Arity::Fixed(2),
        eval: |a, _| geometric_probability(a),
    },
    Function {
        name: "geomPdf",
        arity: Arity::Fixed(2),
        eval: |a, _| geometric_probability(a),
    },
    Function {
        name: "invT",
        arity: Arity::Fixed(2),
        eval: |a, _| inverse_student(a),
    },
    Function {
        name: "invt",
        arity: Arity::Fixed(2),
        eval: |a, _| inverse_student(a),
    },
    Function {
        name: "invChi2",
        arity: Arity::Fixed(2),
        eval: |a, _| inverse_chi_square(a),
    },
    Function {
        name: "npv",
        arity: Arity::AtLeast(2),
        eval: |a, _| net_present_value(a),
    },
    Function {
        name: "tvmPmt",
        arity: Arity::Range(4, 7),
        eval: |a, _| tvm_payment(a),
    },
    Function {
        name: "tvmFV",
        arity: Arity::Range(4, 7),
        eval: |a, _| tvm_future(a),
    },
    Function {
        name: "tvmPV",
        arity: Arity::Range(4, 7),
        eval: |a, _| tvm_present(a),
    },
    Function {
        name: "tvmN",
        arity: Arity::Range(4, 7),
        eval: |a, _| tvm_periods(a),
    },
    Function {
        name: "tvmI",
        arity: Arity::Range(4, 7),
        eval: |a, _| tvm_interest(a),
    },
    Function {
        name: "irr",
        arity: Arity::Range(2, 3),
        eval: |a, _| internal_rate(a),
    },
    Function {
        name: "LogReg",
        arity: Arity::Fixed(2),
        eval: |a, _| logarithmic_regression(&a[0], &a[1]),
    },
    // The catalog has no `LogReg`: its logarithmic fit is `LnReg`.
    Function {
        name: "LnReg",
        arity: Arity::Fixed(2),
        eval: |a, _| logarithmic_regression(&a[0], &a[1]),
    },
    Function {
        name: "PowerReg",
        arity: Arity::Fixed(2),
        eval: |a, _| power_regression(&a[0], &a[1]),
    },
    Function {
        name: "nCr",
        arity: Arity::Fixed(2),
        eval: |a, _| combinations(&a[0], &a[1]),
    },
    Function {
        name: "nPr",
        arity: Arity::Fixed(2),
        eval: |a, _| permutations(&a[0], &a[1]),
    },
    Function {
        name: "isPrime",
        arity: Arity::Fixed(1),
        eval: |a, _| is_prime(&a[0]),
    },
    // Lists of arguments.
    Function {
        name: "min",
        arity: Arity::AtLeast(1),
        eval: |a, _| extreme(a, false),
    },
    Function {
        name: "max",
        arity: Arity::AtLeast(1),
        eval: |a, _| extreme(a, true),
    },
    Function {
        name: "conj",
        arity: Arity::Fixed(1),
        eval: |a, _| conjugate(&a[0]),
    },
    Function {
        name: "real",
        arity: Arity::Fixed(1),
        eval: |a, _| real_part(&a[0]),
    },
    Function {
        name: "imag",
        arity: Arity::Fixed(1),
        eval: |a, _| imaginary_part(&a[0]),
    },
    Function {
        name: "arg",
        arity: Arity::Fixed(1),
        eval: |a, s| argument(&a[0], s),
    },
    Function {
        name: "angle",
        arity: Arity::Fixed(1),
        eval: |a, s| argument(&a[0], s),
    },
    Function {
        name: "abs",
        arity: Arity::Fixed(1),
        eval: |a, _| magnitude(&a[0]),
    },
    Function {
        name: "dim",
        arity: Arity::Fixed(1),
        eval: |a, _| dimension(&a[0]),
    },
    Function {
        name: "sum",
        arity: Arity::Range(1, 3),
        eval: |a, _| total(a),
    },
    Function {
        name: "product",
        arity: Arity::Range(1, 3),
        eval: |a, _| product_of(a),
    },
    Function {
        name: "cumSum",
        arity: Arity::Fixed(1),
        eval: |a, _| cumulative_sum(&a[0]),
    },
    // The catalog carries both spellings; `cumulativeSum` is the long one.
    Function {
        name: "cumulativeSum",
        arity: Arity::Fixed(1),
        eval: |a, _| cumulative_sum(&a[0]),
    },
    Function {
        name: "countIf",
        arity: Arity::Fixed(2),
        eval: |a, _| count_if(a),
    },
    Function {
        name: "sumIf",
        arity: Arity::Range(2, 3),
        eval: |a, _| sum_if(a),
    },
    Function {
        name: "mean",
        arity: Arity::Fixed(1),
        eval: |a, _| mean(&a[0]),
    },
    Function {
        name: "median",
        arity: Arity::Fixed(1),
        eval: |a, _| median(&a[0]),
    },
    Function {
        name: "stdev",
        arity: Arity::Fixed(1),
        eval: |a, s| standard_deviation(&a[0], s),
    },
    // The catalog names the sample and population forms separately; `stdev` is
    // our alias for the sample one.
    Function {
        name: "stDevPop",
        arity: Arity::Fixed(1),
        eval: |a, s| population_deviation(&a[0], s),
    },
    Function {
        name: "varPop",
        arity: Arity::Fixed(1),
        eval: |a, _| population_variance(&a[0]),
    },
    Function {
        name: "stDevSamp",
        arity: Arity::Fixed(1),
        eval: |a, s| standard_deviation(&a[0], s),
    },
    Function {
        name: "det",
        arity: Arity::Fixed(1),
        eval: |a, _| determinant(&a[0]),
    },
    Function {
        name: "transpose",
        arity: Arity::Fixed(1),
        eval: |a, _| transpose(&a[0]),
    },
    Function {
        name: "identity",
        arity: Arity::Fixed(1),
        eval: |a, _| identity(&a[0]),
    },
    Function {
        name: "inv",
        arity: Arity::Fixed(1),
        eval: |a, _| inverse(&a[0]),
    },
    Function {
        name: "rref",
        arity: Arity::Fixed(1),
        eval: |a, _| row_reduced(&a[0]),
    },
    Function {
        name: "normPdf",
        arity: Arity::Range(1, 3),
        eval: |a, _| normal_density(a),
    },
    Function {
        name: "normCdf",
        arity: Arity::Range(1, 4),
        eval: |a, _| normal_probability(a),
    },
    Function {
        name: "binomPdf",
        arity: Arity::Fixed(3),
        eval: |a, _| binomial_probability(a),
    },
    Function {
        name: "invNorm",
        arity: Arity::Range(1, 3),
        eval: |a, _| inverse_normal(a),
    },
    Function {
        name: "chi2Cdf",
        arity: Arity::Fixed(2),
        eval: |a, _| chi_square_probability(a),
    },
    Function {
        name: "tcdf",
        arity: Arity::Range(2, 3),
        eval: |a, _| student_probability(a),
    },
    Function {
        name: "tCdf",
        arity: Arity::Range(2, 3),
        eval: |a, _| student_probability(a),
    },
    Function {
        name: "norm",
        arity: Arity::Fixed(1),
        eval: |a, s| norm_of(&a[0], s),
    },
    Function {
        name: "rowAdd",
        arity: Arity::Fixed(3),
        eval: |a, _| row_add(a),
    },
    Function {
        name: "mRow",
        arity: Arity::Fixed(3),
        eval: |a, _| m_row(a),
    },
    Function {
        name: "mRowAdd",
        arity: Arity::Fixed(4),
        eval: |a, _| m_row_add(a),
    },
    Function {
        name: "subMat",
        arity: Arity::Range(1, 5),
        eval: |a, _| sub_matrix(a),
    },
    Function {
        name: "rowDim",
        arity: Arity::Fixed(1),
        eval: |a, _| dimension_of(&a[0], "rowDim", 0),
    },
    Function {
        name: "colDim",
        arity: Arity::Fixed(1),
        eval: |a, _| dimension_of(&a[0], "colDim", 1),
    },
    Function {
        name: "rowNorm",
        arity: Arity::Fixed(1),
        eval: |a, _| row_norm(&a[0]),
    },
    Function {
        name: "rowSwap",
        arity: Arity::Fixed(3),
        eval: |a, _| row_swap(a),
    },
    Function {
        name: "sortA",
        arity: Arity::Fixed(1),
        eval: |a, _| sort_ascending(&a[0]),
    },
    Function {
        name: "SortA",
        arity: Arity::Fixed(1),
        eval: |a, _| sort_ascending(&a[0]),
    },
    Function {
        name: "augment",
        arity: Arity::Fixed(2),
        eval: |a, _| augment_values(&a[0], &a[1]),
    },
    Function {
        name: "LinReg",
        arity: Arity::Fixed(2),
        eval: |a, _| linear_regression(&a[0], &a[1]),
    },
    Function {
        name: "QuadReg",
        arity: Arity::Fixed(2),
        eval: |a, _| quadratic_regression(&a[0], &a[1]),
    },
    Function {
        name: "ExpReg",
        arity: Arity::Fixed(2),
        eval: |a, _| exponential_regression(&a[0], &a[1]),
    },
];

/// The library entry called `name`.
#[must_use]
pub fn function(name: &str) -> Option<&'static Function> {
    FUNCTIONS.iter().find(|entry| entry.name == name)
}

/// Every name the library offers.
#[must_use]
pub fn function_names() -> Vec<&'static str> {
    FUNCTIONS.iter().map(|entry| entry.name).collect()
}

/// `sin`, `cos` and `tan` of a symbolic argument in radians, when the argument is a
/// multiple of π and the table has the angle.
fn exact_radian(name: &str, args: &[Number], settings: &Settings) -> Option<Number> {
    if settings.angle != AngleUnit::Radian {
        return None;
    }
    let which = match name {
        "sin" => Trig::Sin,
        "cos" => Trig::Cos,
        "tan" => Trig::Tan,
        _ => return None,
    };
    let [argument] = args else {
        return None;
    };
    let turns = argument.as_pi_multiple()?;
    let degrees = turns * BigRational::from_integer(BigInt::from(180));
    exact_degrees(which, &degrees, settings)?.ok()
}

fn call(name: &str, args: &[Number], settings: &Settings) -> Result<Number, EvalError> {
    let entry = function(name).ok_or_else(|| EvalError::UnknownFunction(name.to_string()))?;
    // A symbol in the arguments has no float to work from: keep the call as a
    // symbol. `ln(e)` is `1` only after the CAS simplifies it, not here.
    //
    // The exact trigonometry is the exception, because a radian argument written as
    // a multiple of π is a *known* angle: measured, `sin(π/12)` is
    // `(√3−1)·√2/4` on the device, so π/12 has to reach the degrees table instead of
    // being kept as `sin(π/12)`.
    if args.iter().any(|arg| arg.as_symbolic().is_some()) {
        if let Some(answered) = exact_radian(name, args, settings) {
            return Ok(answered);
        }
        return Ok(Number::symbolic(Expr::Call(
            name.to_string(),
            args.iter().map(Number::to_expr).collect(),
        )));
    }
    if !entry.arity.accepts(args.len()) {
        return Err(EvalError::BadArity {
            name: name.to_string(),
            expected: entry.arity.expected(),
            got: args.len(),
        });
    }
    (entry.eval)(args, settings)
}

/// A float result, refusing the infinities and NaNs the device shows as `undef`
/// or as an error.
fn approximate(value: f64) -> Result<Number, EvalError> {
    if !value.is_finite() {
        return Err(EvalError::Math(MathError::Domain));
    }
    Ok(Number::approx(value))
}

/// A whole result: exact when the input was exact, approximate otherwise.
fn integer_like(value: &Number, pick: fn(&BigRational) -> BigInt) -> Result<Number, EvalError> {
    match value {
        Number::Exact(rational) => Ok(Number::rational(BigRational::from_integer(pick(rational)))),
        // Measured: `floor(1.2)` is `1.` and `floor(3/2)` is `1` — the answer
        // rounds, and keeps the input's approximate-ness.
        Number::Approx(_) => {
            let whole = pick(&as_rational_approx(value)?)
                .to_f64()
                .ok_or(EvalError::Math(MathError::Domain))?;
            approximate(whole)
        }
        // π is exact, so its floor is too. **A**: not yet measured.
        Number::Symbolic(_) => {
            let whole = pick(&as_rational_approx(value)?);
            Ok(Number::rational(BigRational::from_integer(whole)))
        }
        other => approximate(other.to_f64()),
    }
}

fn as_rational_approx(value: &Number) -> Result<BigRational, EvalError> {
    BigRational::from_float(value.to_f64()).ok_or(EvalError::Math(MathError::Domain))
}

/// `round(Expr)` rounds to the document's display digits — measured: with
/// `Float6`, `round(1.23456789)` is `1.23457` and `round(2.6)` is `2.6`, so the
/// one-argument form is *not* integer rounding. `round(Expr, Digits)` rounds to
/// that many decimal places, half away from zero, and keeps exactness.
fn rounded(args: &[Number], settings: &Settings) -> Result<Number, EvalError> {
    if let Some(digits) = args.get(1) {
        let places = as_exact_integer(digits, "round")?
            .to_i32()
            .ok_or(EvalError::Math(MathError::Domain))?;
        let power = BigRational::from_integer(BigInt::from(10).pow(places.unsigned_abs()));
        let scale = if places < 0 { power.recip() } else { power };
        let whole = round_rational(&(as_rational_approx(&args[0])? * scale.clone()));
        let answer = BigRational::from_integer(whole) / scale;
        return Ok(match args[0] {
            Number::Exact(_) => Number::rational(answer),
            _ => approximate(answer.to_f64().ok_or(EvalError::Math(MathError::Domain))?)?,
        });
    }
    let value = args[0].to_f64();
    if !value.is_finite() {
        return Err(EvalError::Math(MathError::Domain));
    }
    approximate(round_to_display(value, settings.float))
}

/// Rounds to the digits the document displays: `Float n` keeps `n` significant
/// digits, `Fix n` and `Sci n` keep `n` decimals.
fn round_to_display(value: f64, mode: FloatMode) -> f64 {
    match mode {
        FloatMode::Fix(digits) | FloatMode::Sci(digits) => {
            let scale = 10f64.powi(i32::from(digits));
            (value * scale).round() / scale
        }
        FloatMode::Auto | FloatMode::Float(_) => {
            let digits = match mode {
                FloatMode::Float(digits) => usize::from(digits),
                _ => SIGNIFICANT_DIGITS,
            };
            if value == 0.0 {
                return 0.0;
            }
            let scale = 10f64.powi(digits as i32 - 1 - value.abs().log10().floor() as i32);
            (value * scale).round() / scale
        }
    }
}

fn floor_rational(rational: &BigRational) -> BigInt {
    num_integer::Integer::div_floor(rational.numer(), rational.denom())
}

fn ceil_rational(rational: &BigRational) -> BigInt {
    -num_integer::Integer::div_floor(&-rational.numer(), rational.denom())
}

/// Half away from zero, as the device rounds.
fn round_rational(rational: &BigRational) -> BigInt {
    let half = BigRational::new(BigInt::from(1), BigInt::from(2));
    if rational.is_negative() {
        -floor_rational(&(-rational.clone() + half))
    } else {
        floor_rational(&(rational.clone() + half))
    }
}

fn inverse_trig(
    which: InverseTrig,
    value: &Number,
    settings: &Settings,
) -> Result<Number, EvalError> {
    // Measured: `arcsin(1)` is `90` in degrees, `100` in gradians and `π/2` in
    // radians — exact, not a decimal with the approximate dot. Only an **exact**
    // argument takes this path: `arcsin(0.5)` is `30.`, because `0.5` is an
    // approximate literal in Auto.
    if let Some(rational) = value.as_rational() {
        if let Some(degrees) = exact_inverse(which, rational) {
            return Ok(angle_in(degrees, settings));
        }
    }
    let argument = value.to_f64();
    if !(-1.0..=1.0).contains(&argument) && !matches!(which, InverseTrig::Atan) {
        return Err(EvalError::Math(MathError::Domain));
    }
    let radians = match which {
        InverseTrig::Asin => argument.asin(),
        InverseTrig::Acos => argument.acos(),
        InverseTrig::Atan => argument.atan(),
    };
    let degrees = match settings.angle {
        AngleUnit::Radian => radians,
        AngleUnit::Degree => radians.to_degrees(),
        AngleUnit::Gradian => radians.to_degrees() / 0.9,
    };
    approximate(degrees)
}

/// The exact angle, in degrees, that an inverse function answers for an exact
/// argument — the values the device prints without a dot.
fn exact_inverse(which: InverseTrig, value: &BigRational) -> Option<BigRational> {
    let half = BigRational::new(BigInt::from(1), BigInt::from(2));
    let one = BigRational::from_integer(BigInt::from(1));
    let degrees = |value: i64| Some(BigRational::from_integer(BigInt::from(value)));
    match which {
        InverseTrig::Asin => {
            if value == &one {
                degrees(90)
            } else if value == &half {
                degrees(30)
            } else if value.is_zero() {
                degrees(0)
            } else if value == &-half {
                degrees(-30)
            } else if value == &-one {
                degrees(-90)
            } else {
                None
            }
        }
        InverseTrig::Acos => {
            if value == &one {
                degrees(0)
            } else if value == &half {
                degrees(60)
            } else if value.is_zero() {
                degrees(90)
            } else if value == &-half {
                degrees(120)
            } else if value == &-one {
                degrees(180)
            } else {
                None
            }
        }
        InverseTrig::Atan => {
            if value == &one {
                degrees(45)
            } else if value.is_zero() {
                degrees(0)
            } else if value == &-one {
                degrees(-45)
            } else {
                None
            }
        }
    }
}

/// An angle given in degrees, written in the document's unit: `90`, `100`, `π/2`.
fn angle_in(degrees: BigRational, settings: &Settings) -> Number {
    match settings.angle {
        AngleUnit::Degree => Number::rational(degrees),
        // 400 gradians to the turn.
        AngleUnit::Gradian => {
            Number::rational(degrees * BigRational::new(BigInt::from(10), BigInt::from(9)))
        }
        AngleUnit::Radian => {
            if degrees.is_zero() {
                return Number::integer(0);
            }
            let quarter_turns = degrees / BigRational::from_integer(BigInt::from(180));
            let (numerator, denominator) = (quarter_turns.numer(), quarter_turns.denom());
            let mut expression = if numerator == &BigInt::from(1) {
                Expr::pi()
            } else if numerator == &BigInt::from(-1) {
                Expr::Neg(Box::new(Expr::pi()))
            } else {
                Expr::Bin(
                    BinOp::Mul,
                    Box::new(Expr::integer(numerator.to_i64().unwrap_or(1))),
                    Box::new(Expr::pi()),
                )
            };
            if let Some(divisor) = denominator.to_i64().filter(|divisor| *divisor != 1) {
                expression = over(expression, divisor);
            }
            Number::symbolic(expression)
        }
    }
}

fn logarithm(value: &Number, base: f64) -> Result<Number, EvalError> {
    let argument = value.to_f64();
    if argument <= 0.0 || base <= 0.0 || base == 1.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    approximate(argument.log(base))
}

/// `a mod b`, the non-negative remainder.
fn modulus(a: &Number, b: &Number) -> Result<Number, EvalError> {
    if b.is_zero() {
        return Err(EvalError::Math(MathError::DivisionByZero));
    }
    if let (Number::Exact(a), Number::Exact(b)) = (a, b) {
        let quotient = (a / b).floor();
        return Ok(Number::rational(a - b * quotient));
    }
    let (a, b) = (a.to_f64(), b.to_f64());
    approximate(a - b * (a / b).floor())
}

fn as_exact_integer(value: &Number, name: &str) -> Result<num_bigint::BigInt, EvalError> {
    value
        .as_integer()
        .ok_or_else(|| EvalError::NotAWholeNumber(name.to_string()))
}

/// The largest argument `isPrime` will answer for: trial division up to its square
/// root, which is a million steps at most.
const LARGEST_PRIME_INPUT: i64 = 1_000_000_000_000;

/// `isPrime(Number)`: measured, a **truth value** — `isPrime(2)` → `true`, while
/// `isPrime(1)`, `isPrime(0)`, `isPrime(4)` and `isPrime(-7)` → `false`.
///
/// shortcut: a truth value rides in the symbolic slot as the name `true`/`false`,
/// because `Number` has no boolean; upgrade when the logic functions arrive.
fn is_prime(value: &Number) -> Result<Number, EvalError> {
    let whole = as_exact_integer(value, "isPrime")?;
    let number = whole
        .to_i64()
        .filter(|number| number.abs() <= LARGEST_PRIME_INPUT)
        .ok_or(EvalError::DomainError)?;
    let truth = if number < 2 {
        false
    } else if number % 2 == 0 {
        number == 2
    } else {
        let mut divisor = 3i64;
        let mut prime = true;
        while divisor * divisor <= number {
            if number % divisor == 0 {
                prime = false;
                break;
            }
            divisor += 2;
        }
        prime
    };
    Ok(Number::symbolic(Expr::Name(
        if truth { "true" } else { "false" }.to_string(),
    )))
}

fn greatest_common_divisor(args: &[Number]) -> Result<Number, EvalError> {
    let mut result = as_exact_integer(&args[0], "gcd")?;
    for argument in &args[1..] {
        let next = as_exact_integer(argument, "gcd")?;
        result = num_integer::Integer::gcd(&result, &next);
    }
    Ok(Number::rational(BigRational::from_integer(result)))
}

fn least_common_multiple(args: &[Number]) -> Result<Number, EvalError> {
    let mut result = as_exact_integer(&args[0], "lcm")?;
    for argument in &args[1..] {
        let next = as_exact_integer(argument, "lcm")?;
        result = num_integer::Integer::lcm(&result, &next);
    }
    Ok(Number::rational(BigRational::from_integer(result)))
}

/// `Γ(x)`: exact `(x-1)!` for a whole number, Lanczos otherwise.
fn gamma_of(value: &Number) -> Result<Number, EvalError> {
    if let Some(whole) = value.as_integer() {
        if whole > num_bigint::BigInt::from(0) {
            if let Some(shifted) = whole.to_u32() {
                if shifted <= 1_000 {
                    let below = Number::integer(i64::from(shifted - 1));
                    return factorial(&below);
                }
            }
        }
    }
    approximate(study_calc_value::stats::gamma(value.to_f64()))
}

/// The sample variance, matching `stdev`'s convention.
fn variance_of(value: &Number) -> Result<Number, EvalError> {
    variance_by(value, "varSamp", 1)
}

/// The variance with an explicit divisor: `n - 1` for the sample form, `n` for
/// the population one. Measured: `varSamp({1,2,3,4})` → `5/3` and
/// `varPop({1,2,3,4})` → `5/4`, so exact input gives an exact answer.
fn variance_by(value: &Number, name: &str, drop: usize) -> Result<Number, EvalError> {
    let items = as_list(value, name)?;
    if items.len() <= drop {
        return Err(EvalError::Math(MathError::Domain));
    }
    if items.iter().all(Number::is_exact) {
        let exact: Vec<BigRational> = items
            .iter()
            .filter_map(|item| match item {
                Number::Exact(rational) => Some(rational.clone()),
                _ => None,
            })
            .collect();
        let count = BigRational::from_integer(BigInt::from(exact.len()));
        let average = exact.iter().cloned().sum::<BigRational>() / &count;
        let squares: BigRational = exact
            .iter()
            .map(|item| {
                let difference = item - &average;
                &difference * &difference
            })
            .sum();
        let divisor = BigRational::from_integer(BigInt::from(items.len() - drop));
        return Ok(Number::rational(squares / divisor));
    }
    let average = mean(value)?.to_f64();
    let sum: f64 = items
        .iter()
        .map(|item| (item.to_f64() - average).powi(2))
        .sum();
    approximate(sum / (items.len() - drop) as f64)
}

/// `poissonPdf(λ, k)`.
fn poisson_probability(args: &[Number]) -> Result<Number, EvalError> {
    let lambda = args[0].to_f64();
    let successes = as_exact_integer(&args[1], "poissonPdf")?
        .to_u64()
        .ok_or(EvalError::Math(MathError::Domain))?;
    if lambda < 0.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    let factorial: f64 = (1..=successes.max(1)).map(|step| step as f64).product();
    approximate((-lambda).exp() * lambda.powi(successes as i32) / factorial)
}

/// `geometricPdf(p, k)`: the chance the first success is the `k`th trial.
fn geometric_probability(args: &[Number]) -> Result<Number, EvalError> {
    let probability = args[0].to_f64();
    let trial = as_exact_integer(&args[1], "geometricPdf")?
        .to_u64()
        .ok_or(EvalError::Math(MathError::Domain))?;
    if !(0.0..=1.0).contains(&probability) || trial == 0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    approximate((1.0 - probability).powi((trial - 1) as i32) * probability)
}

fn factorial(value: &Number) -> Result<Number, EvalError> {
    let count = as_exact_integer(value, "factorial")?.to_u32();
    let Some(count) = count else {
        return Err(EvalError::Math(MathError::Domain));
    };
    if count > 1_000 {
        return Err(EvalError::Overflow);
    }
    let mut product = num_bigint::BigInt::from(1);
    for step in 2..=count {
        product *= num_bigint::BigInt::from(step);
    }
    Ok(Number::rational(BigRational::from_integer(product)))
}

fn combinations(n: &Number, r: &Number) -> Result<Number, EvalError> {
    let n = as_exact_integer(n, "nCr")?;
    let r = as_exact_integer(r, "nCr")?;
    if r < num_bigint::BigInt::from(0) || r > n {
        return Ok(Number::integer(0));
    }
    let mut result = num_bigint::BigInt::from(1);
    let mut step = num_bigint::BigInt::from(0);
    while step < r {
        result = result * (&n - &step) / (&step + 1);
        step += 1;
    }
    Ok(Number::rational(BigRational::from_integer(result)))
}

fn permutations(n: &Number, r: &Number) -> Result<Number, EvalError> {
    let n = as_exact_integer(n, "nPr")?;
    let r = as_exact_integer(r, "nPr")?;
    if r < num_bigint::BigInt::from(0) || r > n {
        return Ok(Number::integer(0));
    }
    let mut result = num_bigint::BigInt::from(1);
    let mut step = num_bigint::BigInt::from(0);
    while step < r {
        result *= &n - &step;
        step += 1;
    }
    Ok(Number::rational(BigRational::from_integer(result)))
}

/// `sortA(list)`: the values in ascending order.
fn sort_ascending(value: &Number) -> Result<Number, EvalError> {
    let mut items = as_list(value, "sortA")?.to_vec();
    items.sort_by(|a, b| a.to_f64().total_cmp(&b.to_f64()));
    Ok(Number::List(items))
}

/// `augment(list, list)`: the two lists joined end to end.
fn augment_values(first: &Number, second: &Number) -> Result<Number, EvalError> {
    let mut items = as_list(first, "augment")?.to_vec();
    items.extend(as_list(second, "augment")?.iter().cloned());
    Ok(Number::List(items))
}

/// The shared least-squares plumbing: the design matrix column count and the
/// normal equations solved by Gaussian elimination.
#[allow(clippy::needless_range_loop)]
fn least_squares(design: Vec<Vec<f64>>, values: &[f64]) -> Result<Vec<f64>, EvalError> {
    let columns = design.first().map_or(0, Vec::len);
    if columns == 0 || values.len() != design.len() {
        return Err(EvalError::Math(MathError::Domain));
    }
    // Normal equations: (AᵀA) b = Aᵀy.
    let mut matrix = vec![vec![0.0; columns + 1]; columns];
    for (row, target) in design.iter().zip(values) {
        for i in 0..columns {
            for j in 0..columns {
                matrix[i][j] += row[i] * row[j];
            }
            matrix[i][columns] += row[i] * target;
        }
    }
    // Gaussian elimination with partial pivoting.
    for column in 0..columns {
        let pivot = (column..columns)
            .max_by(|a, b| {
                matrix[*a][column]
                    .abs()
                    .total_cmp(&matrix[*b][column].abs())
            })
            .unwrap_or(column);
        if matrix[pivot][column].abs() < 1e-12 {
            return Err(EvalError::Math(MathError::Domain));
        }
        matrix.swap(pivot, column);
        let divisor = matrix[column][column];
        for cell in matrix[column].iter_mut().skip(column) {
            *cell /= divisor;
        }
        for other in 0..columns {
            if other == column {
                continue;
            }
            let factor = matrix[other][column];
            if factor != 0.0 {
                for inner in column..=columns {
                    matrix[other][inner] -= factor * matrix[column][inner];
                }
            }
        }
    }
    Ok((0..columns).map(|index| matrix[index][columns]).collect())
}

fn pairs(x: &Number, y: &Number, name: &str) -> Result<(Vec<f64>, Vec<f64>), EvalError> {
    let xs: Vec<f64> = as_list(x, name)?.iter().map(Number::to_f64).collect();
    let ys: Vec<f64> = as_list(y, name)?.iter().map(Number::to_f64).collect();
    if xs.len() != ys.len() || xs.len() < 2 {
        return Err(EvalError::Math(MathError::Domain));
    }
    Ok((xs, ys))
}

/// `LinReg(xs, ys)` → `{a, b, r², …}` as the device's regression reports them.
fn linear_regression(x: &Number, y: &Number) -> Result<Number, EvalError> {
    let (xs, ys) = pairs(x, y, "LinReg")?;
    let count = xs.len() as f64;
    let mean_x = xs.iter().sum::<f64>() / count;
    let mean_y = ys.iter().sum::<f64>() / count;
    let covariance: f64 = xs
        .iter()
        .zip(&ys)
        .map(|(x, y)| (x - mean_x) * (y - mean_y))
        .sum();
    let variance: f64 = xs.iter().map(|x| (x - mean_x).powi(2)).sum();
    if variance == 0.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    let slope = covariance / variance;
    let intercept = mean_y - slope * mean_x;
    // r² from the residuals.
    let total: f64 = ys.iter().map(|y| (y - mean_y).powi(2)).sum();
    let residual: f64 = xs
        .iter()
        .zip(&ys)
        .map(|(x, y)| (y - (intercept + slope * x)).powi(2))
        .sum();
    let r_squared = if total == 0.0 {
        1.0
    } else {
        1.0 - residual / total
    };
    Ok(Number::List(vec![
        Number::approx(slope),
        Number::approx(intercept),
        Number::approx(r_squared),
    ]))
}

/// `QuadReg(xs, ys)` → `{a, b, c, r²}` for `y = a x² + b x + c`.
fn quadratic_regression(x: &Number, y: &Number) -> Result<Number, EvalError> {
    let (xs, ys) = pairs(x, y, "QuadReg")?;
    if xs.len() < 3 {
        return Err(EvalError::Math(MathError::Domain));
    }
    let design: Vec<Vec<f64>> = xs.iter().map(|x| vec![x * x, *x, 1.0]).collect();
    let coefficients = least_squares(design, &ys)?;
    Ok(Number::List(vec![
        Number::approx(coefficients[0]),
        Number::approx(coefficients[1]),
        Number::approx(coefficients[2]),
    ]))
}

/// `ExpReg(xs, ys)` → `{a, b}` for `y = a·b^x`, by fitting `ln y`.
fn exponential_regression(x: &Number, y: &Number) -> Result<Number, EvalError> {
    let (xs, ys) = pairs(x, y, "ExpReg")?;
    if ys.iter().any(|value| *value <= 0.0) {
        return Err(EvalError::Math(MathError::Domain));
    }
    let logs: Vec<f64> = ys.iter().map(|value| value.ln()).collect();
    let design: Vec<Vec<f64>> = xs.iter().map(|x| vec![*x, 1.0]).collect();
    let coefficients = least_squares(design, &logs)?;
    Ok(Number::List(vec![
        Number::approx(coefficients[1].exp()),
        Number::approx(coefficients[0].exp()),
    ]))
}

/// `normPdf(x[, μ, σ])`: the standard normal density when the moments are left
/// out, as the device does.
fn normal_density(args: &[Number]) -> Result<Number, EvalError> {
    let x = args[0].to_f64();
    let mean = args.get(1).map_or(0.0, Number::to_f64);
    let deviation = args.get(2).map_or(1.0, Number::to_f64);
    if deviation <= 0.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    approximate(study_calc_value::stats::normal_pdf(x, mean, deviation))
}

/// `normCdf(low, high[, μ, σ])` is the device's form; with one argument it is
/// `P(X ≤ x)`.
fn normal_probability(args: &[Number]) -> Result<Number, EvalError> {
    let stats = study_calc_value::stats::normal_cdf;
    match args.len() {
        1 => approximate(stats(args[0].to_f64(), 0.0, 1.0)),
        2 => approximate(stats(args[1].to_f64(), 0.0, 1.0)),
        _ => {
            let low = args[0].to_f64();
            let high = args[1].to_f64();
            let mean = args[2].to_f64();
            let deviation = args.get(3).map_or(1.0, Number::to_f64);
            if deviation <= 0.0 {
                return Err(EvalError::Math(MathError::Domain));
            }
            approximate(stats(high, mean, deviation) - stats(low, mean, deviation))
        }
    }
}

/// `invNorm(area[, μ, σ])`: the value the curve leaves that much area below.
fn inverse_normal(args: &[Number]) -> Result<Number, EvalError> {
    let area = args[0].to_f64();
    let mean = args.get(1).map_or(0.0, Number::to_f64);
    let deviation = args.get(2).map_or(1.0, Number::to_f64);
    if !(0.0..1.0).contains(&area) || deviation <= 0.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    approximate(study_calc_value::stats::normal_inv(area, mean, deviation))
}

/// `binomPdf(n, p, k)`: exact in its combinatorics, decimal in its probability.
fn binomial_probability(args: &[Number]) -> Result<Number, EvalError> {
    let successes = as_exact_integer(&args[0], "binomPdf")?
        .to_u64()
        .ok_or(EvalError::Math(MathError::Domain))?;
    let probability = args[1].to_f64();
    let trials = as_exact_integer(&args[2], "binomPdf")?
        .to_u64()
        .ok_or(EvalError::Math(MathError::Domain))?;
    if !(0.0..=1.0).contains(&probability) || successes > trials {
        return Err(EvalError::Math(MathError::Domain));
    }
    approximate(study_calc_value::stats::binomial_pdf(
        successes,
        trials,
        probability,
    ))
}

fn chi_square_probability(args: &[Number]) -> Result<Number, EvalError> {
    let x = args[0].to_f64();
    let freedom = args[1].to_f64();
    if freedom <= 0.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    approximate(study_calc_value::stats::chi_square_cdf(x, freedom))
}

/// `tcdf(t, df)` is the curve below `t`; `tcdf(low, high, df)` is the area between.
fn student_probability(args: &[Number]) -> Result<Number, EvalError> {
    let cdf = study_calc_value::stats::student_t_cdf;
    let freedom = args[args.len() - 1].to_f64();
    if freedom <= 0.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    match args.len() {
        2 => approximate(cdf(args[0].to_f64(), freedom)),
        _ => approximate(cdf(args[1].to_f64(), freedom) - cdf(args[0].to_f64(), freedom)),
    }
}

/// `invT(area, df)`: the value with that much of the t curve below it.
fn inverse_student(args: &[Number]) -> Result<Number, EvalError> {
    let area = args[0].to_f64();
    let freedom = args[1].to_f64();
    if !(0.0..1.0).contains(&area) || freedom <= 0.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    // The distribution is symmetric: solve the upper half, mirror the lower.
    let target = if area < 0.5 { 1.0 - area } else { area };
    let (mut low, mut high) = (0.0, 1.0e3);
    for _ in 0..200 {
        let middle = (low + high) / 2.0;
        if study_calc_value::stats::student_t_cdf(middle, freedom) < target {
            low = middle;
        } else {
            high = middle;
        }
        if (high - low).abs() < 1e-12 {
            break;
        }
    }
    let found = (low + high) / 2.0;
    approximate(if area < 0.5 { -found } else { found })
}

/// `invChi2(area, df)`.
fn inverse_chi_square(args: &[Number]) -> Result<Number, EvalError> {
    let area = args[0].to_f64();
    let freedom = args[1].to_f64();
    if !(0.0..1.0).contains(&area) || freedom <= 0.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    let (mut low, mut high) = (0.0, 1.0e5);
    for _ in 0..200 {
        let middle = (low + high) / 2.0;
        if study_calc_value::stats::chi_square_cdf(middle, freedom) < area {
            low = middle;
        } else {
            high = middle;
        }
        if (high - low).abs() < 1e-10 {
            break;
        }
    }
    approximate((low + high) / 2.0)
}

/// The five TVM solvers, on one convention measured on the device:
/// `tvmPmt(360, 6, 200000, 0, 12, 12)` -> `-1199.1`. Cash that arrives is
/// positive, cash that leaves is negative, and the payment falls at the end of
/// each period unless `PmtAt` is 1. `[PpY]`, `[CpY]` and `[PmtAt]` default to
/// 1, 1 and 0; when the two differ, `CpY` is folded into `PpY` first.
fn period_rate(
    args: &[Number],
    nominal: usize,
    optional: usize,
) -> Result<(f64, f64, bool), EvalError> {
    let ppy = args.get(optional).map_or(1.0, Number::to_f64);
    let cpy = args.get(optional + 1).map_or(ppy, Number::to_f64);
    let begin = args.get(optional + 2).map_or(0.0, Number::to_f64) != 0.0;
    if ppy <= 0.0 || cpy <= 0.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    let nominal = args[nominal].to_f64() / 100.0;
    let rate = if (cpy - ppy).abs() < f64::EPSILON {
        nominal / ppy
    } else {
        (1.0 + nominal / cpy).powf(cpy / ppy) - 1.0
    };
    Ok((rate, ppy, begin))
}

/// The annuity factor for a payment at the end (or, with `begin`, the start) of
/// each period; zero when the rate is zero, where it degenerates to `periods`.
fn annuity(periods: f64, rate: f64, begin: bool) -> f64 {
    let factor = if rate == 0.0 {
        periods
    } else {
        ((1.0 + rate).powf(periods) - 1.0) / rate
    };
    if begin {
        factor * (1.0 + rate)
    } else {
        factor
    }
}

/// `tvmPmt(N, I, PV, FV, [PpY], [CpY], [PmtAt])`
fn tvm_payment(args: &[Number]) -> Result<Number, EvalError> {
    if args.len() < 4 {
        return Err(EvalError::Math(MathError::Domain));
    }
    let (periods, present, future) = (args[0].to_f64(), args[2].to_f64(), args[3].to_f64());
    let (rate, _, begin) = period_rate(args, 1, 4)?;
    if periods <= 0.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    if rate == 0.0 {
        return approximate(-(present + future) / periods);
    }
    let growth = (1.0 + rate).powf(periods);
    let payment = -(present * growth + future) / annuity(periods, rate, begin);
    approximate(payment)
}

/// `tvmFV(N, I, PV, Pmt, …)`
fn tvm_future(args: &[Number]) -> Result<Number, EvalError> {
    if args.len() < 4 {
        return Err(EvalError::Math(MathError::Domain));
    }
    let (periods, present, payment) = (args[0].to_f64(), args[2].to_f64(), args[3].to_f64());
    let (rate, _, begin) = period_rate(args, 1, 4)?;
    let growth = (1.0 + rate).powf(periods);
    approximate(-(present * growth + payment * annuity(periods, rate, begin)))
}

/// `tvmPV(N, I, Pmt, FV, …)`
fn tvm_present(args: &[Number]) -> Result<Number, EvalError> {
    if args.len() < 4 {
        return Err(EvalError::Math(MathError::Domain));
    }
    let (periods, payment, future) = (args[0].to_f64(), args[2].to_f64(), args[3].to_f64());
    let (rate, _, begin) = period_rate(args, 1, 4)?;
    let growth = (1.0 + rate).powf(periods);
    approximate(-(future + payment * annuity(periods, rate, begin)) / growth)
}

/// `tvmN(I, PV, Pmt, FV, …)` — the payment is the first argument after `I`.
fn tvm_periods(args: &[Number]) -> Result<Number, EvalError> {
    if args.len() < 4 {
        return Err(EvalError::Math(MathError::Domain));
    }
    let (present, payment, future) = (args[1].to_f64(), args[2].to_f64(), args[3].to_f64());
    let (rate, _, _) = period_rate(args, 0, 4)?;
    if rate <= 0.0 || payment == 0.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    let share = payment / rate;
    let ratio = (share - future) / (share + present);
    if ratio <= 0.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    approximate(ratio.ln() / (1.0 + rate).ln())
}

/// `tvmI(N, PV, Pmt, FV, …)`, by bisection on the per-period rate; the answer is
/// the nominal annual percentage, which is what the device reports.
fn tvm_interest(args: &[Number]) -> Result<Number, EvalError> {
    if args.len() < 4 {
        return Err(EvalError::Math(MathError::Domain));
    }
    let periods = args[0].to_f64();
    let (present, payment, future) = (args[1].to_f64(), args[2].to_f64(), args[3].to_f64());
    let worth = |rate: f64| -> f64 {
        present * (1.0 + rate).powf(periods) + payment * annuity(periods, rate, false) + future
    };
    let (mut low, mut high) = (-0.999_999, 1.0);
    let mut low_value = worth(low);
    if low_value.signum() == worth(high).signum() {
        // Measured: the device names this, it does not print `undef`.
        return Err(EvalError::NoSignChange);
    }
    for _ in 0..300 {
        let middle = (low + high) / 2.0;
        let middle_value = worth(middle);
        if middle_value.signum() == low_value.signum() {
            low = middle;
            low_value = middle_value;
        } else {
            high = middle;
        }
    }
    let ppy = args.get(4).map_or(1.0, Number::to_f64);
    approximate((low + high) / 2.0 * ppy * 100.0)
}

/// `norm(Vector)` is the Euclidean length, `norm(Matrix)` the Frobenius norm —
/// measured: `norm([3,4])` → `5`, `norm([1,2;3,4])` → `√30`, both exact.
fn norm_of(value: &Number, settings: &Settings) -> Result<Number, EvalError> {
    let squares: Vec<Number> = match value {
        Number::Matrix(matrix) => {
            let mut flat = Vec::new();
            for row in &matrix.rows {
                for cell in row {
                    flat.push(cell.mul(cell));
                }
            }
            flat
        }
        other => as_list(other, "norm")?
            .iter()
            .map(|item| item.mul(item))
            .collect(),
    };
    let sum = squares
        .into_iter()
        .fold(Number::integer(0), |total, square| total.add(&square));
    square_root(&sum, settings)
}

/// `rowAdd(Matrix, rIndex1, rIndex2)`: row2 ← row1 + row2, in place. Measured:
/// `rowAdd([1,2;3,4],1,2)` → `[1, 2; 4, 6]`.
fn row_add(args: &[Number]) -> Result<Number, EvalError> {
    let mut matrix = matrix_copy(&args[0], "rowAdd")?;
    let (first, second) = row_indices(&args[1], &args[2], &matrix)?;
    let added: Vec<Number> = matrix.rows[first]
        .iter()
        .zip(&matrix.rows[second])
        .map(|(a, b)| a.add(b))
        .collect();
    matrix.rows[second] = added;
    Ok(Number::Matrix(Box::new(matrix)))
}

/// `rowSwap(Matrix, rIndex1, rIndex2)`. Measured: `rowSwap([1,2;3,4],1,2)` →
/// `[3, 4; 1, 2]`.
fn row_swap(args: &[Number]) -> Result<Number, EvalError> {
    let mut matrix = matrix_copy(&args[0], "rowSwap")?;
    let (first, second) = row_indices(&args[1], &args[2], &matrix)?;
    matrix.rows.swap(first, second);
    Ok(Number::Matrix(Box::new(matrix)))
}

fn matrix_copy(value: &Number, name: &str) -> Result<study_calc_value::Matrix, EvalError> {
    as_matrix(value, name).cloned()
}

/// `mRow(Expr, Matrix, Index)`: the row at that index scaled by the expression.
/// Measured: `mRow(2,[1,2;3,4],1)` → `[2, 4; 3, 4]`.
fn m_row(args: &[Number]) -> Result<Number, EvalError> {
    let mut matrix = matrix_copy(&args[1], "mRow")?;
    let index = row_index(&args[2], &matrix)?;
    let factor = &args[0];
    matrix.rows[index] = matrix.rows[index]
        .iter()
        .map(|cell| cell.mul(factor))
        .collect();
    Ok(Number::Matrix(Box::new(matrix)))
}

/// `mRowAdd(Expr, Matrix, i1, i2)`: measured, **row i2** becomes `i2 + Expr·i1` —
/// `mRowAdd(2,[1,2;3,4],1,2)` → `[1, 2; 5, 8]`.
fn m_row_add(args: &[Number]) -> Result<Number, EvalError> {
    let mut matrix = matrix_copy(&args[1], "mRowAdd")?;
    let (first, second) = row_indices(&args[2], &args[3], &matrix)?;
    let source = matrix.rows[first].clone();
    let added: Vec<Number> = matrix.rows[second]
        .iter()
        .zip(&source)
        .map(|(row, source)| row.add(&source.mul(&args[0])))
        .collect();
    matrix.rows[second] = added;
    Ok(Number::Matrix(Box::new(matrix)))
}

/// `subMat(Matrix, [startRow], [startCol], [endRow], [endCol])`: measured, the four
/// are optional, positional, 1-based and inclusive. An end past the matrix is
/// clamped — `subMat([1,2;3,4;5,6],2)` → `[3, 4; 5, 6]`, and
/// `subMat([1,2,3;4,5,6],1,2,3)` → `[2, 3; 5, 6]`.
fn sub_matrix(args: &[Number]) -> Result<Number, EvalError> {
    let matrix = as_matrix(&args[0], "subMat")?;
    let (rows, columns) = matrix.shape();
    let start = |value: Option<&Number>, limit: usize| -> Result<usize, EvalError> {
        match value {
            None => Ok(1),
            Some(value) => {
                let position = index_from_one(value, "subMat")?;
                if position > limit {
                    return Err(EvalError::DomainError);
                }
                Ok(position)
            }
        }
    };
    let end = |value: Option<&Number>, limit: usize| -> Result<usize, EvalError> {
        match value {
            None => Ok(limit),
            Some(value) => Ok(index_from_one(value, "subMat")?.min(limit)),
        }
    };
    let mut start_row = start(args.get(1), rows)?;
    let mut start_column = start(args.get(2), columns)?;
    let mut end_row = end(args.get(3), rows)?;
    let mut end_column = end(args.get(4), columns)?;
    // Measured: an end before its start is swapped, not refused --
    // `subMat([1,2;3,4],2,2,1,1)` answers the whole matrix.
    if start_row > end_row {
        std::mem::swap(&mut start_row, &mut end_row);
    }
    if start_column > end_column {
        std::mem::swap(&mut start_column, &mut end_column);
    }
    let selected: Vec<Vec<Number>> = matrix.rows[start_row - 1..end_row]
        .iter()
        .map(|row| row[start_column - 1..end_column].to_vec())
        .collect();
    study_calc_value::Matrix::new(selected)
        .map(|matrix| Number::Matrix(Box::new(matrix)))
        .map_err(EvalError::Math)
}

/// `rowDim` is `0` and `colDim` is `1`: both answer the matrix's shape.
fn dimension_of(value: &Number, name: &str, axis: usize) -> Result<Number, EvalError> {
    let (rows, columns) = as_matrix(value, name)?.shape();
    let dimension = if axis == 0 { rows } else { columns };
    Ok(Number::integer(
        i64::try_from(dimension).unwrap_or(i64::MAX),
    ))
}

/// `rowNorm(Matrix)`: the largest row sum of absolute values. Measured:
/// `rowNorm([1,-2;3,4])` → `7` and `rowNorm([1,2;-3,4])` → `7`.
fn row_norm(value: &Number) -> Result<Number, EvalError> {
    let matrix = as_matrix(value, "rowNorm")?;
    let mut largest: Option<Number> = None;
    for row in &matrix.rows {
        let total = row
            .iter()
            .fold(Number::integer(0), |sum, cell| sum.add(&cell.abs()));
        largest = Some(match largest {
            Some(best) if best.to_f64() >= total.to_f64() => best,
            _ => total,
        });
    }
    largest.ok_or(EvalError::Math(MathError::Domain))
}

/// An index read from the entry, which the device numbers from one. Measured on
/// `sum`: index 0 answers `"Error: Domain error"`.
fn index_from_one(value: &Number, name: &str) -> Result<usize, EvalError> {
    let whole = as_exact_integer(value, name)?
        .to_usize()
        .ok_or(EvalError::DomainError)?;
    if whole == 0 {
        return Err(EvalError::DomainError);
    }
    Ok(whole)
}

/// One row number, as a zero-based index that exists. Measured: row 0 and a row
/// past the matrix both answer `"Error: Domain error"`, not the `undef` of `1/0`.
fn row_index(value: &Number, matrix: &study_calc_value::Matrix) -> Result<usize, EvalError> {
    let rows = matrix.rows.len();
    let row = as_exact_integer(value, "row")?
        .to_i32()
        .ok_or(EvalError::DomainError)?;
    if row < 1 || row as usize > rows {
        return Err(EvalError::DomainError);
    }
    Ok(row as usize - 1)
}

/// The two row numbers, as zero-based indices that exist.
fn row_indices(
    first: &Number,
    second: &Number,
    matrix: &study_calc_value::Matrix,
) -> Result<(usize, usize), EvalError> {
    Ok((row_index(first, matrix)?, row_index(second, matrix)?))
}

/// The population variance: the same sum, divided by `n` rather than `n - 1`.
fn population_variance(value: &Number) -> Result<Number, EvalError> {
    variance_by(value, "varPop", 0)
}

fn population_deviation(value: &Number, settings: &Settings) -> Result<Number, EvalError> {
    square_root(&variance_by(value, "stDevPop", 0)?, settings)
}

/// `npv(rate, cash0, cash1, …)`: each flow discounted by its period.
fn net_present_value(args: &[Number]) -> Result<Number, EvalError> {
    let rate = args[0].to_f64();
    if rate <= -1.0 {
        return Err(EvalError::Math(MathError::Domain));
    }
    let mut total = 0.0;
    for (period, flow) in args[1..].iter().enumerate() {
        total += flow.to_f64() / (1.0 + rate).powi(period as i32);
    }
    approximate(total)
}

/// `irr(cash0, cash1, …)`: the rate where the flows are worth nothing today,
/// found by bisection over the rates that make sense.
fn internal_rate(args: &[Number]) -> Result<Number, EvalError> {
    // Measured: `irr(CF0, CFList)` — the flows after the first arrive as a **list**
    // (`irr(-100,110)` is `"Error: Argument must be a list"`), and the answer is a
    // **percent per period**: `irr(-100,{110})` is `10.`
    if args.len() < 2 {
        return Err(EvalError::ArgumentMustBeList);
    }
    let mut flows: Vec<f64> = vec![args[0].to_f64()];
    match args.get(1) {
        Some(Number::List(items)) => flows.extend(items.iter().map(Number::to_f64)),
        _ => return Err(EvalError::ArgumentMustBeList),
    }
    // `CFFreq` repeats each flow: the catalog's `irr(CF0, CFList [,CFFreq])`. It is
    // a list too; a scalar there is the same refusal the device gave for `,1`.
    if let Some(frequency) = args.get(2) {
        let Number::List(counts) = frequency else {
            return Err(EvalError::ArgumentMustBeList);
        };
        let mut repeated = vec![flows[0]];
        for (flow, count) in flows.iter().skip(1).zip(counts.iter()) {
            for _ in 0..count.to_f64().max(0.0) as usize {
                repeated.push(*flow);
            }
        }
        flows = repeated;
    }
    let present = |rate: f64| -> f64 {
        flows
            .iter()
            .enumerate()
            .map(|(period, flow)| flow / (1.0 + rate).powi(period as i32))
            .sum()
    };
    let (mut low, mut high) = (-0.999_999, 1.0e3);
    let (mut low_value, high_value) = (present(low), present(high));
    if low_value.signum() == high_value.signum() {
        return Err(EvalError::NoSignChange);
    }
    for _ in 0..300 {
        let middle = (low + high) / 2.0;
        let middle_value = present(middle);
        if middle_value.signum() == low_value.signum() {
            low = middle;
            low_value = middle_value;
        } else {
            high = middle;
        }
        if (high - low).abs() < 1e-12 {
            break;
        }
    }
    // The device reports the internal rate as a percentage, not a fraction.
    approximate((low + high) / 2.0 * 100.0)
}

/// `LogReg(xs, ys)` → `{a, b}` for `y = a + b·ln x`.
fn logarithmic_regression(x: &Number, y: &Number) -> Result<Number, EvalError> {
    let (xs, ys) = pairs(x, y, "LogReg")?;
    if xs.iter().any(|value| *value <= 0.0) {
        return Err(EvalError::Math(MathError::Domain));
    }
    let design: Vec<Vec<f64>> = xs.iter().map(|x| vec![x.ln(), 1.0]).collect();
    let coefficients = least_squares(design, &ys)?;
    Ok(Number::List(vec![
        Number::approx(coefficients[1]),
        Number::approx(coefficients[0]),
    ]))
}

/// `PowerReg(xs, ys)` → `{a, b}` for `y = a·x^b`, by fitting `ln y` against
/// `ln x`.
fn power_regression(x: &Number, y: &Number) -> Result<Number, EvalError> {
    let (xs, ys) = pairs(x, y, "PowerReg")?;
    if xs.iter().any(|value| *value <= 0.0) || ys.iter().any(|value| *value <= 0.0) {
        return Err(EvalError::Math(MathError::Domain));
    }
    let design: Vec<Vec<f64>> = xs.iter().map(|value| vec![value.ln(), 1.0]).collect();
    let logs: Vec<f64> = ys.iter().map(|value| value.ln()).collect();
    let coefficients = least_squares(design, &logs)?;
    Ok(Number::List(vec![
        Number::approx(coefficients[1].exp()),
        Number::approx(coefficients[0]),
    ]))
}

fn as_matrix<'a>(value: &'a Number, name: &str) -> Result<&'a study_calc_value::Matrix, EvalError> {
    match value {
        Number::Matrix(matrix) => Ok(matrix),
        _ => Err(EvalError::NotAMatrix(name.to_string())),
    }
}

fn determinant(value: &Number) -> Result<Number, EvalError> {
    as_matrix(value, "det")?
        .determinant()
        .map_err(EvalError::Math)
}

fn transpose(value: &Number) -> Result<Number, EvalError> {
    Ok(Number::Matrix(Box::new(
        as_matrix(value, "transpose")?.transpose(),
    )))
}

fn identity(value: &Number) -> Result<Number, EvalError> {
    let size = as_exact_integer(value, "identity")?
        .to_usize()
        .ok_or(EvalError::Math(MathError::Domain))?;
    if size == 0 || size > 64 {
        return Err(EvalError::Math(MathError::Domain));
    }
    Ok(Number::Matrix(Box::new(
        study_calc_value::Matrix::identity(size),
    )))
}

fn inverse(value: &Number) -> Result<Number, EvalError> {
    Ok(Number::Matrix(Box::new(
        as_matrix(value, "inv")?
            .inverse()
            .map_err(EvalError::Math)?,
    )))
}

fn row_reduced(value: &Number) -> Result<Number, EvalError> {
    Ok(Number::Matrix(Box::new(
        as_matrix(value, "rref")?.rref().map_err(EvalError::Math)?,
    )))
}

fn as_list<'a>(value: &'a Number, name: &str) -> Result<&'a [Number], EvalError> {
    match value {
        Number::List(items) => Ok(items),
        _ => Err(EvalError::NotAList(name.to_string())),
    }
}

fn conjugate(value: &Number) -> Result<Number, EvalError> {
    match value {
        Number::Complex(complex) => Ok(Number::Complex(Box::new(complex.conjugate()))),
        other => Ok(other.clone()),
    }
}

fn real_part(value: &Number) -> Result<Number, EvalError> {
    match value {
        Number::Complex(complex) => Ok(complex.re.clone()),
        other => Ok(other.clone()),
    }
}

fn imaginary_part(value: &Number) -> Result<Number, EvalError> {
    match value {
        Number::Complex(complex) => Ok(complex.im.clone()),
        _ => Ok(Number::integer(0)),
    }
}

fn argument(value: &Number, settings: &Settings) -> Result<Number, EvalError> {
    let radians = match value {
        Number::Complex(complex) => complex.argument(),
        other => other.to_f64().atan2(0.0),
    };
    let angle = match settings.angle {
        AngleUnit::Radian => radians,
        AngleUnit::Degree => radians.to_degrees(),
        AngleUnit::Gradian => radians.to_degrees() / 0.9,
    };
    approximate(angle)
}

fn magnitude(value: &Number) -> Result<Number, EvalError> {
    match value {
        Number::Complex(complex) => complex.modulus().map_err(EvalError::Math),
        other => Ok(other.abs()),
    }
}

fn dimension(value: &Number) -> Result<Number, EvalError> {
    if let Number::Matrix(matrix) = value {
        let (rows, columns) = matrix.shape();
        return Ok(Number::List(vec![
            Number::integer(rows as i64),
            Number::integer(columns as i64),
        ]));
    }
    Ok(Number::integer(as_list(value, "dim")?.len() as i64))
}

fn total(args: &[Number]) -> Result<Number, EvalError> {
    let mut sum = Number::integer(0);
    for item in list_slice(args, "sum")? {
        sum = sum.add(item);
    }
    Ok(sum)
}

fn product_of(args: &[Number]) -> Result<Number, EvalError> {
    let mut product = Number::integer(1);
    for item in list_slice(args, "product")? {
        product = product.mul(item);
    }
    Ok(product)
}

/// `sum(List [,Start [,End]])`: measured, the indices are **1-based and
/// inclusive**, so `sum({1,2,3},2)` → `5`, `sum({1,2,3},2,3)` → `5`, and an index
/// of 0 answers `"Error: Domain error"`.
fn list_slice<'a>(args: &'a [Number], name: &str) -> Result<&'a [Number], EvalError> {
    let items = as_list(&args[0], name)?;
    let last = items.len();
    let start = match args.get(1) {
        Some(value) => index_from_one(value, name)?,
        None => 1,
    };
    let end = match args.get(2) {
        Some(value) => index_from_one(value, name)?,
        None => last,
    };
    if start > end || end > last {
        return Err(EvalError::DomainError);
    }
    Ok(&items[start - 1..end])
}

/// `countIf(List, Value)`: how many elements equal the value.
///
/// Measured, and it corrects the catalog's wording: the second argument is not a
/// criteria *language*. `countIf({1,2,3},2)` → `1` and `countIf({1,2,2},2)` → `2`,
/// while every string form — `">2"`, `">=2"`, `">1 and <4"` — answers `0`, because a
/// number is never *equal* to a string.
fn count_if(args: &[Number]) -> Result<Number, EvalError> {
    let items = as_list(&args[0], "countIf")?;
    let matches = items
        .iter()
        .filter(|item| equal_value(item, &args[1]))
        .count();
    Ok(Number::integer(i64::try_from(matches).unwrap_or(i64::MAX)))
}

/// `sumIf(List, Value [, SumList])`: the total of the matching elements, or of
/// the matching positions in `SumList`. Measured: `sumIf({1,2,3},2)` → `2`,
/// `sumIf({1,2,3},2,{10,20,30})` → `20`, `sumIf({1,2,2},9,{10,20,30})` → `0`.
fn sum_if(args: &[Number]) -> Result<Number, EvalError> {
    let items = as_list(&args[0], "sumIf")?;
    let selected = match args.get(2) {
        Some(value) => {
            let sums = as_list(value, "sumIf")?;
            if sums.len() != items.len() {
                return Err(EvalError::DomainError);
            }
            sums
        }
        None => items,
    };
    let mut total = Number::integer(0);
    for (item, selected) in items.iter().zip(selected) {
        if equal_value(item, &args[1]) {
            total = total.add(selected);
        }
    }
    Ok(total)
}

/// Numeric equality, which is what the device's criterion means.
fn equal_value(left: &Number, right: &Number) -> bool {
    left.sub(right).is_zero()
}

/// `cumSum(List)`: the running totals. Measured: `cumSum({1,2,3})` → `{1, 3, 6}`.
fn cumulative_sum(value: &Number) -> Result<Number, EvalError> {
    let items = as_list(value, "cumSum")?;
    let mut running = Number::integer(0);
    let mut totals = Vec::with_capacity(items.len());
    for item in items {
        running = running.add(item);
        totals.push(running.clone());
    }
    Ok(Number::List(totals))
}

fn mean(value: &Number) -> Result<Number, EvalError> {
    let items = as_list(value, "mean")?;
    if items.is_empty() {
        return Err(EvalError::Math(MathError::Domain));
    }
    total(std::slice::from_ref(value))?
        .div(&Number::integer(items.len() as i64))
        .map_err(EvalError::Math)
}

fn median(value: &Number) -> Result<Number, EvalError> {
    let mut items: Vec<&Number> = as_list(value, "median")?.iter().collect();
    if items.is_empty() {
        return Err(EvalError::Math(MathError::Domain));
    }
    items.sort_by(|a, b| a.to_f64().total_cmp(&b.to_f64()));
    let middle = items.len() / 2;
    if items.len() % 2 == 1 {
        return Ok(items[middle].clone());
    }
    Ok(items[middle - 1]
        .add(items[middle])
        .div(&Number::integer(2))?)
}

/// The sample standard deviation, as the device's `stdev` reports it.
fn standard_deviation(value: &Number, settings: &Settings) -> Result<Number, EvalError> {
    // Measured: the device prints `√15/3`, so the root is taken of the exact
    // variance rather than of a float.
    square_root(&variance_by(value, "stdev", 1)?, settings)
}

fn extreme(args: &[Number], highest: bool) -> Result<Number, EvalError> {
    let mut best = args[0].clone();
    for argument in &args[1..] {
        let better = if highest {
            argument.to_f64() > best.to_f64()
        } else {
            argument.to_f64() < best.to_f64()
        };
        if better {
            best = argument.clone();
        }
    }
    Ok(best)
}

fn square_root(value: &Number, settings: &Settings) -> Result<Number, EvalError> {
    match value {
        Number::Approx(number) => {
            if *number < 0.0 {
                return negative_root(value, settings);
            }
            Ok(Number::approx(number.sqrt()))
        }
        Number::Symbolic(_) => Ok(Number::symbolic(Expr::square_root(value.to_expr()))),
        Number::Complex(_) => Ok(Number::symbolic(Expr::square_root(value.to_expr()))),
        Number::List(_) => Err(EvalError::ListNotSupported),
        // `sqrt(4_m^2)` is `2_m`; anything else keeps the unit inside a symbol.
        Number::Quantity(quantity) => Ok(Number::symbolic(Expr::square_root(
            quantity.value.to_expr(),
        ))),
        Number::Matrix(_) => Err(EvalError::Math(MathError::Domain)),
        Number::Exact(rational) => {
            if rational.is_negative() {
                return negative_root(value, settings);
            }
            let numerator = rational.numer().sqrt();
            let denominator = rational.denom().sqrt();
            if &(&numerator * &numerator) == rational.numer()
                && &(&denominator * &denominator) == rational.denom()
            {
                return Ok(Number::rational(BigRational::new(numerator, denominator)));
            }
            // Q2: `√(a/b)` is `(s/b)·√m`, and the device rationalises the
            // denominator, so `√(5/3)` is `√15 / 3` rather than `√(5/3)`.
            // Measured: the device keeps `√2` in Auto and Exact, and prints a
            // decimal only in Approximate mode.
            Ok(match settings.mode {
                NumberMode::Approximate => {
                    Number::approx(rational.to_f64().unwrap_or(f64::NAN).sqrt())
                }
                NumberMode::Auto | NumberMode::Exact => match radical_of(rational) {
                    Some(expression) => Number::symbolic(expression),
                    // A radicand too large to factor, or one whose root is
                    // rational (answered above): keep the plain radical.
                    None => Number::symbolic(Expr::square_root(value.to_expr())),
                },
            })
        }
    }
}

/// `√-x`: an error in Real format (measured), `i·√x` in Rectangular.
fn negative_root(value: &Number, settings: &Settings) -> Result<Number, EvalError> {
    let magnitude = value.neg();
    match settings.complex {
        ComplexFormat::Real => Err(EvalError::NonReal),
        ComplexFormat::Rectangular | ComplexFormat::Polar => {
            let root = square_root(&magnitude, settings)?;
            Ok(Number::Complex(Box::new(study_calc_value::Complex::new(
                Number::integer(0),
                root,
            ))))
        }
    }
}

/// Which trigonometric function: an enum, so a new name cannot fall through to
/// the wrong one. The `_` arm of the old string match is exactly how `arcsin(1)`
/// came to answer 45° instead of 90.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Trig {
    Sin,
    Cos,
    Tan,
}

/// The inverse counterparts, same reason.
#[derive(Clone, Copy)]
enum InverseTrig {
    Asin,
    Acos,
    Atan,
}

fn trig(which: Trig, value: &Number, settings: &Settings) -> Result<Number, EvalError> {
    // Zero is exact in every unit — but only where the argument was exact, or
    // an approximate zero would lose the dot the device prints.
    if value.is_zero() && value.is_exact() {
        return Ok(Number::integer(i64::from(which == Trig::Cos)));
    }
    if let Some(rational) = value.as_rational() {
        // One table in degrees serves every unit: 400 gradians to the turn.
        let degrees = match settings.angle {
            AngleUnit::Degree => Some(rational.clone()),
            AngleUnit::Gradian => {
                Some(rational * BigRational::new(BigInt::from(9), BigInt::from(10)))
            }
            AngleUnit::Radian => None,
        };
        if let Some(degrees) = degrees {
            if let Some(answered) = exact_degrees(which, &degrees, settings) {
                return answered;
            }
        }
    }
    let radians = to_radians(value.to_f64(), settings.angle);
    let result = match which {
        Trig::Sin => radians.sin(),
        Trig::Cos => radians.cos(),
        Trig::Tan => radians.tan(),
    };
    if result.is_nan() || result.is_infinite() {
        return Err(EvalError::Math(MathError::Domain));
    }
    Ok(Number::approx(result))
}

fn to_radians(value: f64, angle: AngleUnit) -> f64 {
    match angle {
        AngleUnit::Radian => value,
        AngleUnit::Degree => value.to_radians(),
        // 400 gradians to the turn.
        AngleUnit::Gradian => value * 0.9_f64.to_radians(),
    }
}

/// The exact results for whole degrees, where the device returns a rational
/// instead of a decimal. `Some(Err(..))` means the device answers `undef`.
fn exact_degrees(
    function: Trig,
    degrees: &BigRational,
    settings: &Settings,
) -> Option<Result<Number, EvalError>> {
    if !degrees.is_integer() {
        return None;
    }
    let whole = degrees.numer().to_i32()?.rem_euclid(360);
    let exact = match function {
        Trig::Sin => sin_table(whole),
        // Cos needs no table of its own: `cos x` is `sin(x + 90°)`.
        Trig::Cos => sin_table(whole + 90),
        Trig::Tan => tan_table(whole),
    }?;
    match exact {
        ExactAngle::Undefined => Some(Err(EvalError::Math(MathError::Domain))),
        ExactAngle::Rational(numerator, denominator) => {
            Some(Ok(Number::exact(numerator, denominator)))
        }
        // Measured: Auto and Exact keep the radical; Approximate answers a
        // decimal, which is the float path this falls through to.
        ExactAngle::Surd(..) if matches!(settings.mode, NumberMode::Approximate) => None,
        ExactAngle::Surd(terms, divisor) => {
            let expression = radical_expression(&terms)?;
            Some(Ok(Number::symbolic(over(expression, divisor))))
        }
    }
}

/// An exact value at a multiple of fifteen degrees, before it becomes a `Number`.
#[derive(Clone, PartialEq, Eq)]
enum ExactAngle {
    /// `numerator/denominator`, which is what the device prints for 0°, 30° …
    Rational(i64, i64),
    /// `(c1√m1 + c2√m2 …)/divisor`; a term with `m = 1` is the plain rational
    /// part, which is how `tan 15° = 2 − √3` is written.
    Surd(Vec<(i64, i64)>, i64),
    /// A pole: `tan 90°` is `undef`.
    Undefined,
}

impl ExactAngle {
    /// The same angle in the other half-turn, where the sign flips.
    fn scaled(self, sign: i64) -> Self {
        match self {
            ExactAngle::Rational(numerator, denominator) => {
                ExactAngle::Rational(numerator * sign, denominator)
            }
            ExactAngle::Surd(terms, divisor) => ExactAngle::Surd(
                terms
                    .into_iter()
                    .map(|(coefficient, radicand)| (coefficient * sign, radicand))
                    .collect(),
                divisor,
            ),
            ExactAngle::Undefined => ExactAngle::Undefined,
        }
    }
}

/// `sin` at every multiple of fifteen degrees (Q4), reduced to the first
/// quadrant and signed by quadrant.
fn sin_table(whole: i32) -> Option<ExactAngle> {
    let angle = whole.rem_euclid(360);
    if angle % 15 != 0 {
        return None;
    }
    let (reference, negative) = match angle {
        0..=90 => (angle, false),
        91..=180 => (180 - angle, false),
        181..=270 => (angle - 180, true),
        _ => (360 - angle, true),
    };
    let sign = if negative { -1 } else { 1 };
    let value = match reference {
        0 => ExactAngle::Rational(0, 1),
        15 => ExactAngle::Surd(vec![(1, 6), (-1, 2)], 4),
        30 => ExactAngle::Rational(1, 2),
        45 => ExactAngle::Surd(vec![(1, 2)], 2),
        60 => ExactAngle::Surd(vec![(1, 3)], 2),
        75 => ExactAngle::Surd(vec![(1, 6), (1, 2)], 4),
        90 => ExactAngle::Rational(1, 1),
        _ => return None,
    };
    Some(value.scaled(sign))
}

/// `tan` at every multiple of fifteen degrees: period 180°, and `tan(180 − x)`
/// is `−tan x`.
fn tan_table(whole: i32) -> Option<ExactAngle> {
    let angle = whole.rem_euclid(180);
    if whole.rem_euclid(360) % 15 != 0 {
        return None;
    }
    let (reference, negative) = if angle <= 90 {
        (angle, false)
    } else {
        (180 - angle, true)
    };
    let sign = if negative { -1 } else { 1 };
    let value = match reference {
        0 => ExactAngle::Rational(0, 1),
        15 => ExactAngle::Surd(vec![(2, 1), (-1, 3)], 1),
        30 => ExactAngle::Surd(vec![(1, 3)], 3),
        45 => ExactAngle::Rational(1, 1),
        60 => ExactAngle::Surd(vec![(1, 3)], 1),
        75 => ExactAngle::Surd(vec![(2, 1), (1, 3)], 1),
        90 => ExactAngle::Undefined,
        _ => return None,
    };
    Some(value.scaled(sign))
}

/// The expression for `c1√m1 + c2√m2 …`, with a term of `m = 1` written plainly.
fn radical_expression(terms: &[(i64, i64)]) -> Option<Expr> {
    let mut built: Option<Expr> = None;
    for &(coefficient, radicand) in terms.iter().filter(|(coefficient, _)| *coefficient != 0) {
        let magnitude = coefficient.abs();
        let positive = if radicand == 1 {
            Expr::integer(magnitude)
        } else {
            let root = Expr::nth_root(2, Expr::integer(radicand));
            if magnitude == 1 {
                root
            } else {
                Expr::Bin(
                    BinOp::Mul,
                    Box::new(Expr::integer(magnitude)),
                    Box::new(root),
                )
            }
        };
        built = Some(match built {
            None if coefficient < 0 => Expr::Neg(Box::new(positive)),
            None => positive,
            Some(accumulated) if coefficient < 0 => {
                Expr::Bin(BinOp::Sub, Box::new(accumulated), Box::new(positive))
            }
            Some(accumulated) => Expr::Bin(BinOp::Add, Box::new(accumulated), Box::new(positive)),
        });
    }
    built
}

/// `expression / divisor`, or the expression alone when the divisor is one.
fn over(expression: Expr, divisor: i64) -> Expr {
    if divisor == 1 {
        expression
    } else {
        Expr::Bin(
            BinOp::Div,
            Box::new(expression),
            Box::new(Expr::integer(divisor)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use study_calc_value::{format, FloatMode};

    fn shown(input: &str, settings: &Settings) -> String {
        format(&evaluate_str(input, settings).expect("evaluates"), settings)
    }

    #[test]
    fn arithmetic_preserves_exactness() {
        let settings = Settings::default();
        assert_eq!(shown("1/3+1/6", &settings), "1/2");
        assert_eq!(shown("2(3+4)", &settings), "14");
        assert_eq!(shown("2^3^2", &settings), "512");
        assert_eq!(shown("-2^2", &settings), "-4");
        assert_eq!(shown("(-2)^2", &settings), "4");
        assert_eq!(shown("2^-3", &settings), "1/8");
    }

    #[test]
    fn decimals_follow_the_calculation_mode() {
        // Measured on the device: Auto keeps a decimal, Exact reads it exactly.
        let auto = Settings::default();
        assert_eq!(shown("1.5", &auto), "1.5");
        assert_eq!(shown("0.1+0.2", &auto), "0.3");
        assert_eq!(shown("1.5-3/2", &auto), "0.");

        let exact = Settings {
            mode: NumberMode::Exact,
            ..Settings::default()
        };
        assert_eq!(shown("1.5", &exact), "3/2");
        assert_eq!(shown("0.1+0.2", &exact), "3/10");
        assert_eq!(shown("1.5-3/2", &exact), "0");
    }

    #[test]
    fn approximate_mode_approximates_even_integers() {
        let settings = Settings::approximate();
        assert_eq!(shown("2*3", &settings), "6.");
        assert_eq!(shown("1/3", &settings), "0.333333333333");
        assert_eq!(shown("pi", &settings), "3.14159265359");
    }

    #[test]
    fn exact_trigonometry_in_degrees() {
        let settings = Settings::degrees();
        assert_eq!(shown("sin(30)", &settings), "1/2");
        assert_eq!(shown("cos(60)", &settings), "1/2");
        assert_eq!(shown("tan(45)", &settings), "1");
        assert_eq!(shown("sin(180)", &settings), "0");
        assert_eq!(shown("cos(180)", &settings), "-1");
        assert_eq!(shown("sin(390)", &settings), "1/2");
    }

    #[test]
    fn every_multiple_of_fifteen_degrees_is_exact() {
        // Q4: the device answers `√2/2` for 45°, so the table is every multiple
        // of fifteen, with the sign following the quadrant.
        let settings = Settings::degrees();
        assert_eq!(shown("sin(45)", &settings), "√2 / 2");
        assert_eq!(shown("sin(15)", &settings), "(√6 - √2) / 4");
        assert_eq!(shown("cos(15)", &settings), "(√6 + √2) / 4");
        assert_eq!(shown("tan(15)", &settings), "2 - √3");
        assert_eq!(shown("sin(75)", &settings), "(√6 + √2) / 4");
        assert_eq!(shown("tan(75)", &settings), "2 + √3");
        assert_eq!(shown("tan(30)", &settings), "√3 / 3");
        assert_eq!(shown("cos(330)", &settings), "√3 / 2");
        assert_eq!(shown("sin(195)", &settings), "(-√6 + √2) / 4");
        assert_eq!(shown("tan(105)", &settings), "-2 - √3");
        // A pole is still undef, and a gradian multiple of fifteen degrees too.
        assert_eq!(
            evaluate_str("tan(90)", &settings),
            Err(EvalError::Math(MathError::Domain))
        );
        let gradians = Settings::gradians();
        assert_eq!(shown("sin(100)", &gradians), "1");
    }

    #[test]
    fn other_angles_fall_back_to_decimals() {
        let settings = Settings::degrees();
        assert_eq!(shown("sin(22.5)", &settings), "0.382683432365");
        assert_eq!(shown("sin(7)", &settings), "0.121869343405");
    }

    #[test]
    fn roots_are_exact_when_they_come_out_even() {
        let settings = Settings::default();
        assert_eq!(shown("sqrt(16)", &settings), "4");
        assert_eq!(shown("sqrt(9/4)", &settings), "3/2");
        // Measured: the device prints the quoted text, not a number.
        assert_eq!(
            evaluate_str("sqrt(-1)", &settings).unwrap_err().to_string(),
            "\"Error: Non-real result\""
        );
    }

    #[test]
    fn rational_powers_are_exact_for_perfect_roots_and_symbolic_otherwise() {
        let settings = Settings::default();
        // Measured on the device: exact, with no approximate dot.
        assert_eq!(shown("8^(1/3)", &settings), "2");
        assert_eq!(shown("8^(2/3)", &settings), "4");
        assert_eq!(shown("8^(-1/3)", &settings), "1/2");
        assert_eq!(shown("(-8)^(1/3)", &settings), "-2");
        // Q3: the device prints `2^(1/3)` as a power; we print the keypad's
        // radical glyph on purpose. What matters here is that it stays symbolic.
        assert_eq!(shown("2^(1/3)", &settings), "∛2");
        assert_eq!(shown("2^(1/4)", &settings), "∜2");
        assert_eq!(shown("2^(1/5)", &settings), "⁵√2");
        assert_eq!(shown("2^(1/3)+1", &settings), "∛2 + 1");
        // Q3: the glyphs are typeable and evaluate like the power they stand for.
        assert_eq!(shown("∛8", &settings), "2");
        assert_eq!(shown("∜16", &settings), "2");
        assert_eq!(shown("⁵√32", &settings), "2");
        assert_eq!(shown("∛(-8)", &settings), "-2");
        assert_eq!(shown("∛2", &settings), "∛2");
        assert_eq!(shown("∛8+1", &settings), "3");
        // A degree has to be a whole number of at least two.
        assert_eq!(
            evaluate_str("nthRoot(1, 8)", &settings),
            Err(EvalError::Math(MathError::Domain))
        );
        // A zero base still refuses a negative exponent instead of panicking.
        assert_eq!(
            evaluate_str("0^(-1/3)", &settings),
            Err(EvalError::Math(MathError::DivisionByZero))
        );
    }

    #[test]
    fn the_device_helpers_keep_their_measured_conventions() {
        let settings = Settings::default();
        // Measured: a truth value, not `1`/`0`.
        assert_eq!(shown("isPrime(2)", &settings), "true");
        assert_eq!(shown("isPrime(1)", &settings), "false");
        assert_eq!(shown("isPrime(-7)", &settings), "false");
        // Measured: 1-based and inclusive, and 0 is an argument error.
        assert_eq!(shown("sum({1,2,3},2)", &settings), "5");
        assert_eq!(shown("sum({1,2,3},2,3)", &settings), "5");
        assert_eq!(shown("product({1,2,3},2)", &settings), "6");
        assert_eq!(shown("cumSum({1,2,3})", &settings), "{1, 3, 6}");
        assert_eq!(
            evaluate_str("sum({1,2,3},0,2)", &settings)
                .unwrap_err()
                .to_string(),
            "\"Error: Domain error\""
        );
        // Measured: `mRowAdd` changes its **second** index.
        assert_eq!(shown("mRow(2,[1,2;3,4],1)", &settings), "[2, 4; 3, 4]");
        assert_eq!(shown("mRowAdd(2,[1,2;3,4],1,2)", &settings), "[1, 2; 5, 8]");
        assert_eq!(
            shown("subMat([1,2,3;4,5,6],1,2,3)", &settings),
            "[2, 3; 5, 6]"
        );
        assert_eq!(shown("rowNorm([1,-2;3,4])", &settings), "7");
        // Past the trial-division bound we decline instead of guessing.
        assert_eq!(
            evaluate_str("isPrime(1000000000039)", &settings)
                .unwrap_err()
                .to_string(),
            "\"Error: Domain error\""
        );
        // A row past the matrix is a domain error, never a panic — measured, the
        // same refusal the device gives for a list index of 0.
        assert_eq!(
            evaluate_str("mRow(2,[1,2;3,4],3)", &settings)
                .unwrap_err()
                .to_string(),
            "\"Error: Domain error\""
        );
        // Measured: an end before its start is swapped, not refused.
        assert_eq!(
            shown("subMat([1,2;3,4],2,2,1,1)", &settings),
            "[1, 2; 3, 4]"
        );
        // A truth value has no decimal form, so Approximate keeps it as it is.
        let approximate = Settings::approximate();
        assert_eq!(shown("isPrime(2)", &approximate), "true");
        assert_eq!(shown("isPrime(9)", &approximate), "false");
        // Measured: the `countIf`/`sumIf` criterion is a **value**, compared by
        // equality — there is no comparison-string language to support.
        assert_eq!(shown("countIf({1,2,3},2)", &settings), "1");
        assert_eq!(shown("countIf({1,2,2},2)", &settings), "2");
        assert_eq!(shown("countIf({1,2,3},9)", &settings), "0");
        assert_eq!(shown("sumIf({1,2,3},2)", &settings), "2");
        assert_eq!(shown("sumIf({1,2,3},2,{10,20,30})", &settings), "20");
        assert_eq!(shown("sumIf({1,2,2},9,{10,20,30})", &settings), "0");
    }

    #[test]
    fn tangent_poles_are_undefined() {
        let settings = Settings::degrees();
        for input in ["tan(90)", "tan(270)", "tan(450)", "tan(-90)"] {
            assert_eq!(
                evaluate_str(input, &settings),
                Err(EvalError::Math(MathError::Domain)),
                "{input}"
            );
        }
    }

    #[test]
    fn gradians_normalize_to_degrees() {
        let settings = Settings {
            angle: AngleUnit::Gradian,
            ..Settings::default()
        };
        // 100 gradians is a quarter turn.
        assert_eq!(shown("sin(100)", &settings), "1");
        assert_eq!(shown("sin(300)", &settings), "-1");
        assert_eq!(shown("sin(200)", &settings), "0");
        assert_eq!(shown("cos(200)", &settings), "-1");
    }

    #[test]
    fn an_approximate_zero_keeps_its_dot() {
        let settings = Settings::default();
        // A zero that came from decimals keeps the dot the device prints.
        assert_eq!(shown("sin(1.5-1.5)", &settings), "0.");
        // An exact zero stays exact, and pi^0 is exactly one.
        assert_eq!(shown("sin(0)", &settings), "0");
        assert_eq!(shown("pi^0", &settings), "1");
    }

    #[test]
    fn approximate_mode_forces_decimals() {
        let settings = Settings::approximate();
        assert_eq!(shown("1/3", &settings), "0.333333333333");
        assert_eq!(shown("2+2", &settings), "4.");
    }

    #[test]
    fn division_by_zero_is_reported() {
        let settings = Settings::default();
        assert_eq!(
            evaluate_str("1/0", &settings),
            Err(EvalError::Math(MathError::DivisionByZero))
        );
    }

    #[test]
    fn fix_and_sci_apply_to_approximations() {
        let settings = Settings {
            mode: NumberMode::Approximate,
            float: FloatMode::Fix(2),
            ..Settings::default()
        };
        assert_eq!(shown("pi", &settings), "3.14");

        let settings = Settings {
            mode: NumberMode::Approximate,
            float: FloatMode::Sci(3),
            ..Settings::default()
        };
        assert_eq!(shown("pi", &settings), "3.142E0");
    }

    #[test]
    fn symbols_are_printed_where_the_device_prints_them() {
        let pi = format(&Number::symbolic(Expr::pi()), &Settings::default());
        let root2 = format(
            &Number::symbolic(Expr::square_root(Expr::integer(2))),
            &Settings::default(),
        );

        let auto = Settings::default();
        assert_eq!(shown("pi", &auto), pi);
        assert_eq!(shown("sqrt(2)", &auto), root2);
        assert_eq!(shown("sqrt(16)", &auto), "4");

        let exact = Settings {
            mode: NumberMode::Exact,
            ..Settings::default()
        };
        assert_eq!(shown("2^0.5", &exact), root2);

        // Approximate is the one mode that turns them into decimals.
        let approximate = Settings::approximate();
        assert_eq!(shown("sqrt(2)", &approximate), "1.41421356237");
        assert_eq!(shown("pi", &approximate), "3.14159265359");
    }

    #[test]
    fn the_library_answers_and_stays_exact_where_it_can() {
        let exact = Settings::default();
        assert_eq!(shown("factorial(5)", &exact), "120");
        assert_eq!(shown("factorial(0)", &exact), "1");
        assert_eq!(shown("gcd(12,18)", &exact), "6");
        assert_eq!(shown("lcm(4,6)", &exact), "12");
        assert_eq!(shown("mod(7,3)", &exact), "1");
        assert_eq!(shown("mod(-7,3)", &exact), "2");
        assert_eq!(shown("nCr(5,2)", &exact), "10");
        assert_eq!(shown("nPr(5,2)", &exact), "20");
        assert_eq!(shown("floor(7/2)", &exact), "3");
        assert_eq!(shown("ceil(7/2)", &exact), "4");
        // Measured: one-argument round goes to the display digits, two-argument
        // round is the half-away-from-zero integer one.
        assert_eq!(shown("round(5/2)", &exact), "2.5");
        assert_eq!(shown("round(5/2, 0)", &exact), "3");
        assert_eq!(shown("sign(-3)", &exact), "-1");
        assert_eq!(shown("max(1,7,3)", &exact), "7");
        assert_eq!(shown("min(1,7,3)", &exact), "1");
    }

    #[test]
    fn transcendental_functions_answer_decimals() {
        let exact = Settings::default();
        assert_eq!(shown("log(100)", &exact), "2.");
        assert_eq!(shown("log(8,2)", &exact), "3.");
        assert_eq!(shown("exp(0)", &exact), "1.");
        assert_eq!(shown("sinh(0)", &exact), "0.");
        assert_eq!(shown("ln(2)", &exact), "0.69314718056");
        // `e` is a symbol in Auto mode, so `ln(e)` waits for the CAS to simplify.
        assert_eq!(shown("ln(e)", &exact), "ln(e)");
        let approximate = Settings::approximate();
        assert_eq!(shown("ln(e)", &approximate), "1.");
    }

    #[test]
    fn inverse_trigonometry_follows_the_angle_unit() {
        // Measured 2026-12-05: an **exact** argument answers an exact angle in every
        // unit — `90`, `100`, `π/2` — and only an approximate literal keeps the dot.
        let radians = Settings::default();
        assert_eq!(shown("arcsin(1)", &radians), "π / 2");
        assert_eq!(shown("arcsin(1/2)", &radians), "π / 6");
        let degrees = Settings::degrees();
        assert_eq!(shown("arcsin(1)", &degrees), "90");
        assert_eq!(shown("arcsin(0.5)", &degrees), "30.");
        let gradians = Settings {
            angle: AngleUnit::Gradian,
            ..Settings::default()
        };
        assert_eq!(shown("arcsin(1)", &gradians), "100");
    }

    #[test]
    fn complex_answers_need_the_complex_format() {
        // Measured: Real format refuses a non-real answer.
        let real = Settings::default();
        assert_eq!(evaluate_str("sqrt(-1)", &real), Err(EvalError::NonReal));

        let rectangular = Settings {
            complex: ComplexFormat::Rectangular,
            ..Settings::default()
        };
        assert_eq!(shown("sqrt(-1)", &rectangular), "i");
        assert_eq!(shown("i^2", &rectangular), "-1");
        assert_eq!(shown("(3+4i)+(1-4i)", &rectangular), "4");
        assert_eq!(shown("conj(3+4i)", &rectangular), "3 - 4i");
        assert_eq!(shown("real(3+4i)", &rectangular), "3");
        assert_eq!(shown("imag(3+4i)", &rectangular), "4");
        assert_eq!(shown("abs(3+4i)", &rectangular), "5");
    }

    #[test]
    fn rounding_answers_a_whole_number_for_a_decimal() {
        // Measured on the device: the answer rounds *and keeps the dot*, so
        // `floor(1.2)` is `1.` while `floor(3/2)` is an exact `1`.
        let settings = Settings::default();
        assert_eq!(shown("floor(1.2)", &settings), "1.");
        assert_eq!(shown("ceiling(1.2)", &settings), "2.");
        assert_eq!(shown("floor(-1.2)", &settings), "-2.");
        assert_eq!(shown("ceiling(-1.2)", &settings), "-1.");
        assert_eq!(shown("floor(3/2)", &settings), "1");
        assert_eq!(shown("floor(0.1+0.2)", &settings), "0.");
    }

    #[test]
    fn round_is_display_rounding_until_it_is_given_digits() {
        // Measured with Float6 on the device: `round(2.5)` is `2.5`,
        // `round(1.23456789)` is `1.23457`, `round(2)` is `2.`; it is
        // `round(2.5, 0)` that answers `3.`.
        let float6 = Settings {
            float: FloatMode::Float(6),
            ..Settings::default()
        };
        assert_eq!(shown("round(2.5)", &float6), "2.5");
        assert_eq!(shown("round(1.23456789)", &float6), "1.23457");
        assert_eq!(shown("round(2)", &float6), "2.");
        assert_eq!(shown("round(2.5, 0)", &float6), "3.");
        assert_eq!(shown("round(1.23456789, 2)", &float6), "1.23");
    }

    #[test]
    fn the_tvm_solvers_share_one_convention_and_invert_each_other() {
        // Measured: tvmPmt(360, 6, 200000, 0, 12, 12) is -1199.1 on the device at
        // Float6 -- cash that arrives is positive, so the payment is negative.
        let float6 = Settings {
            float: FloatMode::Float(6),
            ..Settings::default()
        };
        assert_eq!(
            shown("tvmPmt(360, 6, 200000, 0, 12, 12)", &float6),
            "-1199.1"
        );
        assert_eq!(
            shown("tvmPmt(360, 6, -200000, 0, 12, 12)", &float6),
            "1199.1"
        );

        // Each solver undoes the payment it was given.
        let twelve = Settings::default();
        let payment = evaluate_str("tvmPmt(360, 6, 200000, 0, 12, 12)", &twelve)
            .expect("a payment")
            .to_f64();
        let close = |input: &str, want: f64| {
            let got = evaluate_str(input, &twelve).expect("a value").to_f64();
            assert!((got - want).abs() < 1e-6, "{input} -> {got}, wanted {want}");
        };
        close(&format!("tvmN(6, 200000, {payment}, 0, 12)"), 360.0);
        close(&format!("tvmI(360, 200000, {payment}, 0, 12)"), 6.0);
        close(&format!("tvmPV(360, 6, {payment}, 0, 12)"), 200_000.0);
        close(&format!("tvmFV(360, 6, 200000, {payment}, 12)"), 0.0);
    }

    #[test]
    fn every_function_is_named_in_the_coverage_matrix() {
        // The P2 gate says nothing may be silently missing: the matrix must name
        // every registered function.
        let matrix = include_str!("../../../docs/spec/functions.md");
        // A bare substring is not enough: "regularized gamma" in prose once hid
        // `gamma` having no row of its own. The row form is the backticked name.
        let missing: Vec<&str> = FUNCTIONS
            .iter()
            .map(|entry| entry.name)
            .filter(|name| !matrix.contains(&format!("`{name}`")))
            .collect();
        assert!(
            missing.is_empty(),
            "add these to docs/spec/functions.md: {missing:?}"
        );
    }

    #[test]
    fn every_name_is_either_catalogued_or_explained() {
        // The device's own catalog is the authority for names. A name of ours that
        // is not in it must at least be recorded as an alias in catalog-status.md,
        // so an undocumented spelling is never silent either.
        let catalog = include_str!("../../../fixtures/oracle/catalog.txt");
        let aliases = include_str!("../../../docs/spec/catalog-status.md");
        let unexplained: Vec<&str> = FUNCTIONS
            .iter()
            .map(|entry| entry.name)
            .filter(|name| {
                !catalog
                    .lines()
                    .any(|line| line.split_once('\t').is_some_and(|(key, _)| key == *name))
                    && !aliases.contains(&format!("`{name}`"))
            })
            .collect();
        assert!(
            unexplained.is_empty(),
            "catalogued name, or a row in docs/spec/catalog-status.md: {unexplained:?}"
        );
    }

    #[test]
    fn the_device_spellings_answer_what_the_aliases_did() {
        let settings = Settings::degrees();
        assert_eq!(
            shown("ceiling(1.2)", &settings),
            shown("ceil(1.2)", &settings)
        );
        assert_eq!(
            shown("stDevSamp({1,2,3,4})", &settings),
            shown("stdev({1,2,3,4})", &settings)
        );
        assert_eq!(shown("SortA({3,1,2})", &settings), "{1, 2, 3}");
        assert_eq!(shown("varSamp({1,2,3,4})", &settings), "5/3");
        assert_eq!(
            shown("invt(0.975, 10)", &settings),
            shown("invT(0.975, 10)", &settings)
        );
        assert_eq!(
            shown("poissPdf(3, 2)", &settings),
            shown("poissonPdf(3, 2)", &settings)
        );
    }

    #[test]
    fn lists_sort_augment_and_fit() {
        let settings = Settings::default();
        assert_eq!(shown("sortA({3,1,2})", &settings), "{1, 2, 3}");
        assert_eq!(shown("augment({1,2},{3})", &settings), "{1, 2, 3}");
        // A perfect line: slope 2, intercept 1, r² = 1.
        assert_eq!(shown("LinReg({1,2,3},{3,5,7})", &settings), "{2., 1., 1.}");
        // y = x² through three points.
        assert_eq!(shown("QuadReg({0,1,2},{0,1,4})", &settings), "{1., 0., 0.}");
        // y = 3·2^x.
        assert_eq!(shown("ExpReg({0,1,2},{3,6,12})", &settings), "{3., 2.}");
        assert!(matches!(
            evaluate_str("LinReg({1,1},{1,2})", &settings),
            Err(EvalError::Math(MathError::Domain))
        ));
    }

    #[test]
    fn distributions_answer_decimals() {
        let settings = Settings::default();
        assert_eq!(shown("normPdf(0)", &settings), "0.398942280401");
        assert_eq!(shown("normCdf(0)", &settings), "0.5");
        assert_eq!(shown("normCdf(1.96)", &settings), "0.975002104852");
        assert_eq!(shown("binomPdf(3,0.5,5)", &settings), "0.3125");
        assert_eq!(shown("chi2Cdf(7.815,3)", &settings), "0.950006097025");
        assert_eq!(shown("tcdf(2.228,10)", &settings), "0.974994114091");
        assert!(matches!(
            evaluate_str("normCdf(0,1,0,0)", &settings),
            Err(EvalError::Math(MathError::Domain))
        ));
    }

    #[test]
    fn matrices_answer_determinants_and_elimination() {
        let settings = Settings::default();
        assert_eq!(shown("[1,2;3,4]", &settings), "[1, 2; 3, 4]");
        // Exact while every entry is exact.
        assert_eq!(shown("det([1,2;3,4])", &settings), "-2");
        assert_eq!(shown("det([2,0;0,3])", &settings), "6");
        assert_eq!(shown("transpose([1,2;3,4])", &settings), "[1, 3; 2, 4]");
        assert_eq!(shown("dim([1,2,3;4,5,6])", &settings), "{2, 3}");
        assert_eq!(shown("identity(2)", &settings), "[1, 0; 0, 1]");
        // Elimination goes through floats, as the device's display shows.
        assert_eq!(shown("rref([1,2;3,4])", &settings), "[1., 0.; 0., 1.]");
        assert_eq!(shown("inv([1,2;3,4])", &settings), "[-2., 1.; 1.5, -0.5]");
        assert_eq!(shown("det([1,2;2,4])", &settings), "0");
        assert!(matches!(
            evaluate_str("det(3)", &settings),
            Err(EvalError::NotAMatrix(_))
        ));
        assert!(matches!(
            evaluate_str("inv([1,2;2,4])", &settings),
            Err(EvalError::Math(MathError::Domain))
        ));
    }

    #[test]
    fn units_convert_by_dimension() {
        let settings = Settings::default();
        // A unit is a value; arithmetic combines and converts it.
        // Measured: the device separates the number from its unit with `·`.
        assert_eq!(shown("10_m", &settings), "10·_m");
        assert_eq!(shown("10_m + 5_m", &settings), "15·_m");
        // The answer is in the left operand's unit, as the device converts.
        assert_eq!(shown("10_ft + 1_m", &settings), "13.280839895·_ft");
        assert_eq!(shown("1_m + 10_ft", &settings), "4.048·_m");
        assert_eq!(shown("10_m - 2_m", &settings), "8·_m");
        assert_eq!(shown("2_m * 3_s", &settings), "6·_m·_s");
        // Implied multiplication binds with `/` left to right, as measured, so a
        // compound divisor needs its parentheses.
        assert_eq!(shown("10_m / (2_s)", &settings), "5·_m/_s");
        assert_eq!(shown("1_hr", &settings), "1·_hr");
        // An hour is 60 minutes exactly, but the conversion goes through a float.
        assert_eq!(shown("60_min + 1_hr", &settings), "120.·_min");
        // Unlike dimensions are refused rather than silently added.
        assert!(evaluate_str("1_m + 1_s", &settings).is_err());
        assert!(matches!(
            evaluate_str("1_banana", &settings),
            Err(EvalError::UnknownUnit(_))
        ));
    }

    #[test]
    fn lists_aggregate_exactly_where_they_can() {
        let settings = Settings::default();
        assert_eq!(shown("{1,2,3}", &settings), "{1, 2, 3}");
        assert_eq!(shown("sum({1,2,3})", &settings), "6");
        assert_eq!(shown("product({2,3,4})", &settings), "24");
        assert_eq!(shown("dim({1,2,3})", &settings), "3");
        assert_eq!(shown("mean({1,2,3,4})", &settings), "5/2");
        assert_eq!(shown("median({1,2,9})", &settings), "2");
        assert_eq!(shown("median({1,2,3,4})", &settings), "5/2");
        assert_eq!(shown("{1,2}+{3,4}", &settings), "{4, 6}");
        // Measured: the sample deviation is `√15/3`, a radical, not a decimal.
        assert_eq!(shown("stdev({1,2,3,4})", &settings), "√15 / 3");
        assert!(matches!(
            evaluate_str("sum(3)", &settings),
            Err(EvalError::NotAList(_))
        ));
    }

    #[test]
    fn impossible_arguments_are_refused() {
        let settings = Settings::default();
        assert_eq!(
            evaluate_str("ln(0)", &settings),
            Err(EvalError::Math(MathError::Domain))
        );
        assert_eq!(
            evaluate_str("arcsin(2)", &settings),
            Err(EvalError::Math(MathError::Domain))
        );
        assert_eq!(
            evaluate_str("factorial(1.5)", &settings),
            Err(EvalError::NotAWholeNumber("factorial".into()))
        );
        assert!(matches!(
            evaluate_str("nope(1)", &settings),
            Err(EvalError::UnknownFunction(_))
        ));
    }

    #[test]
    fn unknown_names_and_functions_are_reported() {
        let settings = Settings::default();
        assert!(matches!(
            evaluate_str("nope(1)", &settings),
            Err(EvalError::UnknownFunction(_))
        ));
        assert!(matches!(
            evaluate_str("x+1", &settings),
            Err(EvalError::UnknownName(_))
        ));
    }
}
