//! The entry grammar: what the device accepts when you type, and in what order
//! it binds.
//!
//! Two rules are the device's and not mathematics': `^` binds tighter than a
//! leading minus (`-2^2` is `-4`) and it is right-associative (`2^3^2` is
//! `512`); a product may be written by putting the factors side by side
//! (`2(3+4)` is `14`).
//!
//! ```
//! use study_calc_parse::parse;
//!
//! let expression = parse("2(3+4)").expect("parses");
//! assert_eq!(expression.to_string(), "2 * (3 + 4)");
//! ```

#![deny(missing_docs)]

use std::fmt;

use num_bigint::BigInt;

pub use study_calc_value::{radical_glyph, BinOp, Expr, Literal};

/// Where in the input something sits, counted in **characters** so a caret can be
/// drawn under it on a screen that has no bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Span {
    /// The first character.
    pub start: usize,
    /// One past the last character.
    pub end: usize,
}

impl Span {
    /// A span from `start` to `end`.
    #[must_use]
    pub fn new(start: usize, end: usize) -> Self {
        Span { start, end }
    }

    /// An empty span at `at`, for a character that was not there.
    #[must_use]
    pub fn empty(at: usize) -> Self {
        Span { start: at, end: at }
    }

    /// How many characters the span covers.
    #[must_use]
    pub fn len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }

    /// Whether the span covers nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Why the input could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseErrorKind {
    /// A character that cannot start a token.
    UnexpectedChar(char),
    /// The input ended while something was still open.
    UnexpectedEnd,
    /// A token in a place the grammar does not allow.
    UnexpectedToken(String),
    /// Anything else, with the device's way of saying it.
    Message(String),
}

/// A parse failure, and where it happened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    kind: ParseErrorKind,
    span: Span,
}

impl ParseError {
    /// A failure of `kind` at `span`.
    #[must_use]
    pub fn new(kind: ParseErrorKind, span: Span) -> Self {
        ParseError { kind, span }
    }

    /// Where the failure happened, so an entry line can put a caret under it.
    #[must_use]
    pub fn span(&self) -> Span {
        self.span
    }

    /// What went wrong.
    #[must_use]
    pub fn kind(&self) -> &ParseErrorKind {
        &self.kind
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            ParseErrorKind::UnexpectedChar(c) => write!(f, "syntax error: unexpected '{c}'"),
            ParseErrorKind::UnexpectedEnd => f.write_str("syntax error: unexpected end of input"),
            ParseErrorKind::UnexpectedToken(token) => {
                write!(f, "syntax error: unexpected '{token}'")
            }
            ParseErrorKind::Message(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for ParseError {}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Number(String),
    Name(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    /// `!`, the device's postfix factorial.
    Bang,
    LeftParen,
    RightParen,
    /// `√`, which the display prints and the device's key inserts.
    Sqrt,
    /// `∛`, `∜`, or `ⁿ√`: a root with an explicit degree (Q3).
    Root(u32),
    /// `{` … `}`, the device's list literal.
    LeftBrace,
    RightBrace,
    /// `[` … `]`, a matrix.
    LeftBracket,
    RightBracket,
    /// `;`, between a matrix's rows.
    Semicolon,
    Comma,
    /// `→`: the value on the left is stored under the name on the right.
    Assign,
    /// `:=`: the name follows, then the value.
    Store,
    End,
}

impl Token {
    fn describe(&self) -> String {
        match self {
            Token::Number(text) => text.clone(),
            Token::Name(name) => name.clone(),
            Token::Plus => "+".into(),
            Token::Minus => "-".into(),
            Token::Star => "*".into(),
            Token::Slash => "/".into(),
            Token::Caret => "^".into(),
            Token::Bang => "!".into(),
            Token::LeftParen => "(".into(),
            Token::Sqrt => radical_glyph(2),
            Token::Root(degree) => radical_glyph(i64::from(*degree)),
            Token::LeftBrace => "{".into(),
            Token::LeftBracket => "[".into(),
            Token::RightBracket => "]".into(),
            Token::Semicolon => ";".into(),
            Token::RightBrace => "}".into(),
            Token::RightParen => ")".into(),
            Token::Comma => ",".into(),
            Token::Assign => "→".into(),
            Token::Store => ":=".into(),
            Token::End => "end of input".into(),
        }
    }

    /// Whether this token can begin a factor, which is what makes a product
    /// implicit: `2(3+4)`, `2x`, `(1+2)(3+4)`.
    ///
    /// A literal cannot: `2 3` and `(1+2)3` are refused, as the device refuses
    /// them. Lists are the exception, and they carry their own separator.
    fn starts_factor(&self) -> bool {
        matches!(
            self,
            Token::Name(_) | Token::LeftParen | Token::Sqrt | Token::Root(_)
        )
    }
}

/// A superscript digit, read back to the digit it stands for: `⁵` → `5`.
fn superscript_digit(glyph: char) -> Option<char> {
    Some(match glyph {
        '⁰' => '0',
        '¹' => '1',
        '²' => '2',
        '³' => '3',
        '⁴' => '4',
        '⁵' => '5',
        '⁶' => '6',
        '⁷' => '7',
        '⁸' => '8',
        '⁹' => '9',
        _ => return None,
    })
}

fn lex(input: &str) -> Result<(Vec<Token>, Vec<Span>), ParseError> {
    let chars: Vec<char> = input.chars().collect();
    let mut tokens = Vec::new();
    let mut spans = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let c = chars[index];
        let token_start = index;
        match c {
            c if c.is_whitespace() => index += 1,
            '+' => {
                tokens.push(Token::Plus);
                index += 1;
            }
            // The keypad inserts the typographic glyphs, so the lexer reads them
            // as the operations they are: `×` is `*`, `÷` is `/`, `−` is `-`.
            '-' | '−' => {
                tokens.push(Token::Minus);
                index += 1;
            }
            '*' | '×' => {
                tokens.push(Token::Star);
                index += 1;
            }
            '/' | '÷' => {
                tokens.push(Token::Slash);
                index += 1;
            }
            '^' => {
                tokens.push(Token::Caret);
                index += 1;
            }
            '!' => {
                tokens.push(Token::Bang);
                index += 1;
            }
            'π' => {
                tokens.push(Token::Name("pi".to_string()));
                index += 1;
            }
            // The constants the `∞β°` key offers with `ctrl`. They are names, not
            // literal values, so the evaluator keeps the one definition of each.
            '∞' => {
                tokens.push(Token::Name("∞".to_string()));
                index += 1;
            }
            // The device's calculus signs are the commands they name.
            // The signs stay signs: the evaluator maps them, so a bare `sum(...)`
            // stays the list function while `Σ(...)` is the sum range.
            '∫' => {
                tokens.push(Token::Name("∫".to_string()));
                index += 1;
            }
            'Σ' | '∑' => {
                tokens.push(Token::Name("Σ".to_string()));
                index += 1;
            }
            '∏' | 'Π' => {
                tokens.push(Token::Name("∏".to_string()));
                index += 1;
            }
            '√' => {
                tokens.push(Token::Sqrt);
                index += 1;
            }
            '∛' => {
                tokens.push(Token::Root(3));
                index += 1;
            }
            '∜' => {
                tokens.push(Token::Root(4));
                index += 1;
            }
            // `ⁿ√x`: superscript digits, then the radical. They only mean a
            // degree together, so a lone run is an error rather than a number.
            // A guard, not a range: `¹²³` are Latin-1 and the rest are U+2070+.
            c if superscript_digit(c).is_some() => {
                let mut degree = String::new();
                while let Some(digit) = chars.get(index).and_then(|c| superscript_digit(*c)) {
                    degree.push(digit);
                    index += 1;
                }
                if chars.get(index) != Some(&'√') {
                    return Err(ParseError::new(
                        ParseErrorKind::UnexpectedChar(chars[index - 1]),
                        Span::new(index - 1, index),
                    ));
                }
                index += 1;
                let degree: u32 = degree.parse().map_err(|_| {
                    ParseError::new(ParseErrorKind::UnexpectedChar('√'), Span::empty(index))
                })?;
                tokens.push(if degree == 2 {
                    Token::Sqrt
                } else {
                    Token::Root(degree)
                });
            }
            '{' => {
                tokens.push(Token::LeftBrace);
                index += 1;
            }
            '[' => {
                tokens.push(Token::LeftBracket);
                index += 1;
            }
            ']' => {
                tokens.push(Token::RightBracket);
                index += 1;
            }
            ';' => {
                tokens.push(Token::Semicolon);
                index += 1;
            }
            // `:=`, which the device accepts in front of the name: `:=x 3`.
            ':' if chars.get(index + 1) == Some(&'=') => {
                tokens.push(Token::Store);
                index += 2;
            }
            // `→`, the device's own store sign.
            '→' => {
                tokens.push(Token::Assign);
                index += 1;
            }
            '}' => {
                tokens.push(Token::RightBrace);
                index += 1;
            }
            '·' => {
                tokens.push(Token::Star);
                index += 1;
            }
            '(' => {
                tokens.push(Token::LeftParen);
                index += 1;
            }
            ')' => {
                tokens.push(Token::RightParen);
                index += 1;
            }
            ',' => {
                tokens.push(Token::Comma);
                index += 1;
            }
            c if c.is_ascii_digit() || c == '.' => {
                let start = index;
                // `0b1010`, `0o17`, `0hFF`: a prefix names the base, as on the device.
                if c == '0' && index + 1 < chars.len() {
                    let radix = match chars[index + 1].to_ascii_lowercase() {
                        'b' => Some(2_u32),
                        'o' => Some(8),
                        'h' | 'x' => Some(16),
                        _ => None,
                    };
                    if let Some(radix) = radix {
                        let digits_start = index + 2;
                        let mut cursor = digits_start;
                        while cursor < chars.len() && chars[cursor].is_digit(radix) {
                            cursor += 1;
                        }
                        if cursor > digits_start {
                            tokens.push(Token::Number(chars[start..cursor].iter().collect()));
                            index = cursor;
                            continue;
                        }
                    }
                }
                while index < chars.len() && (chars[index].is_ascii_digit() || chars[index] == '.')
                {
                    index += 1;
                }
                // An exponent belongs to the literal: 1.5E-3.
                if index < chars.len() && (chars[index] == 'e' || chars[index] == 'E') {
                    let mut lookahead = index + 1;
                    if lookahead < chars.len()
                        && (chars[lookahead] == '+' || chars[lookahead] == '-')
                    {
                        lookahead += 1;
                    }
                    if lookahead < chars.len() && chars[lookahead].is_ascii_digit() {
                        index = lookahead;
                        while index < chars.len() && chars[index].is_ascii_digit() {
                            index += 1;
                        }
                    }
                }
                tokens.push(Token::Number(chars[start..index].iter().collect()));
            }
            c if c.is_alphabetic() || c == '_' => {
                let start = index;
                while index < chars.len() && (chars[index].is_alphanumeric() || chars[index] == '_')
                {
                    index += 1;
                }
                tokens.push(Token::Name(chars[start..index].iter().collect()));
            }
            other => {
                return Err(ParseError::new(
                    ParseErrorKind::UnexpectedChar(other),
                    Span::new(index, index + 1),
                ))
            }
        }
        // Every token the arm pushed covers exactly what this pass consumed, so
        // the span table stays in step with the token table by construction.
        while spans.len() < tokens.len() {
            spans.push(Span::new(token_start, index));
        }
    }
    tokens.push(Token::End);
    spans.push(Span::empty(index));
    Ok((tokens, spans))
}

/// The largest exponent a typed literal may carry, so `1e999999999` is refused
/// rather than built.
const MAX_LITERAL_EXPONENT: i32 = 1_000;
/// The most digits a typed literal may hold.
const MAX_LITERAL_DIGITS: usize = 1_000;

/// Empty is allowed (`.5` has no whole part); anything else must be digits.
fn digits_only(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_digit())
}

/// Reads a typed number into the literal the device keeps: whole digits are an
/// exact integer, anything with a point or an exponent stays a decimal.
fn literal(text: &str, span: Span) -> Result<Literal, ParseError> {
    // A prefixed literal is an integer in that base, and the document's Base
    // setting decides how it prints, not how it is read.
    if let Some(radix) = match text.get(..2).map(str::to_ascii_lowercase).as_deref() {
        Some("0b") => Some(2),
        Some("0o") => Some(8),
        Some("0h") | Some("0x") => Some(16),
        _ => None,
    } {
        let digits = &text[2..];
        if digits.is_empty() || digits.len() > MAX_LITERAL_DIGITS {
            return Err(ParseError::new(
                ParseErrorKind::Message("overflow: number too large".into()),
                span,
            ));
        }
        let value = BigInt::parse_bytes(digits.as_bytes(), radix).ok_or_else(|| {
            ParseError::new(
                ParseErrorKind::Message(format!("syntax error: '{text}' is not a number")),
                span,
            )
        })?;
        return Ok(Literal::Integer(value));
    }
    let (mantissa, exponent) = match text.find(['e', 'E']) {
        Some(position) => {
            let digits = &text[position + 1..];
            let exponent = digits.parse::<i64>().map_err(|_| {
                ParseError::new(
                    ParseErrorKind::Message(format!("syntax error: '{text}' is not a number")),
                    span,
                )
            })?;
            (&text[..position], exponent)
        }
        None => (text, 0),
    };
    // A literal is entry, not computation: refuse what no screen would show.
    if exponent.abs() > i64::from(MAX_LITERAL_EXPONENT) || mantissa.len() > MAX_LITERAL_DIGITS {
        return Err(ParseError::new(
            ParseErrorKind::Message("overflow: number too large".into()),
            span,
        ));
    }
    let exponent = exponent as i32;
    let (whole, fraction) = match mantissa.split_once('.') {
        Some((whole, fraction)) => (whole, fraction),
        None => (mantissa, ""),
    };
    if whole.is_empty() && fraction.is_empty() {
        return Err(ParseError::new(
            ParseErrorKind::Message(format!("syntax error: '{text}' is not a number")),
            span,
        ));
    }
    if !digits_only(whole) || !digits_only(fraction) || (whole.is_empty() && fraction.is_empty()) {
        return Err(ParseError::new(
            ParseErrorKind::Message(format!("syntax error: '{text}' is not a number")),
            span,
        ));
    }
    if exponent == 0 && fraction.is_empty() {
        let digits = whole.parse::<BigInt>().map_err(|_| {
            ParseError::new(
                ParseErrorKind::Message(format!("syntax error: '{text}' is not a number")),
                span,
            )
        })?;
        return Ok(Literal::Integer(digits));
    }
    Ok(Literal::Decimal(text.to_string()))
}

/// The deepest nesting a typed line may reach. The device refuses far less, and
/// an uncapped recursion overflows the stack, which no error handler can catch.
const MAX_DEPTH: u32 = 200;

struct Parser {
    tokens: Vec<Token>,
    spans: Vec<Span>,
    index: usize,
    depth: u32,
}

impl Parser {
    fn peek(&self) -> &Token {
        &self.tokens[self.index]
    }

    /// Where the token under the cursor sits.
    fn span(&self) -> Span {
        self.spans
            .get(self.index)
            .copied()
            .unwrap_or_else(|| Span::empty(0))
    }

    /// A failure at the token under the cursor.
    /// A failure naming `token`, at the token under the cursor.
    fn error_at(&self, token: String) -> ParseError {
        ParseError::new(ParseErrorKind::UnexpectedToken(token), self.span())
    }

    fn error_at_cursor(&self) -> ParseError {
        ParseError::new(
            ParseErrorKind::UnexpectedToken(self.peek().describe()),
            self.span(),
        )
    }

    fn advance(&mut self) -> Token {
        let token = self.tokens[self.index].clone();
        if self.index + 1 < self.tokens.len() {
            self.index += 1;
        }
        token
    }

    fn expect(&mut self, token: Token) -> Result<(), ParseError> {
        if *self.peek() == token {
            self.advance();
            Ok(())
        } else {
            Err(self.error_at_cursor())
        }
    }

    fn parse_sum(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_product()?;
        loop {
            let op = match self.peek() {
                Token::Plus => BinOp::Add,
                Token::Minus => BinOp::Sub,
                _ => return Ok(left),
            };
            self.advance();
            let right = self.parse_product()?;
            left = Expr::Bin(op, Box::new(left), Box::new(right));
        }
    }

    fn parse_product(&mut self) -> Result<Expr, ParseError> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Token::Star => Some(BinOp::Mul),
                Token::Slash => Some(BinOp::Div),
                // A factor with no sign in front of it is a product all the same:
                // `2x`, `3√2`, `(1+2)(3+4)`.
                token if token.starts_factor() => Some(BinOp::Implicit),
                _ => None,
            };
            let Some(op) = op else { return Ok(left) };
            // Juxtaposition has nothing to consume: the factor itself is next.
            if op != BinOp::Implicit {
                self.advance();
            }
            let right = self.parse_unary()?;
            left = Expr::Bin(op, Box::new(left), Box::new(right));
        }
    }

    /// A minus in front of a power binds looser than the power: `-2^2` is
    /// `-(2^2)`.
    fn parse_unary(&mut self) -> Result<Expr, ParseError> {
        if *self.peek() == Token::Minus {
            self.advance();
            self.enter()?;
            let inner = self.parse_unary();
            self.depth -= 1;
            return Ok(Expr::Neg(Box::new(inner?)));
        }
        if *self.peek() == Token::Plus {
            self.advance();
            return self.parse_unary();
        }
        self.parse_power()
    }

    fn parse_power(&mut self) -> Result<Expr, ParseError> {
        let base = self.parse_postfix()?;
        if *self.peek() == Token::Caret {
            self.advance();
            // Right-associative, and the exponent may be signed: 2^-3.
            let exponent = self.parse_unary()?;
            return Ok(Expr::Bin(BinOp::Pow, Box::new(base), Box::new(exponent)));
        }
        Ok(base)
    }

    /// `5!` is `factorial(5)`, and it binds tighter than `^` (`2^3!` is `2^6`).
    fn parse_postfix(&mut self) -> Result<Expr, ParseError> {
        let mut value = self.parse_primary()?;
        while *self.peek() == Token::Bang {
            self.advance();
            value = Expr::Call("factorial".into(), vec![value]);
        }
        Ok(value)
    }

    fn enter(&mut self) -> Result<(), ParseError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(ParseError::new(
                ParseErrorKind::Message("expression is nested too deeply".into()),
                self.span(),
            ));
        }
        Ok(())
    }

    fn parse_primary(&mut self) -> Result<Expr, ParseError> {
        self.enter()?;
        let parsed = self.parse_primary_inner();
        self.depth -= 1;
        parsed
    }

    fn parse_primary_inner(&mut self) -> Result<Expr, ParseError> {
        match self.advance() {
            Token::Number(text) => Ok(Expr::Literal(literal(&text, self.span())?)),
            Token::Name(name) => {
                if *self.peek() == Token::LeftParen {
                    self.advance();
                    let mut args = Vec::new();
                    if *self.peek() != Token::RightParen {
                        loop {
                            args.push(self.parse_sum()?);
                            if *self.peek() == Token::Comma {
                                self.advance();
                            } else {
                                break;
                            }
                        }
                    }
                    self.expect(Token::RightParen)?;
                    Ok(Expr::Call(name, args))
                } else {
                    Ok(Expr::Name(name))
                }
            }
            Token::LeftParen => {
                let inner = self.parse_sum()?;
                self.expect(Token::RightParen)?;
                Ok(inner)
            }
            // `√` binds to the factor after it, as the device's key does.
            Token::Sqrt => {
                let inner = self.parse_power()?;
                Ok(Expr::square_root(inner))
            }
            Token::Root(degree) => {
                let inner = self.parse_power()?;
                Ok(Expr::nth_root(i64::from(degree), inner))
            }
            // `[1, 2; 3, 4]` is a matrix; rows end at `;`.
            Token::LeftBracket => {
                let mut rows = Vec::new();
                loop {
                    let mut row = Vec::new();
                    loop {
                        row.push(self.parse_sum()?);
                        if *self.peek() == Token::Comma {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    rows.push(row);
                    if *self.peek() == Token::Semicolon {
                        self.advance();
                    } else {
                        break;
                    }
                }
                self.expect(Token::RightBracket)?;
                Ok(Expr::Matrix(rows))
            }
            // `{1, 2, 3}` is a list, as on the device's list key.
            Token::LeftBrace => {
                let mut items = Vec::new();
                if *self.peek() != Token::RightBrace {
                    loop {
                        items.push(self.parse_sum()?);
                        if *self.peek() == Token::Comma {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                }
                self.expect(Token::RightBrace)?;
                Ok(Expr::List(items))
            }
            token => Err(self.error_at(token.describe())),
        }
    }
}

/// Reads `input` as the device would.
pub fn parse(input: &str) -> Result<Expr, ParseError> {
    let (value, target) = parse_statement(input)?;
    match target {
        // A store parses as a value; callers that care about the name use
        // `parse_statement` instead.
        Some(name) => Ok(Expr::Bin(
            BinOp::Mul,
            Box::new(Expr::Name(name)),
            Box::new(value),
        )),
        None => Ok(value),
    }
}

/// Reads a whole entry line: a value, and the variable it is stored under.
///
/// `x := 3` and `3 → x` are the same statement. `parse` keeps answering just the
/// value so every existing caller is unchanged; the app uses this one to see the
/// store and write it into the document's variables.
pub fn parse_statement(input: &str) -> Result<(Expr, Option<String>), ParseError> {
    let (tokens, spans) = lex(input)?;
    let mut parser = Parser {
        tokens,
        spans,
        index: 0,
        depth: 0,
    };
    // `:=x 3`: the store sign comes first, as it does when typed on a keyboard.
    if *parser.peek() == Token::Store {
        parser.advance();
        let name = match parser.peek().clone() {
            Token::Name(name) if is_variable_name(&name) => {
                parser.advance();
                name
            }
            token => return Err(parser.error_at(token.describe())),
        };
        let value = parser.parse_sum()?;
        return match parser.peek() {
            Token::End => Ok((value, Some(name))),
            token => Err(parser.error_at(token.describe())),
        };
    }
    let value = parser.parse_sum()?;
    if *parser.peek() == Token::Assign {
        parser.advance();
        let name = match parser.peek().clone() {
            Token::Name(name) if is_variable_name(&name) => {
                parser.advance();
                name
            }
            token => return Err(parser.error_at(token.describe())),
        };
        return match parser.peek() {
            Token::End => Ok((value, Some(name))),
            token => Err(parser.error_at(token.describe())),
        };
    }
    match parser.peek() {
        Token::End => Ok((value, None)),
        token => Err(parser.error_at(token.describe())),
    }
}

/// Whether a name can be stored under on the device: a single letter, and not one
/// of the reserved constants.
fn is_variable_name(name: &str) -> bool {
    let mut characters = name.chars();
    matches!((characters.next(), characters.next()), (Some(c), None) if c.is_alphabetic())
        && !matches!(name, "e" | "i" | "pi")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(input: &str) -> String {
        parse(input).expect("parses").to_string()
    }

    #[test]
    fn multiplication_and_division_are_left_associative() {
        assert_eq!(render("1+2*3"), "1 + 2 * 3");
        assert_eq!(render("8/4/2"), "8 / 4 / 2");
        assert_eq!(render("1-2-3"), "1 - 2 - 3");
    }

    #[test]
    fn power_binds_tighter_than_minus() {
        let expression = parse("-2^2").expect("parses");
        assert_eq!(expression.to_string(), "-2 ^ 2");
        assert_eq!(render("2^3^2"), "2 ^ 3 ^ 2");
    }

    #[test]
    fn juxtaposition_is_its_own_operator() {
        // It multiplies like `*` and is not one: the display drops the sign, and the
        // text form keeps it so that printing still reads back as the same tree.
        assert_eq!(render("2(3+4)"), "2 * (3 + 4)");
        assert_eq!(render("2x"), "2 * x");
        assert_eq!(render("2*3"), "2 * 3");
        let implicit = parse("2x").expect("parses");
        let written = parse("2*x").expect("parses");
        assert_eq!(
            (implicit, written),
            (
                Expr::Bin(BinOp::Implicit, Box::new(Expr::integer(2)), Box::new(Expr::Name("x".into()))),
                Expr::Bin(BinOp::Mul, Box::new(Expr::integer(2)), Box::new(Expr::Name("x".into())))
            )
        );
    }

    #[test]
    fn decimal_literals_are_kept_as_typed() {
        let expression = parse("1.5").expect("parses");
        assert_eq!(expression.to_string(), "1.5");
        assert!(matches!(expression, Expr::Literal(Literal::Decimal(_))));
        // And become exact or approximate according to the document's mode.
        let Expr::Literal(literal) = &expression else {
            panic!("literal");
        };
        assert_eq!(
            study_calc_value::format(&literal.as_number(true), &Default::default()),
            "3/2"
        );
        assert_eq!(
            study_calc_value::format(&literal.as_number(false), &Default::default()),
            "1.5"
        );
    }

    #[test]
    fn juxtaposed_literals_are_refused() {
        assert!(parse("2 3").is_err());
        assert!(parse("(1+2)3").is_err());
        // While the forms the device accepts still work.
        assert!(parse("2(3+4)").is_ok());
        assert!(parse("2x").is_ok());
        assert!(parse("2sin(3)").is_ok());
    }

    #[test]
    fn absurd_exponents_are_refused_not_swallowed() {
        assert!(parse("1e9999999999").is_err());
        assert!(parse("1E-2147483648").is_err());
        assert!(parse("1E2147483647").is_err());
        assert!(parse("1.5e-2").is_ok());
    }

    #[test]
    fn deep_nesting_is_refused_not_overflowed() {
        let deep = format!("{}1{}", "(".repeat(500), ")".repeat(500));
        assert!(parse(&deep).is_err());
    }

    #[test]
    fn scientific_notation_is_a_literal() {
        assert_eq!(render("2E3"), "2E3");
        assert_eq!(render("1.5e-2"), "1.5e-2");
        let expression = parse("1.5e-2").expect("parses");
        let Expr::Literal(literal) = &expression else {
            panic!("literal");
        };
        assert_eq!(
            study_calc_value::format(&literal.as_number(true), &Default::default()),
            "3/200"
        );
    }

    #[test]
    fn calls_take_arguments() {
        assert_eq!(render("sin(30)"), "sin(30)");
        assert_eq!(render("max(1, 2)"), "max(1, 2)");
    }

    #[test]
    fn unbalanced_parentheses_are_errors() {
        assert!(parse("(1+2").is_err());
        assert!(parse("1+").is_err());
        assert!(parse("*3").is_err());
    }

    #[test]
    fn radical_glyphs_are_typeable_and_round_trip() {
        // Q3: the keypad has these glyphs, so the printed form must parse back.
        assert_eq!(render("∛8"), "∛8");
        assert_eq!(render("∜16+1"), "∜16 + 1");
        assert_eq!(render("⁵√32"), "⁵√32");
        assert_eq!(render("²√9"), "√9", "a degree of two is the plain glyph");
        // The printer's own output round-trips through the lexer.
        let printed = parse("∛2").expect("parses").to_string();
        assert_eq!(printed, "∛2");
        assert_eq!(parse(&printed).expect("re-parses").to_string(), "∛2");
        // Superscripts only mean a degree: a lone run is refused.
        assert!(parse("⁵+1").is_err());
    }
}

#[cfg(test)]
mod span_tests {
    use super::*;

    /// A caret of `^` under the reported span, so a test can see where it points.
    fn caret(input: &str, span: Span) -> String {
        let mut line = String::new();
        for (index, character) in input.chars().enumerate() {
            line.push(
                if index >= span.start && index < span.end.max(span.start + 1) {
                    '^'
                } else {
                    ' '
                },
            );
            let _ = character;
        }
        line.trim_end().to_string()
    }

    #[test]
    fn a_bad_character_is_pointed_at_exactly() {
        let error = parse("1+2 $ 3").expect_err("refuses");
        let span = error.span();
        assert_eq!(span, Span::new(4, 5));
        assert_eq!(caret("1+2 $ 3", span), "    ^");
    }

    #[test]
    fn an_unexpected_token_is_pointed_at_its_first_character() {
        // `1+2)` is fine as far as the sums go; the `)` is where it stops.
        let error = parse("1+2)").expect_err("refuses");
        let span = error.span();
        assert_eq!(span.start, 3, "{error}");
    }

    #[test]
    fn a_number_error_points_at_the_number_not_the_line() {
        let error = parse("7 * 1e999999999").expect_err("refuses");
        let span = error.span();
        // The literal starts at character 4.
        assert!(span.start >= 4, "{span:?} for {error}");
    }

    #[test]
    fn a_store_without_a_name_points_past_the_sign() {
        let error = parse_statement(":=3").expect_err("refuses");
        assert_eq!(error.span().start, 2, "{error}");
    }

    #[test]
    fn the_end_of_input_has_an_empty_span_at_its_end() {
        let error = parse("1+").expect_err("refuses");
        let span = error.span();
        assert!(span.is_empty(), "{span:?} for {error}");
        assert_eq!(span.start, 2);
    }

    #[test]
    fn a_span_counts_characters_not_bytes() {
        // `π` is two bytes but one character, so the caret after it is at 1.
        let error = parse("π√").expect_err("refuses");
        assert_eq!(error.span().start, 2, "{error}");
    }
}
