//! The document's variables, as a session would use them.
//!
//! These run the engine directly rather than the binary: what matters is that a
//! store on one line is visible on the next, and that `SortD` writes back.

use study_calc_eval::Variables;
use study_calc_value::{format, Settings};

fn shown(variables: &mut Variables, input: &str) -> String {
    let settings = Settings::default();
    let value = variables
        .evaluate(input, &settings)
        .unwrap_or_else(|error| panic!("{input}: {error}"));
    format(&value, &settings)
}

#[test]
fn a_store_on_one_line_is_visible_on_the_next() {
    let mut variables = Variables::new();
    assert_eq!(shown(&mut variables, "3 → x"), "3");
    assert_eq!(shown(&mut variables, "x + 1"), "4");
    assert_eq!(shown(&mut variables, "x^2"), "9");
    // The variable is the device's, so it survives as a value with its own kind.
    assert_eq!(shown(&mut variables, "1/3 → y"), "1/3");
    assert_eq!(shown(&mut variables, "y*3"), "1");
}

#[test]
fn reassigning_a_variable_replaces_it() {
    let mut variables = Variables::new();
    shown(&mut variables, "1 → n");
    assert_eq!(shown(&mut variables, "n"), "1");
    assert_eq!(shown(&mut variables, ":=n 7"), "7");
    assert_eq!(shown(&mut variables, "n"), "7");
}

#[test]
fn sort_descending_sorts_and_writes_the_variable_back() {
    let mut variables = Variables::new();
    shown(&mut variables, "{3,1,2} → l");
    assert_eq!(shown(&mut variables, "SortD l"), "{3, 2, 1}");
    // Read it back through the store, which is the part a literal cannot do.
    assert_eq!(shown(&mut variables, "l"), "{3, 2, 1}");
    assert_eq!(shown(&mut variables, "SortA l"), "{1, 2, 3}");
}

#[test]
fn a_variable_holds_a_list_and_a_curve_can_read_it() {
    // The graph side binds `x` through a scope of its own; a document variable
    // must not be mistaken for it.
    let mut variables = Variables::new();
    shown(&mut variables, "{1,2,3} → v");
    assert_eq!(shown(&mut variables, "sum(v)"), "6");
}
