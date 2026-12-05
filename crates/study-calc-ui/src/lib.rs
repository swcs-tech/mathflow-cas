//! The desktop shell for `study-calc`.
//!
//! [`Calc`] holds the behaviour — the entry line, the history, the variables — and
//! this module only draws it and feeds it key presses. Nothing here decides what a
//! key means or what an answer is, which is what keeps the app testable without a
//! window.

#![deny(missing_docs)]

pub mod calc;
pub mod catalog;
pub mod document;
pub mod graph;
pub mod keys;
pub mod mathbox;
pub mod menus;
pub mod pad;
mod shell;

pub use calc::{Calc, Pane, Row};
pub use document::{from_document, to_document, OpenDocument};
pub use graph::Graph;
pub use keys::{HostKey, KEYBOARD};
pub use mathbox::{layout, MathBox};
pub use shell::App;
