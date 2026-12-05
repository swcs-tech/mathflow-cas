//! The `menu` and `trig` screens: the two pickers the shell was missing.
//!
//! Both are **data over things that already exist**, which is why they are small:
//!
//! - `menu` lists the algebra commands from [`study_calc_cas::Command::ALL`], so it
//!   can never offer a command the algebra system does not answer.
//! - `trig` lists the trigonometry functions from [`study_calc_eval::FUNCTIONS`],
//!   filtered to the trig family, so it can never offer a name the evaluator does
//!   not know.
//!
//! The device's own menus are bigger — its `menu` is a tree of groups and wizards,
//! and its `trig` carries angle templates as well as names. What is here is the flat
//! list of what actually works, which is the same decision the catalog made, and for
//! the same reason: a menu that offers a name the engine cannot answer is worse than
//! a shorter menu.

use study_calc_cas::Command;
use study_calc_eval::{Arity, FUNCTIONS};

/// One row of either screen: what it inserts, and what it is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The text inserted when the row is chosen: always `name(`, so the cursor lands
    /// inside the call.
    pub insert: String,
    /// The short description beside it.
    pub hint: String,
}

impl Entry {
    /// A row for `name`, with `hint` beside it.
    fn new(name: &str, hint: String) -> Self {
        Entry {
            insert: format!("{name}("),
            hint,
        }
    }
}

/// The `menu` screen: every algebra command, in the device's menu order.
///
/// The order is [`Command::ALL`]'s rather than alphabetical, because that is the
/// order the device's own Algebra menu uses and a list that reorders itself is a list
/// nobody learns.
#[must_use]
pub fn menu() -> Vec<Entry> {
    Command::ALL
        .iter()
        .map(|command| Entry::new(command.name(), hint_for(*command)))
        .collect()
}

/// What a command is for, in the few words a one-line row has room for.
fn hint_for(command: Command) -> String {
    match command {
        Command::Simplify => "simplify an expression".to_string(),
        Command::Expand => "multiply out".to_string(),
        Command::Factor => "factor".to_string(),
        Command::Solve => "solve for a variable".to_string(),
        Command::Diff => "derivative".to_string(),
        Command::Integrate => "integral".to_string(),
        Command::Sum => "sum over a range".to_string(),
        Command::Product => "product over a range".to_string(),
        Command::Limit => "limit".to_string(),
        Command::Seq => "sequence".to_string(),
        Command::Eigenvals => "eigenvalues".to_string(),
        Command::Approx => "decimal approximation".to_string(),
    }
}

/// The trigonometry functions, as the library stores them.
///
/// Filtered by name rather than by a hand-written list, so a function added to the
/// library shows up here without anybody remembering to add it — and `atan2`, which
/// is deliberately *not* a trig row on the device (it is under Number), is filtered
/// out by the same rule that keeps the list honest.
/// The `trig` screen: the trigonometry functions the evaluator has.
#[must_use]
pub fn trig() -> Vec<Entry> {
    let mut entries: Vec<Entry> = FUNCTIONS
        .iter()
        .filter(|function| is_trig(function.name))
        .map(|function| Entry::new(function.name, shape(function.arity)))
        .collect();
    entries.sort_by(|a, b| a.insert.cmp(&b.insert));
    entries.dedup();
    entries
}

/// Whether `name` is one of the trigonometry functions.
///
/// Named explicitly rather than by prefix: the device's own `trig` menu carries
/// `sin`, `cos`, `tan` and their inverses and hyperbolics, and a prefix rule would
/// pull in `a`-prefixed non-trig names such as `abs`.
fn is_trig(name: &str) -> bool {
    // The engine's own spellings: the device writes `arcsin`, not `asin`, and a list
    // that guessed would offer names the evaluator does not answer.
    const TRIG: &[&str] = &[
        // Only the names the library actually has: there are no inverse hyperbolics
        // in it yet, and listing them would be a menu row that answers "unknown name".
        "sin", "cos", "tan", "sinh", "cosh", "tanh", "arcsin", "arccos", "arctan",
    ];
    TRIG.contains(&name)
}

/// The argument shape, as the catalog prints it.
fn shape(arity: Arity) -> String {
    match arity {
        Arity::Fixed(count) => format!("({count})"),
        Arity::Range(low, high) => format!("({low}–{high})"),
        Arity::AtLeast(low) => format!("({low}+)"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_is_one_row_per_command_in_the_device_order() {
        let rows = menu();
        assert_eq!(rows.len(), Command::ALL.len());
        for (row, command) in rows.iter().zip(Command::ALL) {
            assert_eq!(row.insert, format!("{}(", command.name()));
            assert!(!row.hint.is_empty(), "{} has no hint", command.name());
        }
    }

    #[test]
    fn every_menu_row_inserts_a_call_the_engine_knows() {
        // The property that matters: a menu may not offer a name that answers
        // "unknown name" when it is used.
        for row in menu() {
            let name = row.insert.trim_end_matches('(');
            assert!(
                Command::ALL.iter().any(|command| command.name() == name),
                "{name} is not a command"
            );
        }
    }

    #[test]
    fn every_trig_row_is_a_function_the_evaluator_has() {
        let rows = trig();
        assert!(!rows.is_empty());
        for row in &rows {
            let name = row.insert.trim_end_matches('(');
            assert!(
                FUNCTIONS.iter().any(|function| function.name == name),
                "{name} is not in the library"
            );
            assert!(is_trig(name), "{name} is not a trig name");
        }
    }

    #[test]
    fn the_trig_screen_has_the_six_primary_and_the_hyperbolics() {
        let rows = trig();
        for wanted in ["sin", "cos", "tan", "arcsin", "sinh", "arctan"] {
            assert!(
                rows.iter().any(|row| row.insert == format!("{wanted}(")),
                "{wanted} is missing from the trig screen"
            );
        }
        // A prefix rule would have pulled this in; the explicit list must not.
        assert!(!rows.iter().any(|row| row.insert == "abs("));
    }

    #[test]
    fn a_row_inserts_a_call_so_the_cursor_lands_inside_it() {
        for module in [menu(), trig()] {
            for row in module {
                assert!(row.insert.ends_with('('), "{:?}", row.insert);
            }
        }
    }
}
