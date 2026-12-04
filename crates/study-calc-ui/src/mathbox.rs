//! Turning an expression into the shape the device draws.
//!
//! The device does not print `1/3` — it stacks a numerator over a bar over a
//! denominator, lifts exponents, and hangs a vinculum off a radical sign. This
//! module is the *shape* of that: [`Expr`] in, a [`MathBox`] tree out, and the shell
//! turns the tree into views.
//!
//! It is a tree rather than a string builder for one reason: the shape is testable.
//! `fraction(1, 3)` is a fact a test can assert; "the text contains a slash" is not.
//!
//! ## What is 2D and what is not
//!
//! Stacks, so the entry line and the history read like the device:
//!
//! | Written | Drawn |
//! | --- | --- |
//! | `a/b` | numerator over bar over denominator |
//! | `a^b` | `a` with `b` raised |
//! | `√a` | radical sign with a bar over `a` |
//! | `∛a`, `ⁿ√a` | the same, with the degree in the sign's notch |
//!
//! Everything else stays a row: `+ − × ÷`, function calls, lists, matrices.

use study_calc_parse::{BinOp, Expr, Literal};

/// A piece of the layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MathBox {
    /// A run of text at the current size.
    Sym(String),
    /// Things side by side, centred on their middles.
    Row(Vec<MathBox>),
    /// A stacked fraction.
    Fraction(Box<MathBox>, Box<MathBox>),
    /// A base with a raised exponent.
    Power(Box<MathBox>, Box<MathBox>),
    /// A radical, with the degree when it is not a square root.
    Radical {
        /// `None` for `√`; `Some(n)` for `∛`, `ⁿ√`.
        degree: Option<Box<MathBox>>,
        /// What is under the bar.
        radicand: Box<MathBox>,
    },
    /// Parenthesised, which the device draws taller than the text.
    Group(Box<MathBox>),
}

impl MathBox {
    /// How many text rows tall this box is: 1 for a symbol, 3 for a fraction.
    ///
    /// A test can then say "the fraction is three rows" without a renderer, and the
    /// shell can grow a row's line height from it.
    #[must_use]
    pub fn rows(&self) -> u32 {
        match self {
            MathBox::Sym(_) => 1,
            MathBox::Row(items) => items.iter().map(MathBox::rows).max().unwrap_or(0),
            // Numerator, bar, denominator.
            MathBox::Fraction(numerator, denominator) => numerator.rows() + 1 + denominator.rows(),
            // An exponent sits above the base's middle, but not a whole row above it.
            MathBox::Power(base, exponent) => base.rows().max(exponent.rows() + 1),
            MathBox::Radical { degree, radicand } => {
                let sign = degree.as_ref().map_or(1, |degree| degree.rows());
                radicand.rows().max(sign)
            }
            MathBox::Group(inner) => inner.rows(),
        }
    }

    /// The box as plain text, for a test or a copy-paste: what the device would show
    /// if it could not stack.
    #[must_use]
    pub fn linear(&self) -> String {
        match self {
            MathBox::Sym(text) => text.clone(),
            MathBox::Row(items) => items.iter().map(MathBox::linear).collect(),
            MathBox::Fraction(numerator, denominator) => {
                format!("({})/({})", numerator.linear(), denominator.linear())
            }
            MathBox::Power(base, exponent) => {
                format!("{}^{}", base.linear(), exponent.linear())
            }
            MathBox::Radical { degree, radicand } => match degree {
                Some(degree) => format!("{}√({})", degree.linear(), radicand.linear()),
                None => format!("√({})", radicand.linear()),
            },
            MathBox::Group(inner) => format!("({})", inner.linear()),
        }
    }
}

/// The layout of `expression`.
#[must_use]
pub fn layout(expression: &Expr) -> MathBox {
    match expression {
        Expr::Literal(literal) => MathBox::Sym(literal_text(literal)),
        Expr::Name(name) => MathBox::Sym(name.clone()),
        Expr::Neg(inner) => MathBox::Row(vec![MathBox::Sym("−".to_string()), layout(inner)]),
        Expr::Bin(operation, left, right) => binary(*operation, left, right),
        Expr::Call(name, arguments) => call(name, arguments),
        Expr::List(items) => {
            let mut boxes = vec![MathBox::Sym("{".to_string())];
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    boxes.push(MathBox::Sym(", ".to_string()));
                }
                boxes.push(layout(item));
            }
            boxes.push(MathBox::Sym("}".to_string()));
            MathBox::Row(boxes)
        }
        Expr::Matrix(rows) => {
            let mut boxes = vec![MathBox::Sym("[".to_string())];
            for (index, row) in rows.iter().enumerate() {
                if index > 0 {
                    boxes.push(MathBox::Sym("; ".to_string()));
                }
                for (column, cell) in row.iter().enumerate() {
                    if column > 0 {
                        boxes.push(MathBox::Sym(", ".to_string()));
                    }
                    boxes.push(layout(cell));
                }
            }
            boxes.push(MathBox::Sym("]".to_string()));
            MathBox::Row(boxes)
        }
    }
}

/// The layout of a whole entry line, store sign included.
///
/// `parse` folds `3 → x` into a product, which is right for evaluating and wrong for
/// showing: the device draws the store sign. This keeps it.
#[must_use]
pub fn layout_entry(input: &str) -> Option<MathBox> {
    let (expression, target) = study_calc_parse::parse_statement(input).ok()?;
    let value = layout(&expression);
    Some(match target {
        Some(name) => MathBox::Row(vec![
            value,
            MathBox::Sym(" → ".to_string()),
            MathBox::Sym(name),
        ]),
        None => value,
    })
}

/// The two shapes that stack, and the rows that do not.
fn binary(operation: BinOp, left: &Expr, right: &Expr) -> MathBox {
    match operation {
        BinOp::Div => MathBox::Fraction(Box::new(layout(left)), Box::new(layout(right))),
        BinOp::Pow => MathBox::Power(Box::new(layout(left)), Box::new(layout(right))),
        BinOp::Add | BinOp::Sub | BinOp::Mul => MathBox::Row(vec![
            layout(left),
            // The device separates the sign with a space: `2 × 3`.
            MathBox::Sym(format!(" {} ", sign(operation))),
            layout(right),
        ]),
    }
}

/// A call: the radical ones stack, the rest are a name and a bracket.
fn call(name: &str, arguments: &[Expr]) -> MathBox {
    match (name, arguments) {
        // `sqrt(x)` is the radical sign with a bar; `nthRoot(n, x)` puts the degree
        // in the sign's notch.
        ("sqrt", [inner]) => MathBox::Radical {
            degree: None,
            radicand: Box::new(layout(inner)),
        },
        ("nthRoot", [degree, inner]) => MathBox::Radical {
            degree: Some(Box::new(layout(degree))),
            radicand: Box::new(layout(inner)),
        },
        _ => {
            let mut boxes = vec![MathBox::Sym(format!("{name}("))];
            for (index, argument) in arguments.iter().enumerate() {
                if index > 0 {
                    boxes.push(MathBox::Sym(", ".to_string()));
                }
                boxes.push(layout(argument));
            }
            boxes.push(MathBox::Sym(")".to_string()));
            MathBox::Row(boxes)
        }
    }
}

/// The glyph the device prints for an operator, which is not always the one the
/// parser reads.
fn sign(operation: BinOp) -> char {
    match operation {
        BinOp::Add => '+',
        BinOp::Sub => '−',
        BinOp::Mul => '×',
        BinOp::Div => '÷',
        BinOp::Pow => '^',
    }
}

/// A literal as it is written on the keypad.
fn literal_text(literal: &Literal) -> String {
    match literal {
        Literal::Integer(digits) => digits.to_string(),
        Literal::Decimal(text) => text.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use study_calc_parse::parse;

    fn boxed(input: &str) -> MathBox {
        layout(&parse(input).expect("parses"))
    }

    #[test]
    fn a_division_is_stacked() {
        assert_eq!(
            boxed("1/3"),
            MathBox::Fraction(
                Box::new(MathBox::Sym("1".to_string())),
                Box::new(MathBox::Sym("3".to_string()))
            )
        );
        // Three rows: numerator, the bar, the denominator.
        assert_eq!(boxed("1/3").rows(), 3);
    }

    #[test]
    fn a_power_lifts_its_exponent() {
        assert_eq!(
            boxed("x^2"),
            MathBox::Power(
                Box::new(MathBox::Sym("x".to_string())),
                Box::new(MathBox::Sym("2".to_string()))
            )
        );
        assert_eq!(boxed("x^2").rows(), 2);
    }

    #[test]
    fn a_square_root_hangs_a_bar_over_its_argument() {
        assert_eq!(
            boxed("sqrt(2)"),
            MathBox::Radical {
                degree: None,
                radicand: Box::new(MathBox::Sym("2".to_string()))
            }
        );
        // A degree goes in the notch.
        let cube = boxed("nthRoot(3, 2)");
        assert!(matches!(
            cube,
            MathBox::Radical {
                degree: Some(_),
                ..
            }
        ));
    }

    #[test]
    fn sums_and_products_stay_rows() {
        assert_eq!(
            boxed("1+2"),
            MathBox::Row(vec![
                MathBox::Sym("1".to_string()),
                MathBox::Sym(" + ".to_string()),
                MathBox::Sym("2".to_string()),
            ])
        );
        assert_eq!(boxed("2*3").linear(), "2 × 3");
    }

    #[test]
    fn a_nested_expression_keeps_its_shape() {
        // `(1/3)^2` is a power whose base is a fraction.
        let boxed = boxed("(1/3)^2");
        let MathBox::Power(base, _) = &boxed else {
            panic!("expected a power, got {boxed:?}");
        };
        assert!(matches!(base.as_ref(), MathBox::Fraction(_, _)));
        // Two rows of exponent over three rows of fraction.
        assert_eq!(boxed.rows(), 3);
    }

    #[test]
    fn a_negative_sign_is_a_row_of_its_own() {
        assert_eq!(boxed("-5").linear(), "−5");
    }

    #[test]
    fn lists_and_matrices_keep_their_delimiters() {
        assert_eq!(boxed("{1,2}").linear(), "{1, 2}");
        assert_eq!(boxed("[1,2;3,4]").linear(), "[1, 2; 3, 4]");
    }

    #[test]
    fn a_call_that_is_not_a_radical_stays_inline() {
        assert_eq!(boxed("sin(x)").linear(), "sin(x)");
        assert_eq!(boxed("max(1,2)").linear(), "max(1, 2)");
    }

    #[test]
    fn a_store_shows_its_own_sign() {
        // The device draws `3 → x`, not the product the evaluator folds it into.
        assert_eq!(layout_entry("3 → x").expect("parses").linear(), "3 → x");
        assert_eq!(layout_entry(":=x 3").expect("parses").linear(), "3 → x");
        // A line with no store is just its value.
        assert_eq!(layout_entry("1+2").expect("parses").linear(), "1 + 2");
    }

    #[test]
    fn every_shape_is_reachable_from_typed_text() {
        // A guard that the four stacked shapes can actually be produced by the
        // grammar, rather than only by hand-built trees.
        assert!(matches!(boxed("1/2"), MathBox::Fraction(_, _)));
        assert!(matches!(boxed("x^2"), MathBox::Power(_, _)));
        assert!(matches!(boxed("sqrt(2)"), MathBox::Radical { .. }));
        assert!(matches!(boxed("1+2"), MathBox::Row(_)));
    }
}
