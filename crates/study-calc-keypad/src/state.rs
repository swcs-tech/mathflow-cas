//! Turning a key press into an action.
//!
//! The device's rules, in the order they matter:
//!
//! 1. A modifier is **latched for one key**, not held. `2nd` then `x²` is `√`;
//!    the `2nd` lamp goes out with the next key. Pressing the same modifier twice
//!    leaves it latched.
//! 2. `2nd` and `ctrl` combine: `2nd` + `ctrl` + a key is the third legend.
//! 3. A key's meaning never depends on the *value* of the entry line, only on the
//!    cursor position (an empty line has no `del`), which is what makes this
//!    testable without a screen.
//! 4. A template leaves its [`BOX`]es in the line and the cursor on the first one;
//!    typing over a box fills it instead of sitting beside it.
//!
//! Everything here is `Copy` data and a small `Vec`, so a UI can replay a session
//! and a test can assert the same actions the device performs.

use crate::key::Key;

/// What the cursor is doing, which decides what some keys mean.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Typing a value at the entry line.
    #[default]
    Normal,
    /// Picking from a menu, where the four-way pad moves instead of the cursor.
    Menu,
    /// The home screen's app picker.
    Home,
}

/// The modifiers currently latched.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Modifiers {
    /// `2nd` is latched.
    pub second: bool,
    /// `ctrl` is latched.
    pub control: bool,
    /// `shift` is latched, which changes a letter's case.
    pub shift: bool,
}

impl Modifiers {
    /// Whether any modifier is latched.
    #[must_use]
    pub fn any(self) -> bool {
        self.second || self.control || self.shift
    }
}

/// What a key press asks the app to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Insert these characters at the cursor.
    Insert(String),
    /// Insert an operation glyph, which is what the keypad prints and the lexer
    /// reads: `×`, `÷`, `−`.
    InsertGlyph(char),
    /// Insert a template and move into its first blank: `x²` is `^` with the
    /// cursor in the exponent.
    Template(Template),
    /// Move the cursor.
    Move(Motion),
    /// Delete.
    Delete(Delete),
    /// Evaluate the entry line, as `enter` does.
    Evaluate,
    /// Clear the entry line, as `clear` does.
    Clear,
    /// Open a screen.
    Open(Screen),
    /// Ask the caller to pick one of these strings and insert it. The keypad does
    /// not choose: a symbol menu is a list of glyphs, and which one is right is the
    /// user's decision.
    Prompt(Prompt),
    /// Load a modifier legend, or unload it.
    Latch(Modifiers),
    /// A key that has no action in this mode.
    Ignored,
    /// A key whose action is not modelled yet, named so the gap is visible
    /// instead of silent.
    NotModelled(&'static str),
}

/// The empty box a template leaves for its blank: `√(◻)`, `◻^◻`, `◻/`.
///
/// It stays in the line, as the device's box stays on the screen, and the display
/// draws it as the device's dashed box. Typing over one fills it.
pub const BOX: char = '◻';

/// A two-dimensional template the keypad inserts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Template {
    /// `x²`: a power whose exponent is already `2`, with the cursor past it.
    Square,
    /// `xⁿ`: a power with the exponent blank, waiting to be typed.
    Power,
    /// `√(◻)`: a square root with an empty radicand.
    SquareRoot,
    /// `∛(◻)`: a cube root.
    CubeRoot,
    /// `◻/`: a fraction, with the cursor in the numerator.
    Fraction,
    /// `|◻|`.
    Absolute,
    /// `10^◻`, the `EE` template.
    TenPower,
    /// `e^◻`, the exponential.
    Exp,
    /// `◻√(◻)`, the nth root with an empty degree in the notch.
    NthRoot,
}

impl Template {
    /// The characters the template inserts, with [`BOX`] where a blank waits.
    ///
    /// The cursor lands in the first box, so the same table serves a test and the
    /// UI.
    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            // `x²` has already answered its own question, so the cursor goes past
            // the `2`; `xⁿ` leaves it in the exponent to be typed.
            Template::Square => "^2",
            Template::Power => "^◻",
            Template::SquareRoot => "√(◻)",
            Template::CubeRoot => "∛(◻)",
            Template::Fraction => "◻/",
            Template::Absolute => "|◻|",
            Template::TenPower => "10^◻",
            Template::Exp => "e^◻",
            // The degree comes first, which is the order the glyph is printed in.
            Template::NthRoot => "◻√(◻)",
        }
    }
}

/// A symbol menu a key asks the caller to choose from.
///
/// The device puts these behind keys: `=` with `ctrl` offers its relations, `?`
/// its wizards, `∞β°` the constants, and so on. The keypad returns the menu and the
/// app does the choosing, so nothing here depends on a screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prompt {
    /// The relation signs above `=`: `≠`, `≤`, `≥`.
    ///
    /// Offered as a prompt type but **not** wired to a key yet: `study-calc-parse`
    /// has no relation operator, so a menu would insert a syntax error. The gap is
    /// named on the key instead of pretended away.
    Relation,
    /// The base conversions above `catalog`.
    Base,
    /// The unit families above `?`.
    Units,
    /// The constants above the templates key: `∞`, `π`, `e`.
    Constants,
    /// The string literal above `×`.
    String,
    /// The fraction template above `÷`.
    Fraction,
    /// The answer-variable sign above `(−)`.
    Answer,
}

impl Prompt {
    /// The prompt's title, as the strip over a menu prints it.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Prompt::Relation => "Relation",
            Prompt::Base => "Base",
            Prompt::Units => "Units",
            Prompt::Constants => "Constants",
            Prompt::String => "String",
            Prompt::Fraction => "Fraction",
            Prompt::Answer => "Answer",
        }
    }

    /// What the prompt offers, in the device's order.
    ///
    /// Only what the entry grammar reads: `≠` and friends are **not** here because
    /// `study-calc-parse` refuses them, and offering a sign the parser cannot read
    /// would put an error in the line from a menu that said it was fine.
    #[must_use]
    pub fn choices(self) -> &'static [&'static str] {
        match self {
            // Every entry here must be readable by the grammar, which is the
            // invariant the tests pin. There is no relation operator yet, so this
            // menu has nothing it can offer.
            Prompt::Relation => &[],
            Prompt::Base => &["0b", "0o", "0h"],
            Prompt::Units => &["_m", "_s", "_kg"],
            Prompt::Constants => &["∞", "π", "e"],
            // No string literal in the grammar either, for the same reason.
            Prompt::String => &[],
            // The template, not a bare `/`: a lone slash is a syntax error, which
            // is what the legend's `▫/▫` stands for.
            Prompt::Fraction => &["◻/◻"],
            Prompt::Answer => &["ans"],
        }
    }
}

/// A cursor movement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// One character left.
    Left,
    /// One character right.
    Right,
    /// To the start of the line.
    Start,
    /// To the end of the line.
    End,
}

/// A deletion, forward or backward.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delete {
    /// `del`, which removes the character under the cursor.
    Forward,
    /// `backspace`, which removes the character left of it.
    Backward,
    /// The whole line.
    All,
}

/// A screen a command key opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// The document's own tools.
    Document,
    /// The app's menu.
    Menu,
    /// The function catalog.
    Catalog,
    /// The variable list.
    Variables,
    /// The trigonometry templates.
    Trig,
    /// The app switcher.
    Home,
    /// The scratchpad, which does not leave the document.
    Scratchpad,
    /// The "My Apps" picker.
    Apps,
}

/// What the keypad needs to know about the entry line to decide an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Context {
    /// Where the cursor is, in characters.
    pub cursor: usize,
    /// How long the line is, in characters.
    pub length: usize,
    /// What is being typed into.
    pub mode: Mode,
}

impl Context {
    /// An empty entry line.
    #[must_use]
    pub fn empty() -> Self {
        Context {
            cursor: 0,
            length: 0,
            mode: Mode::Normal,
        }
    }

    /// A line of `text` with the cursor at its end.
    #[must_use]
    pub fn at_end(text: &str) -> Self {
        Context {
            cursor: text.chars().count(),
            length: text.chars().count(),
            mode: Mode::Normal,
        }
    }

    /// Whether there is a character left of the cursor.
    #[must_use]
    pub fn can_delete_backward(&self) -> bool {
        self.cursor > 0
    }

    /// Whether there is a character under the cursor.
    #[must_use]
    pub fn can_delete_forward(&self) -> bool {
        self.cursor < self.length
    }
}

/// Maps one key to one action under the latched modifiers.
///
/// The modifiers are consumed by the caller when the key is not itself a
/// modifier: a `2nd` press latches, the next press acts and clears.
#[must_use]
pub fn action(key: Key, modifiers: Modifiers, context: Context) -> Action {
    match key {
        // A modifier latches and stays latched until a key consumes it; pressing
        // it again does not turn it off.
        Key::Second => Action::Latch(Modifiers {
            second: true,
            ..modifiers
        }),
        Key::Control => Action::Latch(Modifiers {
            control: true,
            ..modifiers
        }),
        Key::Shift => Action::Latch(Modifiers {
            shift: true,
            ..modifiers
        }),
        Key::On => Action::Latch(Modifiers::default()),
        _ => action_for(key, modifiers, context),
    }
}

fn action_for(key: Key, modifiers: Modifiers, context: Context) -> Action {
    // `2nd` changes a key's meaning before anything else looks at it.
    if modifiers.second {
        return match key {
            Key::Square => Action::Template(Template::SquareRoot),
            Key::Power => Action::Template(Template::CubeRoot),
            Key::LeftParen => Action::InsertGlyph('['),
            Key::RightParen => Action::InsertGlyph(']'),
            Key::Comma => Action::InsertGlyph(';'),
            Key::Left => Action::Move(Motion::Start),
            Key::Right => Action::Move(Motion::End),
            Key::Enter => Action::NotModelled("2nd+enter: approximate"),
            Key::Num3 => Action::InsertGlyph('π'),
            // `sto→` is the second legend of `var`, which is how the device's own
            // store sign reaches the entry line.
            Key::Var => Action::InsertGlyph('→'),
            Key::Num5 => Action::NotModelled("2nd+5: units"),
            _ => plain(key, context),
        };
    }
    if modifiers.control {
        // The CX II's blue legends are `ctrl`'s. This arm is that table, key for
        // key — see `Key::second_legend` for the labels it answers.
        return match key {
            // Function column.
            Key::Equals => Action::NotModelled("ctrl+=: relation signs need a relation operator"),
            Key::Trig => Action::Prompt(Prompt::Units),
            Key::Power => Action::Template(Template::NthRoot),
            Key::Square => Action::Template(Template::SquareRoot),
            Key::Exp => Action::Insert("ln(".into()),
            Key::TenPower => Action::Insert("log(".into()),
            Key::LeftParen => Action::InsertGlyph('['),
            Key::RightParen => Action::InsertGlyph(']'),
            // Operation column.
            Key::Catalog => Action::Prompt(Prompt::Base),
            Key::Templates => Action::Prompt(Prompt::Constants),
            Key::Multiply => Action::NotModelled("ctrl+×: string literals need a text type"),
            Key::Divide => Action::Prompt(Prompt::Fraction),
            Key::Plus => Action::NotModelled("ctrl++: ◑▸"),
            Key::MinusOperator => Action::NotModelled("ctrl+−: ◂◐"),
            Key::Enter => Action::NotModelled("ctrl+enter: ≈"),
            // The number row.
            Key::Decimal => Action::NotModelled("ctrl+.: capture"),
            Key::Negative => Action::Prompt(Prompt::Answer),
            // Modifiers and editing.
            Key::Var => Action::InsertGlyph('→'),
            Key::Delete => Action::Delete(Delete::All),
            Key::Left => Action::Move(Motion::Start),
            Key::Right => Action::Move(Motion::End),
            Key::Tab => Action::NotModelled("ctrl+tab: page switch"),
            _ => plain(key, context),
        };
    }
    plain(key, context)
}

/// The action of a key with no modifier latched.
fn plain(key: Key, context: Context) -> Action {
    match key {
        // Digits and the literal's own keys.
        Key::Num0 => Action::Insert("0".into()),
        Key::Num1 => Action::Insert("1".into()),
        Key::Num2 => Action::Insert("2".into()),
        Key::Num3 => Action::Insert("3".into()),
        Key::Num4 => Action::Insert("4".into()),
        Key::Num5 => Action::Insert("5".into()),
        Key::Num6 => Action::Insert("6".into()),
        Key::Num7 => Action::Insert("7".into()),
        Key::Num8 => Action::Insert("8".into()),
        Key::Num9 => Action::Insert("9".into()),
        Key::Decimal => Action::Insert(".".into()),
        Key::Negative => Action::InsertGlyph('−'),
        Key::Ee => Action::Template(Template::TenPower),

        // Operators: the glyphs the device prints, which the lexer reads.
        Key::Plus => Action::InsertGlyph('+'),
        Key::Minus | Key::MinusOperator => Action::InsertGlyph('−'),
        Key::Multiply => Action::InsertGlyph('×'),
        Key::Divide => Action::InsertGlyph('÷'),
        Key::Equals | Key::Enter => Action::Evaluate,

        // Templates and brackets.
        Key::Square => Action::Template(Template::Square),
        Key::Power => Action::Template(Template::Power),
        Key::LeftParen => Action::InsertGlyph('('),
        Key::RightParen => Action::InsertGlyph(')'),
        Key::Comma => Action::InsertGlyph(','),

        // Cursor.
        Key::Left => Action::Move(Motion::Left),
        Key::Right => Action::Move(Motion::Right),
        Key::Up | Key::Down => Action::NotModelled("history recall"),

        // Editing.
        Key::Delete => Action::Delete(Delete::Forward),
        Key::Clear if context.mode == Mode::Normal => Action::Delete(Delete::All),
        Key::Clear => Action::Clear,
        Key::Escape => Action::NotModelled("esc: cancel"),
        Key::Tab => Action::NotModelled("tab: next field"),

        // Command keys.
        Key::Home => Action::Open(Screen::Home),
        Key::Menu => Action::Open(Screen::Menu),
        Key::Catalog => Action::Open(Screen::Catalog),
        Key::Var => Action::Open(Screen::Variables),
        Key::Trig => Action::Open(Screen::Trig),
        Key::Doc => Action::Open(Screen::Document),
        Key::Apps => Action::Open(Screen::Apps),
        Key::Scratchpad => Action::Open(Screen::Scratchpad),

        // The templates of the number block.
        Key::Exp => Action::Template(Template::Exp),
        Key::TenPower => Action::Template(Template::TenPower),
        Key::Pi => Action::InsertGlyph('π'),
        Key::Space => Action::Insert(" ".into()),

        // A letter arrives through the palette.
        Key::Letter(letter) => Action::Insert(letter.to_ascii_lowercase().to_string()),

        // Keys whose action is a screen or a menu rather than a character.
        Key::Save => Action::NotModelled("save"),
        Key::Center => Action::NotModelled("touchpad click"),
        Key::Question => Action::NotModelled("?!: help"),
        Key::Units => Action::NotModelled("units and conversions"),
        Key::Templates => Action::NotModelled("templates"),

        // Modifiers and `on` are handled before this, so reaching here is a bug
        // in `action`, not a device behaviour.
        Key::Second | Key::Control | Key::Shift | Key::On => Action::Ignored,
    }
}

/// A session's state: what is latched and what the line looks like.
///
/// This is the whole headless keypad. A UI holds one of these, feeds
/// [`State::press`] with the keys it receives, and applies the [`Action`] it gets
/// back to its own buffer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    modifiers: Modifiers,
    cursor: usize,
    line: Vec<char>,
    mode: Mode,
}

impl State {
    /// A fresh entry line.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The latched modifiers.
    #[must_use]
    pub fn modifiers(&self) -> Modifiers {
        self.modifiers
    }

    /// The line as it stands.
    #[must_use]
    pub fn line(&self) -> String {
        self.line.iter().collect()
    }

    /// Where the cursor is.
    #[must_use]
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Puts the cursor at a place in the line, which is what clicking a box in the
    /// display does. A place past the end is the end.
    pub fn set_cursor(&mut self, cursor: usize) {
        self.cursor = cursor.min(self.line.len());
    }

    /// The mode the keypad is in.
    #[must_use]
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Sets the mode, as opening a menu or returning to the entry line does.
    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    /// Presses a key and applies its action to the line.
    ///
    /// A modifier press only latches; any other key consumes the latched
    /// modifiers, which is the device's rule.
    pub fn press(&mut self, key: Key) -> Action {
        let context = Context {
            cursor: self.cursor,
            length: self.line.len(),
            mode: self.mode,
        };
        let action = action(key, self.modifiers, context);
        if key.is_modifier() {
            if let Action::Latch(modifiers) = action {
                self.modifiers = modifiers;
            }
            return action;
        }
        self.modifiers = Modifiers::default();
        self.apply(&action);
        action
    }

    /// Applies an action to the line. Separated so a UI can apply an action it
    /// produced itself (a menu choice, a paste) the same way a key is applied.
    pub fn apply(&mut self, action: &Action) {
        match action {
            Action::Insert(text) => self.insert(text),
            Action::InsertGlyph(glyph) => {
                let mut buffer = [0u8; 4];
                self.insert(glyph.encode_utf8(&mut buffer));
            }
            Action::Template(template) => self.insert_template(template.text()),
            Action::Move(motion) => self.cursor = self.moved(*motion),
            Action::Delete(Delete::Forward) => {
                if self.cursor < self.line.len() {
                    self.line.remove(self.cursor);
                }
            }
            Action::Delete(Delete::Backward) => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                    self.line.remove(self.cursor);
                }
            }
            Action::Delete(Delete::All) => {
                self.line.clear();
                self.cursor = 0;
            }
            Action::Clear => {
                self.line.clear();
                self.cursor = 0;
            }
            Action::Latch(modifiers) => self.modifiers = *modifiers,
            // A prompt inserts nothing by itself: the caller chooses an entry and
            // applies it, so the line is untouched until then.
            Action::Prompt(_)
            | Action::Evaluate
            | Action::Open(_)
            | Action::Ignored
            | Action::NotModelled(_) => {}
        }
    }

    fn insert(&mut self, text: &str) {
        for character in text.chars() {
            let character = self.over_box(character);
            self.line.insert(self.cursor, character);
            self.cursor += 1;
        }
    }

    /// Types over an empty box instead of beside it, which is what fills a
    /// template. A digit over the root's notch is the degree the device prints
    /// there: `4` over `◻√(` is `⁴√(`.
    fn over_box(&mut self, character: char) -> char {
        if self.line.get(self.cursor) != Some(&BOX) {
            return character;
        }
        self.line.remove(self.cursor);
        if self.line.get(self.cursor) == Some(&'√') {
            if let Some(degree) = superscript(character) {
                return degree;
            }
        }
        character
    }

    fn insert_template(&mut self, text: &str) {
        // `xⁿ` with nothing under it leaves a box for the base as well, which is
        // where the device shows one and which a click can then fill.
        if text.starts_with('^')
            && !self.line[..self.cursor]
                .last()
                .is_some_and(|last| ends_a_factor(*last))
        {
            self.line.insert(self.cursor, BOX);
            self.cursor += 1;
        }
        // The boxes stay in the line, so the next keystroke fills one. `x²` has none:
        // the exponent is already `2`.
        let mut boxes = Vec::new();
        for character in text.chars() {
            if character == BOX {
                boxes.push(self.cursor);
            }
            self.line.insert(self.cursor, character);
            self.cursor += 1;
        }
        // A power leaves the cursor in the exponent, which is the last box; every
        // other template leaves it in the first.
        let landing = if text.starts_with('^') {
            boxes.last()
        } else {
            boxes.first()
        };
        if let Some(landing) = landing {
            self.cursor = *landing;
        }
    }

    fn moved(&self, motion: Motion) -> usize {
        match motion {
            Motion::Left => self.cursor.saturating_sub(1),
            Motion::Right => (self.cursor + 1).min(self.line.len()),
            Motion::Start => 0,
            Motion::End => self.line.len(),
        }
    }
}

/// Whether a value ends here, so the next template has something to stand on.
///
/// `xⁿ` with one of these to its left needs no box for a base; with anything else
/// (or nothing) it does.
fn ends_a_factor(glyph: char) -> bool {
    glyph.is_alphanumeric() || matches!(glyph, ')' | ']' | '}' | '!' | BOX)
}

/// A digit as the degree the device prints in a root's notch: `4` → `⁴`.
fn superscript(digit: char) -> Option<char> {
    Some(match digit {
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
        _ => return None,
    })
}
