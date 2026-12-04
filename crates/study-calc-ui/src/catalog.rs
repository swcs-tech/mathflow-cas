//! The function catalog: what the engine can actually answer.
//!
//! The device's own catalog is 557 menu entries — groups, wizards and labels as well
//! as commands — and `docs/spec/catalog-status.md` is the measured diff against it.
//! What this screen lists is narrower and more useful: **every function the engine
//! has**, from `study-calc-eval`'s own registry, so the catalog can never promise
//! something that answers `unknown function`.
//!
//! It is data, so the list is testable without a window.

use study_calc_eval::{Arity, FUNCTIONS};

/// The catalog as the device's menu shows it: alphabetical, one name per row, with
/// the argument shape beside it.
#[must_use]
pub fn entries() -> Vec<(String, String)> {
    let mut rows: Vec<(String, String)> = FUNCTIONS
        .iter()
        .map(|function| (function.name.to_string(), shape(function.arity)))
        .collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows.dedup();
    rows
}

/// The entries whose name contains `needle`, in the same order.
///
/// The device filters as you type in its catalog; this is that filter, and it is the
/// reason a 100-entry list is usable on a keypad.
#[must_use]
pub fn matching(needle: &str) -> Vec<(String, String)> {
    let needle = needle.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return entries();
    }
    entries()
        .into_iter()
        .filter(|(name, _)| name.to_ascii_lowercase().contains(&needle))
        .collect()
}

/// How a function wants its arguments: `f()` says the count.
fn shape(arity: Arity) -> String {
    match arity {
        Arity::Fixed(count) => "()".repeat(0) + &format!("({count})"),
        Arity::Range(low, high) => format!("({low}–{high})"),
        Arity::AtLeast(low) => format!("({low}+)"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalog_lists_every_function_the_engine_has() {
        // The point of the screen: a function the evaluator knows must be reachable
        // from the menu, and one it does not must never appear.
        let listed: Vec<String> = entries().into_iter().map(|(name, _)| name).collect();
        for function in FUNCTIONS {
            assert!(
                listed.iter().any(|name| name == function.name),
                "{} is not in the catalog",
                function.name
            );
        }
        assert_eq!(listed.len(), FUNCTIONS.len().max(listed.len()));
    }

    #[test]
    fn the_catalog_is_alphabetical_and_has_no_duplicates() {
        let names: Vec<String> = entries().into_iter().map(|(name, _)| name).collect();
        let mut sorted = names.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(names, sorted);
    }

    #[test]
    fn filtering_narrows_the_list_and_ignores_case() {
        let all = entries().len();
        let narrowed = matching("SIN");
        assert!(!narrowed.is_empty());
        assert!(
            narrowed.len() < all,
            "a filter that matches everything is no filter"
        );
        assert!(narrowed
            .iter()
            .all(|(name, _)| name.to_lowercase().contains("sin")));
        // An empty needle is the whole list, which is what a cleared search shows.
        assert_eq!(matching("   ").len(), all);
    }

    #[test]
    fn a_name_with_no_match_is_an_empty_list_not_a_panic() {
        assert!(matching("zzzzNotAFunction").is_empty());
    }

    #[test]
    fn the_argument_shape_is_drawn_from_the_arity() {
        assert_eq!(shape(Arity::Fixed(2)), "(2)");
        assert_eq!(shape(Arity::Range(1, 3)), "(1–3)");
        assert_eq!(shape(Arity::AtLeast(1)), "(1+)");
    }
}
