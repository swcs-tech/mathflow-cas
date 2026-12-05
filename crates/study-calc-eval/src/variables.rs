//! The document's variables, and the entry-line rules that write them.
//!
//! The device has exactly **26** variables — the letters `a`–`z` — plus the
//! reserved constants `e`, `i` and `π`, which cannot be stored under. That is the
//! whole model, and it means a store can be a fixed array with no map, no
//! allocation and no borrow trouble: the names are `'static`, so the [`Scope`] the
//! evaluator wants can be handed out directly.
//!
//! Two entry-line forms write a variable, and both mean the same thing:
//!
//! ```
//! use study_calc_eval::Variables;
//! use study_calc_value::{format, Settings};
//!
//! let mut variables = Variables::new();
//! let settings = Settings::default();
//! // `3 → x`, the device's own store sign.
//! let stored = variables.evaluate("3 → x", &settings).expect("stores");
//! assert_eq!(format(&stored, &settings), "3");
//! // `:=x 3`, the keyboard form.
//! variables.evaluate(":=x 4", &settings).expect("stores");
//! let used = variables.evaluate("x^2", &settings).expect("evaluates");
//! assert_eq!(format(&used, &settings), "16");
//! ```
//!
//! ## `SortD`
//!
//! Measured on the device: `SortD` takes a **list variable**, not a literal —
//! `SortD({3,1,2})` answers `"Error: Argument must be a variable name."` — and it
//! sorts the variable in place. That makes it the one function that needs the
//! store, so it lives here rather than in the function table: the argument is read
//! as a *name* before any value is resolved.

use study_calc_parse::{parse_statement, Expr};
use study_calc_value::{format, MathError, Number, Settings};

use crate::{evaluate_in, evaluate_with_scope, EvalError, Scope};
use study_calc_cas::Cas;

/// The device's variables: `a`–`z`, and nothing else.
pub const NAMES: [&str; 26] = [
    "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s",
    "t", "u", "v", "w", "x", "y", "z",
];

/// The index of a name in [`NAMES`].
///
/// `e` and `i` sit in the table like any other letter — the *parser* is what
/// refuses to store under them, because they are constants. Keeping the table
/// honest means a lookup can never quietly skip a letter.
fn index_of(name: &str) -> Option<usize> {
    NAMES.iter().position(|known| *known == name)
}

/// A document's variables.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Variables {
    values: [Option<Number>; 26],
}

impl Variables {
    /// An empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The value stored under `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Number> {
        index_of(name).and_then(|index| self.values[index].as_ref())
    }

    /// Stores `value` under `name`, replacing what was there.
    ///
    /// `false` when the name is not one of the device's variables.
    pub fn set(&mut self, name: &str, value: Number) -> bool {
        match index_of(name) {
            Some(index) => {
                self.values[index] = Some(value);
                true
            }
            None => false,
        }
    }

    /// Forgets every variable, as the device's `Clear a–z` does.
    pub fn clear(&mut self) {
        self.values = Default::default();
    }

    /// The names that hold a value, in alphabetical order.
    #[must_use]
    pub fn names(&self) -> Vec<&'static str> {
        NAMES
            .iter()
            .zip(self.values.iter())
            .filter_map(|(name, value)| value.as_ref().map(|_| *name))
            .collect()
    }

    /// The store as the evaluator's [`Scope`], borrowing the static names.
    ///
    /// Handed out per evaluation rather than held, so the store stays the single
    /// owner of the values.
    #[must_use]
    pub fn scope(&self) -> Scope<'static> {
        let mut scope = Scope::default();
        for (name, value) in NAMES.iter().zip(self.values.iter()) {
            if let Some(value) = value {
                scope.set(name, value.clone());
            }
        }
        scope
    }

    /// [`Variables::evaluate`], letting the algebra system answer the commands it
    /// offers — `∫`, `Σ`, `lim`, `seq`, `factor`, `solve` and the rest.
    ///
    /// The command goes to the system whole, as it does at the CLI, so what a typed
    /// calculus sign means does not depend on which front end asked.
    pub fn evaluate_with(
        &mut self,
        input: &str,
        settings: &Settings,
        system: &mut dyn Cas,
    ) -> Result<Number, EvalError> {
        self.evaluate_with_system(input, settings, Some(system))
    }

    /// Evaluates one entry line, applying any store it performs.
    ///
    /// Three shapes are accepted, and the device treats all three as one line:
    /// a plain value (`1/3`), a store (`3 → x`, `:=x 3`), and `SortD name`.
    pub fn evaluate(&mut self, input: &str, settings: &Settings) -> Result<Number, EvalError> {
        self.evaluate_with_system(input, settings, None)
    }

    /// The one implementation behind both entry points.
    fn evaluate_with_system(
        &mut self,
        input: &str,
        settings: &Settings,
        system: Option<&mut dyn Cas>,
    ) -> Result<Number, EvalError> {
        let (expression, target) =
            parse_statement(input).map_err(|error| EvalError::Syntax(error.to_string()))?;

        // `SortD` reads a *name*, so it is answered before any value is resolved.
        if let Some((name, ascending)) = sort_call(&expression) {
            let value = self
                .get(&name)
                .cloned()
                .ok_or_else(|| EvalError::UnknownName(name.clone()))?;
            let sorted = sort_list(value, ascending)?;
            if !self.set(&name, sorted.clone()) {
                return Err(EvalError::UnknownName(name));
            }
            return Ok(sorted);
        }

        let scope = self.scope();
        let value = match system {
            Some(system) => evaluate_with_scope(&expression, settings, system, &scope)?,
            None => evaluate_in(&expression, settings, &scope)?,
        };
        if let Some(name) = target {
            if !self.set(&name, value.clone()) {
                return Err(EvalError::UnknownName(name));
            }
        }
        Ok(value)
    }

    /// Shows the store the way the device's variable list does: one per line.
    #[must_use]
    pub fn listing(&self, settings: &Settings) -> Vec<String> {
        NAMES
            .iter()
            .zip(self.values.iter())
            .filter_map(|(name, value)| {
                value
                    .as_ref()
                    .map(|value| format!("{name} = {}", format(value, settings)))
            })
            .collect()
    }
}

/// `SortD List1` / `SortA List1`, as `(name, ascending)`.
///
/// The device writes it with a space, so the grammar reads the juxtaposition as a
/// product (`SortD * List1`); the parenthesised form is a call. Both are the same
/// command, so both are recognised here.
fn sort_call(expression: &Expr) -> Option<(String, bool)> {
    let ascending = |name: &str| match name {
        "SortA" | "sortA" => Some(true),
        "SortD" | "sortD" => Some(false),
        _ => None,
    };
    match expression {
        Expr::Call(name, arguments) => {
            let ascending = ascending(name)?;
            match arguments.as_slice() {
                [Expr::Name(variable)] => Some((variable.clone(), ascending)),
                _ => None,
            }
        }
        // `SortD List1`: implicit multiplication of the command and the name.
        Expr::Bin(
            study_calc_parse::BinOp::Mul | study_calc_parse::BinOp::Implicit,
            left,
            right,
        ) => {
            let Expr::Name(name) = left.as_ref() else {
                return None;
            };
            let ascending = ascending(name)?;
            match right.as_ref() {
                Expr::Name(variable) => Some((variable.clone(), ascending)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// A list in the requested order.
fn sort_list(value: Number, ascending: bool) -> Result<Number, EvalError> {
    let Number::List(mut items) = value else {
        return Err(EvalError::NotAList("SortD".to_string()));
    };
    if items.iter().any(|item| item.to_f64().is_nan()) {
        return Err(EvalError::Math(MathError::Domain));
    }
    items.sort_by(|a, b| {
        let ordering = a.to_f64().total_cmp(&b.to_f64());
        if ascending {
            ordering
        } else {
            ordering.reverse()
        }
    });
    Ok(Number::List(items))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(variables: &mut Variables, input: &str) -> String {
        let settings = Settings::default();
        let value = variables
            .evaluate(input, &settings)
            .unwrap_or_else(|error| panic!("{input}: {error}"));
        format(&value, &settings)
    }

    #[test]
    fn both_store_forms_write_the_same_variable() {
        let mut variables = Variables::new();
        // `3 → x`: the device's own sign.
        assert_eq!(shown(&mut variables, "3 → x"), "3");
        assert_eq!(shown(&mut variables, "x + 1"), "4");
        // `:=x 4`: the keyboard form, sign first.
        assert_eq!(shown(&mut variables, ":=x 4"), "4");
        assert_eq!(shown(&mut variables, "x^2"), "16");
    }

    #[test]
    fn a_store_displays_its_value_like_the_device() {
        // The device shows `3` for `3 → x`, not merely storing silently.
        let mut variables = Variables::new();
        assert_eq!(shown(&mut variables, "1/3 → y"), "1/3");
        assert_eq!(
            variables.get("y"),
            Some(&Number::rational(num_rational::BigRational::new(
                1.into(),
                3.into()
            )))
        );
    }

    #[test]
    fn an_unknown_variable_is_an_error_not_a_zero() {
        let mut variables = Variables::new();
        let settings = Settings::default();
        assert!(matches!(
            variables.evaluate("zz + 1", &settings),
            Err(EvalError::UnknownName(_))
        ));
    }

    #[test]
    fn sort_descending_sorts_the_variable_in_place() {
        let mut variables = Variables::new();
        shown(&mut variables, "{3,1,2} → l");
        assert_eq!(shown(&mut variables, "SortD l"), "{3, 2, 1}");
        // The variable itself changed, which is the point of the name argument.
        assert_eq!(shown(&mut variables, "l"), "{3, 2, 1}");
        // And `SortA` is the other direction, on the same variable.
        assert_eq!(shown(&mut variables, "SortA l"), "{1, 2, 3}");
        assert_eq!(shown(&mut variables, "l"), "{1, 2, 3}");
    }

    #[test]
    fn sort_descending_refuses_a_literal_the_way_the_device_does() {
        // Measured: the device answers `"Error: Argument must be a variable name."`
        // for `SortD({3,1,2})`; ours refuses it too rather than sorting a temporary.
        let mut variables = Variables::new();
        let settings = Settings::default();
        let error = variables.evaluate("SortD({3,1,2})", &settings);
        assert!(error.is_err(), "{error:?}");
    }

    #[test]
    fn sort_descending_on_an_unset_variable_names_it() {
        let mut variables = Variables::new();
        let settings = Settings::default();
        assert!(matches!(
            variables.evaluate("SortD nothing", &settings),
            Err(EvalError::UnknownName(_))
        ));
    }

    #[test]
    fn the_reserved_constants_cannot_be_stored_under() {
        // `e` and `i` are constants; the parser refuses to name them as targets.
        let settings = Settings::default();
        let mut variables = Variables::new();
        for input in ["3 → e", "3 → i", "3 → pi"] {
            assert!(variables.evaluate(input, &settings).is_err(), "{input}");
        }
    }

    #[test]
    fn the_scope_and_the_store_agree() {
        let mut variables = Variables::new();
        shown(&mut variables, "7 → q");
        let scope = variables.scope();
        assert_eq!(scope.get("q"), variables.get("q"));
        assert_eq!(variables.names(), vec!["q"]);
    }

    #[test]
    fn clearing_forgets_everything() {
        let mut variables = Variables::new();
        shown(&mut variables, "1 → a");
        shown(&mut variables, "2 → b");
        assert_eq!(variables.names(), vec!["a", "b"]);
        variables.clear();
        assert!(variables.names().is_empty());
    }

    #[test]
    fn the_listing_shows_a_variable_the_way_the_variable_menu_does() {
        let mut variables = Variables::new();
        shown(&mut variables, "5 → k");
        assert_eq!(variables.listing(&Settings::default()), vec!["k = 5"]);
    }
}
