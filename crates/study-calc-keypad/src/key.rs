//! The TI-Nspire CX II CAS key matrix, as data.
//!
//! This crate is **what each key does**, not where it sits: the *action* a key
//! performs, and the modifier rules in [`crate::state`]. The physical layout lives
//! in `study-calc-ui`'s `pad.rs`, measured from a photograph of the handheld and
//! checked against [`Key::ALL`], so a key the device has cannot be missing from the
//! app. (An earlier version of this note said row/column coordinates were recorded
//! here and wanted confirming; they were removed when the layout moved, and the note
//! was not.)
//!
//! ## What a key is not
//!
//! A key is not a character. `x²` is a key that inserts a *template* (the exponent
//! `2`, cursor after it), `xⁿ` inserts a power waiting for its exponent, and `2nd` +
//! `x²` inserts `√`. So the matrix holds [`Key`]s and the actions carry what to do,
//! never a bare string.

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
    /// `eˣ`, the exponential template.
    Exp,
    /// `10ˣ`, the power-of-ten template.
    TenPower,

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
    /// `x²`, which inserts a square: the exponent `2`, cursor after it.
    Square,
    /// `xⁿ`, the general power template, with the cursor in the exponent.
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
    /// `Esc`, whose blue legend is undo.
    Escape,
    /// The document-save key, which the device prints `save` above.
    Save,
    /// The touchpad's centre, which clicks.
    Center,
    /// `π`, a key of its own in the letter block.
    Pi,
    /// `?!`, the help/wizard menu.
    Question,
    /// The units and conversions key.
    Units,
    /// The space bar, which the device prints as an underscore bracket.
    Space,
    /// The template/brackets key, next to the catalog.
    Templates,
    /// `Tab`, which moves between the app's fields.
    Tab,
    /// `Del`, which deletes forward; its blue legend is `clear`.
    Delete,
    /// `Clear`, which empties the entry line.
    ///
    /// The blue legend of `del` rather than a key of its own, so it is not part of
    /// [`Key::ALL`].
    Clear,
    /// `Home`, the app switcher.
    ///
    /// Not on a CX II — its legends are on `doc` and `menu` — so it stays in the
    /// model for the older handhelds and is not part of [`Key::ALL`].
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
    ///
    /// A **CX** key, not a CX II one: this model's handheld reaches the blue
    /// legends with `ctrl`, and the photograph shows no `2nd` key. It stays in the
    /// model because the state machine is written around a latched blue modifier,
    /// and it is not part of [`Key::ALL`].
    Second,
    /// `Ctrl`, the green legend.
    Control,
    /// `Shift`, the letter-case modifier.
    Shift,
    /// `On`, which also wakes the device.
    On,
}

impl Key {
    /// Every **physical** key the CX II CAS has, in layout order.
    ///
    /// The shell's pad layout is checked against this list, so a key the device
    /// has can never be missing from the app. Legends that are reachable only
    /// with `2nd`/`ctrl` (the scratchpad icon, the `off` label) are not here: they
    /// are not keys of their own.
    ///
    /// Four variants are deliberately absent: `Minus` is an alias of
    /// [`Key::MinusOperator`]; `Second`, `Clear` and `Home` are not keys of a CX II
    /// (the blue legends are `ctrl`'s, `clear` is `del`'s legend, and `home` is not
    /// on the model at all); and `Apps` is older than this keypad.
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
        Key::Exp,
        Key::TenPower,
        Key::Plus,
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
        Key::Save,
        Key::Center,
        Key::Pi,
        Key::Question,
        Key::Units,
        Key::Space,
        Key::Templates,
        Key::Tab,
        Key::Delete,
        Key::Menu,
        Key::Catalog,
        Key::Var,
        Key::Trig,
        Key::Doc,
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
            Key::Exp => "eˣ",
            Key::TenPower => "10ˣ",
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
            Key::Save => "save",
            Key::Center => "◉",
            Key::Pi => "π",
            Key::Question => "?!",
            Key::Units => "unit",
            Key::Space => "␣",
            Key::Templates => "{ }",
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

    /// The blue legend printed **above** the key — what `ctrl` makes it do.
    ///
    /// Read off the CX II CAS photograph: the device prints these in blue above the
    /// cap, and they are not the same as [`Key::legend`], which is what the key
    /// types with no modifier held. An empty string means the key has no second
    /// legend, which is true of every digit and every letter.
    ///
    /// Several are printed *only* as icons on the device (`menu`'s page, the
    /// catalogue's list mark). They are transcribed as the nearest glyph rather
    /// than dropped, because a missing legend is a promise the pad cannot keep.
    #[must_use]
    pub fn second_legend(self) -> &'static str {
        match self {
            // Command band.
            Key::Escape => "↶",
            Key::Save => "save",
            Key::On => "off",
            Key::Doc => "+page",
            Key::Menu => "▤",
            // Modifiers and editing.
            Key::Shift => "CAPS",
            Key::Var => "sto→",
            Key::Delete => "clear",
            // The function column of the number block.
            Key::Equals => "≠ ≥ ▸",
            Key::Trig => "?",
            Key::Power => "ⁿ√x",
            Key::Square => "√",
            Key::Exp => "ln",
            Key::TenPower => "log",
            Key::LeftParen => "[ ]",
            Key::RightParen => "{ }",
            // The operation column.
            Key::Catalog => "⋮",
            Key::Templates => "∞β°",
            Key::Multiply => "\"a\"",
            Key::Divide => "▫/▫",
            Key::Plus => "◑ ▸",
            Key::MinusOperator => "◂ ◐",
            Key::Enter => "≈",
            // The number row.
            Key::Decimal => "capture",
            Key::Negative => "ans",
            _ => "",
        }
    }
}
