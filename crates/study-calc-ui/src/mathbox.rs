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

use study_calc_keypad::BOX;
use study_calc_parse::{BinOp, Expr, Literal};

/// The grammar's name for a box the line has, so a line the keypad has not
/// finished can still be parsed and laid out.
///
/// shortcut: a variable the user names `_s` would draw as a box; give the parser a
/// box atom of its own if that ever matters.
const SLOT: &str = "_s";

/// The grammar's name for a box the *picture* invents: a side of an operator the
/// line has not given a value. It draws like a box but there is nothing in the line
/// to click, so it is not a [`MathBox::Slot`].
const BLANK: &str = "_b";

/// The grammar's name for the caret, while a line is cut in two around it. It is
/// replaced before anything is drawn; on its own it is never maths.
const HERE: &str = "_k";

/// A piece of the layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MathBox {
    /// A run of text at the current size.
    Sym(String),
    /// An empty box the line has: a template's blank, which a click can fill.
    Slot,
    /// An empty box the picture invents for an operator side that has no value
    /// yet. It is drawn the same, and it is not a place in the line.
    Blank,
    /// The caret, standing in the maths rather than beside it: `√(0|)` puts it under
    /// the bar, where the next character will land. The shell draws it as the block
    /// caret, and it is not maths.
    Caret,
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
            MathBox::Slot | MathBox::Blank | MathBox::Caret => 1,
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
            MathBox::Slot | MathBox::Blank => BOX.to_string(),
            MathBox::Caret => "|".to_string(),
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
        // A box is not a value: it is a template's blank, and it draws as one.
        Expr::Name(name) if name == SLOT => MathBox::Slot,
        Expr::Name(name) if name == BLANK => MathBox::Blank,
        Expr::Name(name) if name == HERE => MathBox::Caret,
        Expr::Name(name) => MathBox::Sym(name.clone()),
        Expr::Neg(inner) => MathBox::Row(vec![MathBox::Sym("−".to_string()), layout(inner)]),
        Expr::Bin(operation, left, right) => binary(*operation, left, right),
        Expr::Call(name, arguments) => call(name, arguments),
        Expr::List(items) => {
            let mut boxes = vec![MathBox::Sym("{".to_string())];
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    // The device writes a list tight: `{1,2,4}`.
                    boxes.push(MathBox::Sym(",".to_string()));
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
                    boxes.push(MathBox::Sym(";".to_string()));
                }
                for (column, cell) in row.iter().enumerate() {
                    if column > 0 {
                        // The device writes a list tight: `{1,2,4}`.
                    boxes.push(MathBox::Sym(",".to_string()));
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
///
/// A line the keypad has not finished still draws: a box is a box, and the sides of
/// an operator that have no value yet are boxes too.
#[must_use]
pub fn layout_entry(input: &str) -> Option<MathBox> {
    let text = slotted(input);
    parse_entry(&text).or_else(|| parse_entry(&pending(&text)))
}

fn parse_entry(text: &str) -> Option<MathBox> {
    let (expression, target) = study_calc_parse::parse_statement(text).ok()?;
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

/// The line with its boxes spelled so the grammar can read them.
///
/// A box before a radical is the degree it has not been given yet, which the
/// grammar knows as `⁰√`; every other box is [`SLOT`].
fn slotted(input: &str) -> String {
    let glyphs: Vec<char> = input.chars().collect();
    let mut text = String::with_capacity(input.len());
    for (index, glyph) in glyphs.iter().enumerate() {
        match (glyph, glyphs.get(index + 1)) {
            (&BOX, Some('√')) => text.push('⁰'),
            (&BOX, _) => text.push_str(SLOT),
            (glyph, _) => text.push(*glyph),
        }
    }
    text
}

/// An unfinished line as the device draws it: the brackets a template has not
/// closed yet, and a box on every side of an operator that has no value.
fn pending(text: &str) -> String {
    let mut text = closed(text);
    while text.contains("()") {
        text = text.replace("()", &format!("({BLANK})"));
    }
    boxes(&text)
}

/// `√(2+3` as `√(2+3)`: unclosed brackets are closed for the picture only.
fn closed(text: &str) -> String {
    let mut text = text.to_string();
    let mut open = Vec::new();
    for glyph in text.chars() {
        match glyph {
            '(' | '[' | '{' => open.push(glyph),
            ')' | ']' | '}' => {
                open.pop();
            }
            _ => {}
        }
    }
    for opener in open.iter().rev() {
        text.push(match opener {
            '(' => ')',
            '[' => ']',
            _ => '}',
        });
    }
    text
}

/// A box wherever an operator has no right side yet: `2+` is `2+◻` on the device,
/// and `xⁿ` on an empty line is `◻^◻`.
fn boxes(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + SLOT.len());
    for glyph in text.chars() {
        if matches!(glyph, ')' | ']' | '}') && out.chars().last().is_some_and(wants_value) {
            out.push_str(BLANK);
        }
        out.push(glyph);
    }
    if out.chars().last().is_some_and(wants_value) {
        out.push_str(BLANK);
    }
    // `◻/◻`: a fraction with no numerator is still a fraction.
    if out.starts_with(['^', '/', '×', '÷']) {
        out.insert_str(0, BLANK);
    }
    out
}

/// Whether an operator needs a value on its right.
fn wants_value(glyph: char) -> bool {
    matches!(glyph, '+' | '-' | '−' | '×' | '÷' | '/' | '^' | ',')
}

/// The line laid out with the caret drawn where it is, inside the shape that holds
/// it: `3√(0|)` keeps its radical and its bar, and the caret sits under the bar where
/// the next character will land.
///
/// The shape it cuts is the innermost bracket holding the caret, or — with no bracket
/// around it — the value the caret stands in, which is what puts a caret in a
/// fraction's numerator or denominator.
///
/// `None` when what is on either side of the caret makes no maths: the caller then
/// has the caret-at-the-end shape to fall back on.
#[must_use]
pub fn layout_caret(input: &str, at: usize) -> Option<MathBox> {
    let (start, end) = innermost_group(input, at)
        .map_or_else(|| operand(input, at), |(open, close)| (open + 1, close));
    // What is on each side of the caret, inside the shape that holds it. A side that
    // stops at an operator has a box invented for the value it is missing, and the
    // caret is standing in that box: two of them would be one box too many.
    let left = layout_entry(&slice(input, start, at)).map(|side| trim(side, Side::End));
    let after = slice(input, at, end);
    let right = layout_entry(&after).map(|side| signed(&after, trim(side, Side::Start)));
    let mut inner = Vec::new();
    inner.extend(left);
    inner.push(MathBox::Caret);
    inner.extend(right);
    let inner = MathBox::Row(inner);
    // The line with the bracket's content replaced by the caret, so the shape is
    // parsed whole: the radical's bar and the fraction's rule stay where they are.
    let mut text = slice(input, 0, start);
    text.push_str(HERE);
    text.extend(input.chars().skip(end));
    let tree = layout_entry(&text)?;
    Some(spliced(tree, &inner, &mut false))
}

/// Which end of a side the caret stands at.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    /// The caret is before this side.
    Start,
    /// The caret is after this side.
    End,
}

/// `side` with the `+` a half-typed line still shows: the grammar folds a leading
/// plus into the value, and on the page it is a sign the reader can see.
fn signed(text: &str, side: MathBox) -> MathBox {
    if text.starts_with('+') {
        MathBox::Row(vec![MathBox::Sym(" + ".to_string()), side])
    } else {
        side
    }
}

/// `side` without the box the picture invented at the caret's own end: the caret is
/// drawn there instead, and `2 + ◻|` would put two boxes where the line has none.
fn trim(side: MathBox, at: Side) -> MathBox {
    let mut parts = match side {
        MathBox::Row(items) => items,
        other => return other,
    };
    let index = if at == Side::End {
        parts.len().checked_sub(1)
    } else if at == Side::Start {
        Some(0)
    } else {
        None
    };
    if let Some(index) = index {
        if parts.get(index) == Some(&MathBox::Blank) {
            parts.remove(index);
        }
    }
    if parts.len() == 1 && parts.first().is_some_and(|part| !matches!(part, MathBox::Row(_))) {
        return parts.remove(0);
    }
    MathBox::Row(parts)
}

/// The run of atoms the caret stands in: `12` in `12/3`, or `3` in `1/3`.
///
/// Empty when the caret is between operators, where the caret is a place of its own
/// in the line rather than part of a value.
fn operand(input: &str, at: usize) -> (usize, usize) {
    let glyphs: Vec<char> = input.chars().collect();
    let atom = |glyph: char| glyph.is_alphanumeric() || matches!(glyph, '.' | BOX);
    let mut start = at;
    while start > 0 && atom(glyphs[start - 1]) {
        start -= 1;
    }
    let mut end = at;
    while end < glyphs.len() && atom(glyphs[end]) {
        end += 1;
    }
    (start, end)
}

/// The innermost bracket that holds `at`: its opener and its closer, in characters.
fn innermost_group(input: &str, at: usize) -> Option<(usize, usize)> {
    let mut open = Vec::new();
    let mut best = None;
    for (index, glyph) in input.chars().enumerate() {
        match glyph {
            '(' | '[' | '{' => open.push(index),
            ')' | ']' | '}' => {
                let opener = open.pop()?;
                if opener < at && at <= index {
                    best = Some((opener, index));
                }
            }
            _ => {}
        }
    }
    best
}

/// The characters of `input` from `from` up to `to`.
fn slice(input: &str, from: usize, to: usize) -> String {
    input.chars().skip(from).take(to.saturating_sub(from)).collect()
}

/// `tree` with its caret replaced by `with`, once.
fn spliced(tree: MathBox, with: &MathBox, done: &mut bool) -> MathBox {
    if *done {
        return tree;
    }
    match tree {
        MathBox::Caret => {
            *done = true;
            with.clone()
        }
        MathBox::Row(items) => MathBox::Row(
            items
                .into_iter()
                .map(|item| spliced(item, with, done))
                .collect(),
        ),
        MathBox::Fraction(numerator, denominator) => MathBox::Fraction(
            Box::new(spliced(*numerator, with, done)),
            Box::new(spliced(*denominator, with, done)),
        ),
        MathBox::Power(base, exponent) => MathBox::Power(
            Box::new(spliced(*base, with, done)),
            Box::new(spliced(*exponent, with, done)),
        ),
        MathBox::Radical { degree, radicand } => MathBox::Radical {
            degree: degree.map(|degree| Box::new(spliced(*degree, with, done))),
            radicand: Box::new(spliced(*radicand, with, done)),
        },
        MathBox::Group(inner) => MathBox::Group(Box::new(spliced(*inner, with, done))),
        other => other,
    }
}

/// The two shapes that stack, and the rows that do not.
fn binary(operation: BinOp, left: &Expr, right: &Expr) -> MathBox {
    match operation {
        BinOp::Div => MathBox::Fraction(Box::new(layout(left)), Box::new(layout(right))),
        BinOp::Pow => MathBox::Power(Box::new(layout(left)), Box::new(layout(right))),
        // `2x`, not `2 × x`: a product written beside its factors has no sign,
        // which is what the device draws.
        BinOp::Implicit => MathBox::Row(vec![layout(left), layout(right)]),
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
            // A degree of zero is the box the template left in the notch, not a
            // zeroth root.
            degree: Some(Box::new(if degree.is_zero() {
                MathBox::Slot
            } else {
                layout(degree)
            })),
            radicand: Box::new(layout(inner)),
        },
        _ => {
            let mut boxes = vec![MathBox::Sym(format!("{name}("))];
            for (index, argument) in arguments.iter().enumerate() {
                if index > 0 {
                    // The device writes a list tight: `{1,2,4}`.
                    boxes.push(MathBox::Sym(",".to_string()));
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
        // The device's times sign is a middle dot: its key prints `×`, its screen
        // prints `·`.
        BinOp::Mul => '·',
        BinOp::Div => '÷',
        BinOp::Pow => '^',
        // A juxtaposed product never reaches here: its row has no sign at all.
        BinOp::Implicit => ' ',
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
    fn a_typed_radical_keeps_its_squared_radicand_under_the_bar() {
        // Exactly what the `√` template plus `x²+2x−5` types.
        let boxed = boxed("√(x^2+2x-5)");
        assert!(matches!(boxed, MathBox::Radical { degree: None, .. }));
        assert_eq!(boxed.linear(), "√(x^2 + 2x − 5)");
        // The raised `2` is a second row, and the bar sits over both.
        assert_eq!(boxed.rows(), 2);
    }

    #[test]
    fn a_template_that_is_still_empty_draws_its_boxes() {
        // `ctrl` + `x²` is a radical with an empty radicand: the bar is there, and
        // the box under it is where the typing goes.
        assert_eq!(
            layout_entry("√(◻)"),
            Some(MathBox::Radical {
                degree: None,
                radicand: Box::new(MathBox::Slot),
            })
        );
        // `ctrl` + `xⁿ` leaves a box in the notch as well.
        assert_eq!(
            layout_entry("◻√(◻)"),
            Some(MathBox::Radical {
                degree: Some(Box::new(MathBox::Slot)),
                radicand: Box::new(MathBox::Slot),
            })
        );
        assert_eq!(layout_entry("◻/◻").map(|boxed| boxed.rows()), Some(3));
    }

    #[test]
    fn a_half_typed_line_draws_the_box_that_is_missing() {
        // The device draws the bar over what has been typed, not half a tree.
        let open = layout_entry("√(x^2+2x-5").expect("draws");
        assert!(matches!(open, MathBox::Radical { degree: None, .. }));
        assert_eq!(open.linear(), "√(x^2 + 2x − 5)");
        // An operator with nothing on its right is a box.
        // An operator with nothing on its right is a box the picture invents, and
        // the box the line has keeps its place in the click order.
        let waiting = layout_entry("√(x^2+").expect("draws");
        assert_eq!(waiting.linear(), "√(x^2 + ◻)");
        assert_eq!(
            layout_entry("^◻"),
            Some(MathBox::Power(
                Box::new(MathBox::Blank),
                Box::new(MathBox::Slot)
            ))
        );
    }

    #[test]
    fn the_caret_can_stand_inside_a_shape() {
        // `3√(0)` with the caret after the `0`: the radical keeps its bar, and the
        // caret is under it where the next character lands.
        assert_eq!(
            layout_caret("3√(0)", 4).map(|boxed| boxed.linear()),
            Some("3√(0|)".to_string())
        );
        // The same inside a nested sum.
        assert_eq!(
            layout_caret("√(2+3)", 5).map(|boxed| boxed.linear()),
            Some("√(2 + 3|)".to_string())
        );
        // An empty radical: the caret is all that is in it.
        assert_eq!(
            layout_caret("√()", 2).map(|boxed| boxed.linear()),
            Some("√(|)".to_string())
        );
        // A caret right after an operator stands where the invented box would be, so
        // that box goes: one place to type, not two.
        assert_eq!(
            layout_caret("√(2+3)", 3).map(|boxed| boxed.linear()),
            Some("√(2| + 3)".to_string())
        );
        assert_eq!(
            layout_caret("√(2+3)", 4).map(|boxed| boxed.linear()),
            Some("√(2 + |3)".to_string())
        );
        // Outside every shape the caret still cuts the value it stands in.
        assert_eq!(
            layout_caret("1+2", 2).map(|boxed| boxed.linear()),
            Some("1 + |2".to_string())
        );
        // A fraction has no bracket, so the caret cuts the value it stands in.
        assert_eq!(
            layout_caret("1/3", 3).map(|boxed| boxed.linear()),
            Some("(1)/(3|)".to_string())
        );
        assert_eq!(
            layout_caret("1/3", 1).map(|boxed| boxed.linear()),
            Some("(1|)/(3)".to_string())
        );
        // The same in a numerator of several characters.
        assert_eq!(
            layout_caret("12/3", 1).map(|boxed| boxed.linear()),
            Some("(1|2)/(3)".to_string())
        );
    }

    #[test]
    fn every_box_in_the_line_is_a_box_in_the_picture() {
        // A click finds a box by counting them, so no box may vanish in the layout
        // or every later click would land on the wrong one.
        fn boxes(boxed: &MathBox) -> usize {
            match boxed {
                MathBox::Slot | MathBox::Blank => 1,
                MathBox::Caret => 0,
                MathBox::Row(items) => items.iter().map(boxes).sum(),
                MathBox::Fraction(numerator, denominator) => boxes(numerator) + boxes(denominator),
                MathBox::Power(base, exponent) => boxes(base) + boxes(exponent),
                MathBox::Radical { degree, radicand } => {
                    degree.as_deref().map_or(0, boxes) + boxes(radicand)
                }
                MathBox::Group(inner) => boxes(inner),
                MathBox::Sym(_) => 0,
            }
        }
        for text in ["√(◻)", "◻√(◻)", "◻/◻", "10^◻", "e^◻", "3^◻", "∛(◻)"] {
            let boxed = layout_entry(text).unwrap_or_else(|| panic!("{text} does not draw"));
            assert_eq!(boxes(&boxed), text.matches('◻').count(), "{text}");
        }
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
        assert_eq!(boxed("2*3").linear(), "2 · 3", "the device prints a dot");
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
        assert_eq!(boxed("{1,2}").linear(), "{1,2}");
        assert_eq!(boxed("[1,2;3,4]").linear(), "[1,2;3,4]");
    }

    #[test]
    fn a_call_that_is_not_a_radical_stays_inline() {
        assert_eq!(boxed("sin(x)").linear(), "sin(x)");
        assert_eq!(boxed("max(1,2)").linear(), "max(1,2)", "the device writes arguments tight");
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
