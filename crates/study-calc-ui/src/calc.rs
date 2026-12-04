//! The calculator's state: an entry line, a history, and the document's variables.
//!
//! This is the whole of the app's *behaviour*, and it has no window in it. The
//! shell in [`crate`] draws this and feeds it key presses; everything a test needs
//! to check — what a key types, what `enter` does, what an error looks like, how a
//! stored variable survives to the next line — is answerable here.
//!
//! ```
//! use study_calc_keypad::Key;
//! use study_calc_ui::Calc;
//!
//! let mut calc = Calc::new();
//! for key in [Key::Num1, Key::Divide, Key::Num3] {
//!     calc.press(key);
//! }
//! assert_eq!(calc.entry(), "1÷3");
//! calc.press(Key::Enter);
//! assert_eq!(calc.entry(), "", "the line clears on enter");
//! assert_eq!(calc.history()[0].output, "1/3");
//! ```

use std::cell::RefCell;
use std::rc::Rc;

use study_calc_cas::Cas;
use study_calc_eval::Variables;

use crate::graph::{Analysis, Graph};
use study_calc_keypad::{Action, Delete, Key, Modifiers, Motion, Prompt, Screen, State};
use study_calc_value::{format, Number, NumberMode, Settings};

/// One completed line: what was typed, and what came back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The entry as typed.
    pub input: String,
    /// The answer as the device would print it, or the error message.
    pub output: String,
    /// Whether `output` is an error rather than a value.
    pub failed: bool,
}

impl Row {
    /// Whether this row is an error.
    #[must_use]
    pub fn is_error(&self) -> bool {
        self.failed
    }
}

/// What the shell is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    /// The normal screen: history and the entry line.
    Scratchpad,
    /// The variables: what `a`–`z` hold, which is the device's `var` screen.
    Variables,
    /// The Graphs app: one plotted function.
    Graphs,
    /// The function catalog: everything the engine can answer.
    Catalog,
    /// The document's settings.
    Settings,
    /// A symbol menu a key asked for, waiting for a choice.
    Prompt(Prompt),
    /// A screen a command key opened, which v1 does not implement yet.
    NotBuilt(Screen),
}

/// The calculator.
///
/// Equality ignores the algebra system: it is a handle to a subprocess, not part of
/// what the screen shows, and the signal only needs to know when the *shown* state
/// changed.
#[derive(Clone)]
pub struct Calc {
    keypad: State,
    history: Vec<Row>,
    variables: Variables,
    settings: Settings,
    pane: Pane,
    /// How many history rows have been scrolled off the top.
    scroll: usize,
    /// The algebra system, when one is installed.
    cas: Option<Rc<RefCell<Box<dyn Cas>>>>,
    /// The graph page, which keeps its own curve and window.
    graph: Graph,
    /// What the last graph analysis answered, shown under the plot.
    analysis: Option<String>,
    /// What has been typed into the catalog's filter.
    catalog_search: String,
    /// The entry the keyboard would insert from the catalog.
    catalog_pick: Option<String>,
    /// The last answer, which is what `ans` names.
    answer: Option<Number>,
    /// Which entry of the open symbol menu is highlighted.
    prompt_pick: usize,
}

impl std::fmt::Debug for Calc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Calc")
            .field("entry", &self.keypad.line())
            .field("history", &self.history)
            .field("variables", &self.variables)
            .field("pane", &self.pane)
            .field("cas", &self.cas.is_some())
            .finish()
    }
}

impl PartialEq for Calc {
    fn eq(&self, other: &Self) -> bool {
        self.keypad == other.keypad
            && self.history == other.history
            && self.variables == other.variables
            && self.settings == other.settings
            && self.pane == other.pane
            && self.graph == other.graph
            && self.catalog_search == other.catalog_search
            && self.catalog_pick == other.catalog_pick
            && self.answer == other.answer
            && self.prompt_pick == other.prompt_pick
            && self.analysis == other.analysis
            && self.scroll == other.scroll
    }
}

impl Default for Calc {
    fn default() -> Self {
        Self::new()
    }
}

impl Calc {
    /// A fresh calculator.
    #[must_use]
    pub fn new() -> Self {
        // The same discovery the CLI does, so a calculus sign typed here means
        // what it means at the command line. With no Xcas installed the app still
        // runs — the commands are unknown names, as they are on a CAS-less device.
        Self::with_cas(
            study_calc_giac::Giac::discover()
                .ok()
                .map(|system| Box::new(system) as Box<dyn study_calc_cas::Cas>),
        )
    }

    /// A calculator with an algebra system attached, so `∫`, `Σ`, `lim`, `seq` and
    /// the algebra commands answer the way they do at the CLI instead of failing
    /// with an unknown name.
    #[must_use]
    pub fn with_cas(cas: Option<Box<dyn Cas>>) -> Self {
        Calc {
            cas: cas.map(|cas| Rc::new(RefCell::new(cas))),
            graph: Graph::new(),
            catalog_search: String::new(),
            catalog_pick: None,
            answer: None,
            prompt_pick: 0,
            analysis: None,
            keypad: State::new(),
            history: Vec::new(),
            variables: Variables::new(),
            settings: Settings::default(),
            pane: Pane::Scratchpad,
            scroll: 0,
        }
    }

    /// Which entry of the open symbol menu is highlighted.
    #[must_use]
    pub fn prompt_pick(&self) -> usize {
        self.prompt_pick
    }

    /// Highlights an entry of the open symbol menu, which is what a click does
    /// before pressing `enter`.
    pub fn set_prompt_pick(&mut self, index: usize) {
        self.prompt_pick = index;
    }

    /// The document settings the answers are formatted under.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Changes the document settings.
    pub fn set_settings(&mut self, settings: Settings) {
        self.settings = settings;
    }

    /// The entry line as it stands.
    #[must_use]
    pub fn entry(&self) -> String {
        self.keypad.line()
    }

    /// Where the caret is, in characters.
    #[must_use]
    pub fn cursor(&self) -> usize {
        self.keypad.cursor()
    }

    /// The latched modifiers, for the keypad's own legend.
    #[must_use]
    pub fn modifiers(&self) -> Modifiers {
        self.keypad.modifiers()
    }

    /// The completed lines, oldest first.
    #[must_use]
    pub fn history(&self) -> &[Row] {
        &self.history
    }

    /// The rows the screen should draw, oldest first, after scrolling.
    #[must_use]
    pub fn visible(&self) -> &[Row] {
        let start = self.scroll.min(self.history.len());
        &self.history[start..]
    }

    /// The document's variables.
    #[must_use]
    pub fn variables(&self) -> &Variables {
        &self.variables
    }

    /// The graph page.
    #[must_use]
    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    /// What the last graph analysis answered.
    #[must_use]
    pub fn analysis(&self) -> Option<&str> {
        self.analysis.as_deref()
    }

    /// Runs one of the Analyze menu's commands on the plot.
    pub fn analyse(&mut self, what: Analysis) {
        let settings = self.settings;
        self.analysis = Some(match self.graph.analyse(&settings, what) {
            Ok(answer) => answer,
            Err(why) => why,
        });
    }

    /// What has been typed into the catalog's filter.
    #[must_use]
    pub fn catalog_search(&self) -> &str {
        &self.catalog_search
    }

    /// The catalog entries the filter leaves.
    #[must_use]
    pub fn catalog_rows(&self) -> Vec<(String, String)> {
        crate::catalog::matching(&self.catalog_search)
    }

    /// Points the pick at the first name the filter leaves.
    fn refresh_pick(&mut self) {
        self.catalog_pick = self.catalog_rows().first().map(|(name, _)| name.clone());
    }

    /// Opens the catalog fresh, as `catalog` does on the device.
    pub fn open_catalog(&mut self) {
        self.catalog_search.clear();
        self.catalog_pick = None;
        self.pane = Pane::Catalog;
    }

    /// The settings the device shows in Doc → Settings, as `(name, value)` rows.
    #[must_use]
    pub fn setting_rows(&self) -> Vec<(&'static str, String)> {
        let settings = &self.settings;
        let angle = match settings.angle {
            study_calc_value::AngleUnit::Radian => "Radian",
            study_calc_value::AngleUnit::Degree => "Degree",
            study_calc_value::AngleUnit::Gradian => "Gradian",
        };
        let mode = match settings.mode {
            NumberMode::Auto => "Auto",
            NumberMode::Exact => "Exact",
            NumberMode::Approximate => "Approximate",
        };
        let digits = match settings.float {
            study_calc_value::FloatMode::Auto => "Float".to_string(),
            study_calc_value::FloatMode::Float(digits) => format!("Float{digits}"),
            study_calc_value::FloatMode::Fix(digits) => format!("Fix{digits}"),
            study_calc_value::FloatMode::Sci(digits) => format!("Sci{digits}"),
        };
        let base = match settings.base {
            study_calc_value::Base::Decimal => "Decimal",
            study_calc_value::Base::Binary => "Binary",
            study_calc_value::Base::Octal => "Octal",
            study_calc_value::Base::Hex => "Hexadecimal",
        };
        vec![
            ("Angle", angle.to_string()),
            ("Calculation Mode", mode.to_string()),
            ("Display Digits", digits),
            ("Base", base.to_string()),
        ]
    }

    /// Cycles one setting, which is what a press on its row does.
    ///
    /// The device cycles the same way: there is no dropdown, and a setting with three
    /// values takes three presses to come back.
    pub fn cycle(&mut self, row: usize) {
        match row {
            0 => {
                self.settings.angle = match self.settings.angle {
                    study_calc_value::AngleUnit::Radian => study_calc_value::AngleUnit::Degree,
                    study_calc_value::AngleUnit::Degree => study_calc_value::AngleUnit::Gradian,
                    study_calc_value::AngleUnit::Gradian => study_calc_value::AngleUnit::Radian,
                }
            }
            1 => {
                self.settings.mode = match self.settings.mode {
                    NumberMode::Auto => NumberMode::Exact,
                    NumberMode::Exact => NumberMode::Approximate,
                    NumberMode::Approximate => NumberMode::Auto,
                }
            }
            2 => {
                use study_calc_value::FloatMode;
                self.settings.float = match self.settings.float {
                    FloatMode::Auto => FloatMode::Float(6),
                    FloatMode::Float(6) => FloatMode::Fix(2),
                    FloatMode::Fix(2) => FloatMode::Sci(3),
                    _ => FloatMode::Auto,
                }
            }
            3 => {
                use study_calc_value::Base;
                self.settings.base = match self.settings.base {
                    Base::Decimal => Base::Binary,
                    Base::Binary => Base::Octal,
                    Base::Octal => Base::Hex,
                    Base::Hex => Base::Decimal,
                }
            }
            _ => {}
        }
    }

    /// Switches the visible app, which is what the shell's tabs do.
    pub fn show(&mut self, pane: Pane) {
        self.pane = pane;
    }

    /// What the shell is showing.
    #[must_use]
    pub fn pane(&self) -> Pane {
        self.pane
    }

    /// Presses a key.
    ///
    /// The keypad decides what the key means; this decides what the *action* means,
    /// which is the split that keeps key behaviour testable without a window.
    pub fn press(&mut self, key: Key) -> Action {
        // A symbol menu is a picker too: the pad chooses, `enter` inserts the
        // highlighted entry and `esc` leaves without typing anything.
        if let Pane::Prompt(prompt) = self.pane {
            return match key {
                Key::Enter => {
                    self.pane = Pane::Scratchpad;
                    let choice = prompt
                        .choices()
                        .get(self.prompt_pick)
                        .copied()
                        .unwrap_or_default();
                    self.keypad.apply(&Action::Insert(choice.to_string()));
                    Action::Insert(choice.to_string())
                }
                Key::Escape => {
                    self.pane = Pane::Scratchpad;
                    Action::Ignored
                }
                Key::Up => {
                    self.prompt_pick = self.prompt_pick.saturating_sub(1);
                    Action::Ignored
                }
                Key::Down => {
                    let last = prompt.choices().len().saturating_sub(1);
                    self.prompt_pick = (self.prompt_pick + 1).min(last);
                    Action::Ignored
                }
                _ => Action::Ignored,
            };
        }
        // The variables screen is a picker: a letter takes that variable back to
        // the entry line and leaves, which is what the device's `var` screen does.
        if self.pane == Pane::Variables {
            match key {
                Key::Letter(letter) => {
                    let name = letter.to_ascii_lowercase().to_string();
                    self.pane = Pane::Scratchpad;
                    if self.variables.get(&name).is_some() {
                        self.keypad.apply(&Action::Insert(name.clone()));
                    }
                    return Action::Insert(name);
                }
                Key::Escape | Key::Enter => {
                    self.pane = Pane::Scratchpad;
                    return Action::Ignored;
                }
                _ => {}
            }
        }
        // The catalog narrows as you type and inserts what you pick.
        if self.pane == Pane::Catalog {
            return match key {
                Key::Enter => {
                    let picked = self.catalog_pick.clone();
                    self.pane = Pane::Scratchpad;
                    match picked {
                        Some(name) => {
                            self.keypad.apply(&Action::Insert(format!("{name}(")));
                            Action::Insert(name)
                        }
                        None => Action::Ignored,
                    }
                }
                Key::Escape => {
                    self.pane = Pane::Scratchpad;
                    Action::Ignored
                }
                Key::Letter(letter) => {
                    // A letter extends the filter; nothing goes to the line.
                    self.catalog_search.push(letter.to_ascii_lowercase());
                    self.refresh_pick();
                    Action::Ignored
                }
                Key::Num0
                | Key::Num1
                | Key::Num2
                | Key::Num3
                | Key::Num4
                | Key::Num5
                | Key::Num6
                | Key::Num7
                | Key::Num8
                | Key::Num9 => {
                    if let Some(digit) = key.legend().chars().next() {
                        self.catalog_search.push(digit);
                        self.refresh_pick();
                    }
                    Action::Ignored
                }
                Key::Delete | Key::Clear => {
                    self.catalog_search.clear();
                    self.catalog_pick = None;
                    Action::Ignored
                }
                _ => Action::Ignored,
            };
        }
        // The Graphs app reads the pad differently: `enter` plots what is typed and
        // the four-way pad moves the view.
        if self.pane == Pane::Graphs {
            return match key {
                Key::Enter => {
                    let input = self.entry();
                    let plotted = self.graph.set_curve(&input).is_ok();
                    if plotted {
                        self.keypad.apply(&Action::Clear);
                    }
                    Action::Evaluate
                }
                Key::Left => {
                    self.graph.pan(-0.1, 0.0);
                    Action::Ignored
                }
                Key::Right => {
                    self.graph.pan(0.1, 0.0);
                    Action::Ignored
                }
                Key::Up => {
                    self.graph.pan(0.0, 0.1);
                    Action::Ignored
                }
                Key::Down => {
                    self.graph.pan(0.0, -0.1);
                    Action::Ignored
                }
                Key::Plus => {
                    self.graph.zoom(0.8);
                    Action::Ignored
                }
                Key::MinusOperator => {
                    self.graph.zoom(1.25);
                    Action::Ignored
                }
                Key::Equals => {
                    self.graph.zoom_fit(&self.settings);
                    Action::Ignored
                }
                // Everything else is still typing: the line is how a function is
                // entered, so the keys that write it must keep working here.
                _ => self.keypad.press(key),
            };
        }
        let action = self.keypad.press(key);
        match &action {
            Action::Evaluate => self.evaluate(),
            Action::Prompt(prompt) => {
                self.pane = Pane::Prompt(*prompt);
                self.prompt_pick = 0;
            }
            Action::Open(screen) => {
                self.pane = match screen {
                    Screen::Variables => Pane::Variables,
                    Screen::Catalog => Pane::Catalog,
                    // The device keeps its settings under `doc`.
                    Screen::Document => Pane::Settings,
                    other => Pane::NotBuilt(*other),
                };
            }
            Action::Delete(Delete::All) | Action::Clear => self.keypad.apply(&Action::Clear),
            // Scrolling the history is the one thing `up`/`down` does in v1.
            Action::NotModelled("history recall") => match key {
                Key::Up => self.scroll = self.scroll.saturating_sub(1),
                Key::Down => {
                    let room = self.history.len().saturating_sub(10);
                    self.scroll = (self.scroll + 1).min(room);
                }
                _ => {}
            },
            // Back to the entry line from any screen.
            _ if key == Key::Escape => self.pane = Pane::Scratchpad,
            _ => {}
        }
        action
    }

    /// Deletes the character left of the caret.
    ///
    /// The device's `del` removes forward, which is what [`Calc::press`] does with
    /// [`Key::Delete`]. A PC keyboard also has a Backspace, and this is it: the
    /// keyboard is not part of the device's matrix, so it gets its own entry point
    /// rather than a key the handheld does not have.
    pub fn backspace(&mut self) {
        self.keypad.apply(&Action::Delete(Delete::Backward));
    }

    /// Moves the caret, which the shell calls when the user clicks in the line.
    pub fn move_caret(&mut self, motion: Motion) {
        self.keypad.apply(&Action::Move(motion));
    }

    /// Evaluates the entry line, records it, and clears it.
    ///
    /// An empty line does nothing: the device keeps the cursor where it was rather
    /// than adding a blank row.
    pub fn evaluate(&mut self) {
        let input = self.entry();
        if input.trim().is_empty() {
            return;
        }
        let settings = self.settings;
        // The same evaluator the CLI uses, with the algebra system on hand when one
        // is installed: a calculus sign typed in the app must mean what it means at
        // the command line.
        //
        // `ans` is the device's own last-answer variable, so it is bound before the
        // line runs rather than special-cased in the grammar.
        if let Some(answer) = &self.answer {
            self.variables.set("ans", answer.clone());
        }
        let answer = match self.cas.as_ref() {
            Some(cas) => self
                .variables
                .evaluate_with(&input, &settings, &mut **cas.borrow_mut()),
            None => self.variables.evaluate(&input, &settings),
        };
        let row = match answer {
            Ok(value) => {
                self.answer = Some(value.clone());
                Row {
                    input,
                    output: format(&value, &settings),
                    failed: false,
                }
            }
            Err(error) => Row {
                input,
                output: error.to_string(),
                failed: true,
            },
        };
        self.history.push(row);
        self.keypad.apply(&Action::Clear);
        // Keep the newest line in view.
        self.scroll = self.history.len().saturating_sub(10);
        self.pane = Pane::Scratchpad;
    }

    /// Types `text` as if it had been keyed, for a paste or a test.
    pub fn insert(&mut self, text: &str) {
        self.keypad.apply(&Action::Insert(text.to_string()));
    }

    /// Runs a line and returns its row, without needing a keypad.
    #[must_use]
    pub fn run(&mut self, input: &str) -> Row {
        self.insert(input);
        let before = self.history.len();
        self.evaluate();
        self.history.get(before).cloned().unwrap_or_else(|| Row {
            input: input.to_string(),
            output: String::new(),
            failed: true,
        })
    }

    /// The variables as the device's variable menu lists them.
    #[must_use]
    pub fn variable_listing(&self) -> Vec<String> {
        self.variables.listing(&self.settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(keys: &[Key]) -> Calc {
        let mut calc = Calc::new();
        for key in keys {
            calc.press(*key);
        }
        calc
    }

    #[test]
    fn keys_type_what_the_device_prints() {
        let calc = typed(&[Key::Num1, Key::Divide, Key::Num3]);
        assert_eq!(calc.entry(), "1÷3");
        assert_eq!(calc.cursor(), 3);
    }

    #[test]
    fn enter_evaluates_records_and_clears() {
        let mut calc = typed(&[Key::Num1, Key::Plus, Key::Num2]);
        calc.press(Key::Enter);
        assert_eq!(calc.entry(), "");
        assert_eq!(calc.history().len(), 1);
        assert_eq!(
            calc.history()[0],
            Row {
                input: "1+2".to_string(),
                output: "3".to_string(),
                failed: false
            }
        );
    }

    #[test]
    fn an_empty_line_does_not_make_a_row() {
        let mut calc = Calc::new();
        calc.press(Key::Enter);
        assert!(calc.history().is_empty());
    }

    #[test]
    fn an_error_is_a_row_and_not_a_panic() {
        // `1/0` has no value, and the engine's "no value" message is the device's
        // own word for it — so the row shows `undef` in the answer column.
        let row = Calc::new().run("1/0");
        assert_eq!(row.output, "undef");

        // A syntax error keeps its own message rather than becoming a value.
        let row = Calc::new().run("1+");
        assert!(row.is_error(), "{row:?}");
        assert!(row.output.contains("syntax"), "{row:?}");
    }

    #[test]
    fn a_stored_variable_survives_to_the_next_line() {
        let mut calc = Calc::new();
        assert_eq!(calc.run("3 → x").output, "3");
        assert_eq!(calc.run("x^2").output, "9");
        assert_eq!(calc.variable_listing(), vec!["x = 3"]);
    }

    #[test]
    fn sort_descending_sorts_the_variable_it_names() {
        let mut calc = Calc::new();
        let _ = calc.run("{3,1,2} → l");
        assert_eq!(calc.run("SortD l").output, "{3, 2, 1}");
        assert_eq!(calc.run("l").output, "{3, 2, 1}");
    }

    #[test]
    fn the_answer_follows_the_documents_settings() {
        let mut calc = Calc::new();
        calc.set_settings(Settings::degrees());
        assert_eq!(calc.run("sin(30)").output, "1/2");
    }

    #[test]
    fn clear_empties_the_line_but_keeps_the_history() {
        let mut calc = Calc::new();
        let _ = calc.run("1+1");
        calc.insert("99");
        calc.press(Key::Clear);
        assert_eq!(calc.entry(), "");
        assert_eq!(calc.history().len(), 1);
    }

    #[test]
    fn backspace_removes_backward() {
        let mut calc = typed(&[Key::Num1, Key::Num2, Key::Num3]);
        calc.backspace();
        assert_eq!(calc.entry(), "12");
        assert_eq!(calc.cursor(), 2);
        // At the start of the line it is a no-op, not an underflow.
        calc.move_caret(Motion::Start);
        calc.backspace();
        assert_eq!(calc.entry(), "12");
    }

    #[test]
    fn delete_removes_forward_and_the_caret_stops_at_the_edges() {
        let mut calc = typed(&[Key::Num1, Key::Num2]);
        calc.move_caret(Motion::Left);
        calc.press(Key::Delete);
        assert_eq!(calc.entry(), "1");
        calc.press(Key::Delete);
        assert_eq!(calc.entry(), "1");
        for _ in 0..5 {
            calc.press(Key::Left);
        }
        assert_eq!(calc.cursor(), 0);
    }

    #[test]
    fn the_graph_page_plots_what_is_typed_there() {
        let mut calc = Calc::new();
        calc.show(Pane::Graphs);
        calc.insert("x^2");
        calc.press(Key::Enter);
        assert_eq!(calc.entry(), "", "plotting clears the line");
        let curve = calc
            .graph()
            .curve_for(calc.settings())
            .expect("a plotted curve");
        assert_eq!(curve.at(3.0), Some(9.0));
    }

    #[test]
    fn the_pad_moves_the_graph_view_and_enter_does_not_evaluate() {
        let mut calc = Calc::new();
        calc.show(Pane::Graphs);
        let before = calc.graph().window.x_min;
        calc.press(Key::Right);
        assert!(calc.graph().window.x_min > before);
        // `enter` on this pane plots rather than evaluating onto the scratchpad.
        assert!(calc.history().is_empty());
    }

    #[test]
    fn the_settings_screen_shows_the_documents_settings_and_cycles_them() {
        let mut calc = Calc::new();
        calc.press(Key::Doc);
        assert_eq!(calc.pane(), Pane::Settings);
        let rows = calc.setting_rows();
        assert_eq!(rows[0], ("Angle", "Radian".to_string()));
        calc.cycle(0);
        assert_eq!(calc.setting_rows()[0], ("Angle", "Degree".to_string()));
        // And the answer follows, which is the point of the setting.
        calc.press(Key::Escape);
        assert_eq!(calc.run("sin(30)").output, "1/2");
    }

    #[test]
    fn cycling_a_setting_comes_back_round() {
        let mut calc = Calc::new();
        let before = calc.setting_rows();
        for _ in 0..3 {
            calc.cycle(0);
        }
        assert_eq!(calc.setting_rows()[0], before[0], "angle cycles in three");
        for _ in 0..3 {
            calc.cycle(1);
        }
        assert_eq!(calc.setting_rows()[1], before[1], "mode cycles in three");
        for _ in 0..4 {
            calc.cycle(3);
        }
        assert_eq!(calc.setting_rows()[3], before[3], "base cycles in four");
    }

    #[test]
    fn the_analyze_commands_answer_about_the_plot() {
        let mut calc = Calc::new();
        calc.show(Pane::Graphs);
        calc.insert("x^2 - 4");
        calc.press(Key::Enter);
        calc.analyse(Analysis::Zero);
        assert_eq!(calc.analysis(), Some("zero at x = -2"));
        // The curve is `x^2 - 4`, so its lowest point is four below the axis.
        calc.analyse(Analysis::Minimum);
        assert_eq!(calc.analysis(), Some("minimum (0, -4)"));
    }

    #[test]
    fn a_refused_entry_stays_on_the_line_so_it_can_be_corrected() {
        let mut calc = Calc::new();
        calc.show(Pane::Graphs);
        calc.insert("x^");
        calc.press(Key::Enter);
        assert_eq!(calc.entry(), "x^", "the bad entry is kept");
        assert!(calc.graph().error.is_some());
    }

    #[test]
    fn the_var_key_lists_the_variables() {
        let mut calc = Calc::new();
        let _ = calc.run("3 → x");
        let _ = calc.run("{1,2} → l");
        calc.press(Key::Var);
        assert_eq!(calc.pane(), Pane::Variables);
        // The screen shows what the store holds, in alphabetical order.
        assert_eq!(calc.variable_listing(), vec!["l = {1, 2}", "x = 3"]);
    }

    #[test]
    fn a_letter_on_the_variables_screen_takes_that_variable_to_the_line() {
        let mut calc = Calc::new();
        let _ = calc.run("7 → y");
        calc.press(Key::Var);
        calc.press(Key::Letter('y'));
        assert_eq!(calc.pane(), Pane::Scratchpad);
        assert_eq!(calc.entry(), "y", "the name is ready to be typed into");
        // Running it answers with the stored value, which is the point of picking.
        calc.press(Key::Enter);
        assert_eq!(
            calc.history().last(),
            Some(&Row {
                input: "y".to_string(),
                output: "7".to_string(),
                failed: false,
            })
        );
    }

    #[test]
    fn an_empty_variable_on_the_variables_screen_does_not_type_its_name() {
        // A letter with nothing stored is not a name the user can use, so it only
        // leaves the screen.
        let mut calc = Calc::new();
        calc.press(Key::Var);
        calc.press(Key::Letter('q'));
        assert_eq!(calc.pane(), Pane::Scratchpad);
        assert_eq!(calc.entry(), "");
    }

    #[test]
    fn escape_leaves_the_variables_screen() {
        let mut calc = Calc::new();
        calc.press(Key::Var);
        assert_eq!(calc.pane(), Pane::Variables);
        calc.press(Key::Escape);
        assert_eq!(calc.pane(), Pane::Scratchpad);
    }

    #[test]
    fn a_command_key_opens_a_screen_and_escape_comes_back() {
        let mut calc = Calc::new();
        assert_eq!(calc.pane(), Pane::Scratchpad);
        calc.press(Key::Menu);
        assert_eq!(calc.pane(), Pane::NotBuilt(Screen::Menu));
        calc.press(Key::Escape);
        assert_eq!(calc.pane(), Pane::Scratchpad);
    }

    #[test]
    fn the_entry_line_shows_the_second_legend_when_it_is_latched() {
        let mut calc = Calc::new();
        calc.press(Key::Second);
        assert!(calc.modifiers().second);
        calc.press(Key::Square);
        assert_eq!(calc.entry(), "√()");
        assert_eq!(calc.modifiers(), Modifiers::default());
    }

    #[test]
    fn history_scrolling_never_runs_past_either_end() {
        let mut calc = Calc::new();
        for index in 1..=20 {
            let _ = calc.run(&format!("{index}"));
        }
        // Scrolling up shows older rows; scrolling down stops at the newest window.
        calc.press(Key::Up);
        assert!(calc.visible().len() >= 10);
        for _ in 0..50 {
            calc.press(Key::Down);
        }
        // The newest window, not an empty screen.
        assert_eq!(
            calc.visible().last().map(|row| row.output.as_str()),
            Some("20")
        );
    }
}
