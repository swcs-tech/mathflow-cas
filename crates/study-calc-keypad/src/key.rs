//! The TI-Nspire CX II CAS key matrix, as data.
//!
//! The physical layout below is the CX II handheld's: 5 columns of number keys,
//! the operation column, and the row of navigation keys under them. What is
//! **verified** is the *action* each key performs and the modifier rules in
//! [`crate::state`]; the row/column coordinates are recorded from the device's
//! printed layout and are the one part a capture session should confirm before
//! P6 draws them.
//!
//! ## What a key is not
//!
//! A key is not a character. `x²` is a key that inserts a *template* (a power with
//! the cursor in the exponent), and `2nd` + `x²` inserts `√`. So the matrix holds
//! [`Key`]s and the actions carry what to do, never a bare string.

/// A physical key on the CX II CAS.
///
/// Keys that change identity with `2nd`/`ctrl` are **one** variant plus the
/// modifier state, not two variants: the modifier is what the state machine
/// tracks, exactly as the device does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    // ---- Number pad ------------------------------------------------------
    /// `0`.
    Num0,
    /// `1`.
    Num1,
    /// `2`.
    Num2,
    /// `3`.
    Num3,
    /// `4`.
    Num4,
    /// `5`.
    Num5,
    /// `6`.
    Num6,
    /// `7`.
    Num7,
    /// `8`.
    Num8,
    /// `9`.
    Num9,
    /// The decimal point.
    Decimal,
    /// The negative sign, a separate key from the minus operator.
    Negative,
    /// `EE`, the two-digit exponent of a literal.
    Ee,

    // ---- Operations ------------------------------------------------------
    /// `+`.
    Plus,
    /// `-`.
    Minus,
    /// `×`.
    Multiply,
    /// `÷`.
    Divide,
    /// `=`, which is `Enter` on the device.
    Equals,

    // ---- The function column --------------------------------------------
    /// `x²`, which inserts a power template.
    Square,
    /// `xⁿ`, the general power template.
    Power,
    /// `(`, also the matrix bracket with `ctrl`.
    LeftParen,
    /// `)`, also the matrix close with `ctrl`.
    RightParen,
    /// `,`, which is also the list separator.
    Comma,
    /// The minus sign of the number line, distinct from the operator.
    ///
    /// The device has one `-` key and one `−` key: this variant is the operator
    /// row's, and [`Key::Negative`] is the number pad's.
    MinusOperator,

    // ---- Navigation ------------------------------------------------------
    /// The four-way pad, up.
    Up,
    /// The four-way pad, down.
    Down,
    /// The four-way pad, left.
    Left,
    /// The four-way pad, right.
    Right,
    /// `Enter`, which evaluates an entry line.
    Enter,

    // ---- Command keys ----------------------------------------------------
    /// `Esc`.
    Escape,
    /// `Tab`, which moves between the app's fields.
    Tab,
    /// `Del`, which deletes forward.
    Delete,
    /// `Backspace`-like clear: the device's own clear, which clears the entry.
    Clear,
    /// `Home`, the app switcher.
    Home,
    /// `Menu`, the app's own menu.
    Menu,
    /// `Catalog`, the function catalog.
    Catalog,
    /// `Var`, the variable menu.
    Var,
    /// `Trig`, the trigonometry template menu.
    Trig,
    /// `Doc`, the document tools.
    Doc,
    /// `Apps`, the "My Apps" picker.
    Apps,
    /// `Scratchpad`, which opens the scratchpad without leaving the document.
    Scratchpad,
    /// `A` … `Z`, entered through the character palette on a real handheld.
    Letter(char),

    // ---- Modifiers -------------------------------------------------------
    /// `2nd`, the blue legend.
    Second,
    /// `Ctrl`, the green legend.
    Control,
    /// `Shift`, the letter-case modifier.
    Shift,
    /// `On`, which also wakes the device.
    On,
}

impl Key {
    /// Every key the matrix has, in layout order. Used by the completeness test
    /// that no two keys share a position.
    pub const ALL: &'static [Key] = &[
        Key::Num0,
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
        Key::Num8,
        Key::Num9,
        Key::Decimal,
        Key::Negative,
        Key::Ee,
        Key::Plus,
        Key::Minus,
        Key::Multiply,
        Key::Divide,
        Key::Equals,
        Key::Square,
        Key::Power,
        Key::LeftParen,
        Key::RightParen,
        Key::Comma,
        Key::MinusOperator,
        Key::Up,
        Key::Down,
        Key::Left,
        Key::Right,
        Key::Enter,
        Key::Escape,
        Key::Tab,
        Key::Delete,
        Key::Clear,
        Key::Home,
        Key::Menu,
        Key::Catalog,
        Key::Var,
        Key::Trig,
        Key::Doc,
        Key::Apps,
        Key::Scratchpad,
        Key::Second,
        Key::Control,
        Key::Shift,
        Key::On,
    ];

    /// Whether this key is a modifier, which the mapper consumes rather than
    /// mapping.
    #[must_use]
    pub fn is_modifier(self) -> bool {
        matches!(self, Key::Second | Key::Control | Key::Shift | Key::On)
    }

    /// Where the key sits on the handheld: `(row, column)`, measured from the
    /// top-left of the key area.
    ///
    /// `None` for a letter, which has no key of its own on a CX II — letters come
    /// from the character palette. The coordinates are the one part of this table
    /// that a capture session should confirm.
    #[must_use]
    pub fn position(self) -> Option<(u8, u8)> {
        let position = match self {
            // Touchpad row.
            Key::Up => (0, 2),
            Key::Left => (1, 1),
            Key::Right => (1, 3),
            Key::Down => (1, 2),
            // Modifiers and command keys across the touchpad band.
            Key::Second => (0, 0),
            Key::Control => (0, 1),
            Key::Shift => (0, 4),
            // Function column, right of the number pad.
            Key::Square => (2, 5),
            Key::Power => (3, 5),
            Key::LeftParen => (4, 5),
            Key::RightParen => (5, 5),
            Key::Comma => (5, 6),
            // Number pad: 7 8 9, then 4 5 6, 1 2 3, 0 . EE.
            Key::Num7 => (2, 0),
            Key::Num8 => (2, 1),
            Key::Num9 => (2, 2),
            Key::Num4 => (3, 0),
            Key::Num5 => (3, 1),
            Key::Num6 => (3, 2),
            Key::Num1 => (4, 0),
            Key::Num2 => (4, 1),
            Key::Num3 => (4, 2),
            Key::Num0 => (5, 0),
            Key::Decimal => (5, 1),
            Key::Ee => (5, 2),
            // Operators.
            Key::Divide => (2, 3),
            Key::Multiply => (2, 4),
            Key::MinusOperator => (3, 3),
            Key::Plus => (3, 4),
            Key::Negative => (4, 3),
            Key::Equals => (4, 4),
            // Command keys under the pad.
            Key::Escape => (6, 0),
            Key::Menu => (6, 1),
            Key::Catalog => (6, 2),
            Key::Clear => (6, 3),
            Key::Delete => (6, 4),
            Key::Enter => (6, 5),
            Key::Tab => (7, 0),
            Key::Home => (7, 1),
            Key::Var => (7, 2),
            Key::Trig => (7, 3),
            Key::Doc => (7, 4),
            Key::Apps => (7, 5),
            Key::Scratchpad => (7, 6),
            // `on` is a separate key on the handheld and its exact row is not
            // recorded here; better no coordinate than a wrong one.
            Key::On => return None,
            // `-` is the same physical key as the operator; a letter has no key.
            Key::Minus | Key::Letter(_) => return None,
        };
        Some(position)
    }

    /// The glyph the keypad prints on the key, without a modifier held.
    #[must_use]
    pub fn legend(self) -> &'static str {
        match self {
            Key::Num0 => "0",
            Key::Num1 => "1",
            Key::Num2 => "2",
            Key::Num3 => "3",
            Key::Num4 => "4",
            Key::Num5 => "5",
            Key::Num6 => "6",
            Key::Num7 => "7",
            Key::Num8 => "8",
            Key::Num9 => "9",
            Key::Decimal => ".",
            Key::Negative => "(−)",
            Key::Ee => "EE",
            Key::Plus => "+",
            Key::Minus | Key::MinusOperator => "−",
            Key::Multiply => "×",
            Key::Divide => "÷",
            Key::Equals => "=",
            Key::Square => "x²",
            Key::Power => "xⁿ",
            Key::LeftParen => "(",
            Key::RightParen => ")",
            Key::Comma => ",",
            Key::Up => "▲",
            Key::Down => "▼",
            Key::Left => "◀",
            Key::Right => "▶",
            Key::Enter => "enter",
            Key::Escape => "esc",
            Key::Tab => "tab",
            Key::Delete => "del",
            Key::Clear => "clear",
            Key::Home => "home",
            Key::Menu => "menu",
            Key::Catalog => "catalog",
            Key::Var => "var",
            Key::Trig => "trig",
            Key::Doc => "doc",
            Key::Apps => "apps",
            Key::Scratchpad => "scratchpad",
            Key::Second => "2nd",
            Key::Control => "ctrl",
            Key::Shift => "⇧",
            Key::On => "on",
            Key::Letter(_) => "",
        }
    }
}
