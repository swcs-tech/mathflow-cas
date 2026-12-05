//! The key matrix of a TI-Nspire CX II CAS, and the headless state machine that
//! turns a key press into an action.
//!
//! The split is deliberate: [`key`] is data (which keys exist, where they sit,
//! what they print), and [`state`] is behaviour (modifier latching, templates,
//! the cursor). A UI feeds [`state::State::press`] and applies the
//! [`state::Action`] it gets back, so every key rule is provable from
//! `cargo test` with no window in the way.
//!
//! ```
//! use study_calc_keypad::{Key, State};
//!
//! let mut keypad = State::new();
//! keypad.press(Key::Num1);
//! keypad.press(Key::Divide);
//! keypad.press(Key::Num3);
//! assert_eq!(keypad.line(), "1÷3");
//! keypad.press(Key::Enter);
//! assert_eq!(keypad.line(), "1÷3", "evaluating is the app's job, not the keypad's");
//! ```
//!
//! Basic uses of the matrix:
//!
//! ```
//! use study_calc_keypad::{Key, Modifiers, State};
//!
//! // `2nd` then `x²` is a square root, and the modifier clears with the key.
//! let mut keypad = State::new();
//! keypad.press(Key::Second);
//! assert_eq!(keypad.modifiers(), Modifiers { second: true, ..Modifiers::default() });
//! keypad.press(Key::Square);
//! assert_eq!(keypad.line(), "√(◻)", "the box waits for the radicand");
//! assert_eq!(keypad.modifiers(), Modifiers::default());
//! ```

#![deny(missing_docs)]

pub mod key;
pub mod state;

pub use key::Key;
pub use state::{
    action, Action, Context, Delete, Mode, Modifiers, Motion, Prompt, Screen, State, Template, BOX,
};
