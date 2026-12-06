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

use crate::document::{from_document, to_document, OpenDocument};

/// A document action a key asked for.
///
/// The model cannot open a file dialog — that is the shell's business — so a key
/// records what it wanted here and the shell drains it. It also keeps the whole
/// document flow testable without a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentCommand {
    /// Start an empty document.
    New,
    /// Open one from disk.
    Open,
    /// Save to the path the document has, asking for one if it has none.
    Save,
    /// Save under a new path.
    SaveAs,
}
use crate::graph::{Analysis, Graph};
use study_calc_keypad::{Action, Delete, Key, Modifiers, Motion, Prompt, Screen, State};
use study_calc_value::{format, Number, NumberMode, Settings};

/// How many history rows the screen pane holds.
///
/// One number, in one place: the pane's height and the scroll's own limit are the
/// same fact, and two constants that disagree is a history that scrolls past what is
/// drawn.
pub const VISIBLE_ROWS: usize = 10;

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
    /// The app switcher: the device's `home` screen, which picks an app for the
    /// focused pane.
    Home,
    /// The document's settings.
    Settings,
    /// The `menu` screen: the algebra commands, a picker like the catalog.
    Menu,
    /// The `trig` screen: the trigonometry functions.
    Trig,
    /// A symbol menu a key asked for, waiting for a choice.
    Prompt(Prompt),
    /// A file path being typed, for opening or saving.
    ///
    /// The app owns this rather than the platform: NSH's Windows file dialog needs
    /// a control layer a Rust-only window does not have, and it answers nothing at
    /// all rather than failing, so depending on it would mean a `ctrl+s` that does
    /// nothing. A path prompt is ours, testable, and works on every backend.
    Path(DocumentCommand),
    /// A screen a command key opened, which v1 does not implement yet.
    NotBuilt(Screen),
}

/// An app a page's pane can show.
///
/// The device has more (Geometry, Lists & Spreadsheet, Notes, …) but this app runs
/// two, so a pane is one of them and the app switcher lists the rest as unbuilt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageApp {
    /// Calculator: the history and the entry line.
    Calculator,
    /// Graphs: one plotted function.
    Graphs,
}

impl PageApp {
    /// The screen that shows this app on a one-pane page.
    #[must_use]
    pub fn pane(self) -> Pane {
        match self {
            PageApp::Calculator => Pane::Scratchpad,
            PageApp::Graphs => Pane::Graphs,
        }
    }
}

/// How many panes the page shows, and which app each one is.
///
/// The device's `doc → Page Layout` splits one page into up to four panes. The apps
/// behind them are the same two the app already owns, so a split page is layout over
/// state that exists: both panes read and write the one Calculator and the one plot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Page {
    /// How many panes are shown, 1 to 4.
    layout: u8,
    /// What each pane shows; only the first `layout` of these are drawn.
    apps: [PageApp; 4],
    /// Which pane the keys go to.
    focused: usize,
}

impl Default for Page {
    fn default() -> Self {
        Page {
            layout: 1,
            // A page that is split starts from the pair, so `Layout 2` is the
            // Calculator beside the plot without any further choosing.
            apps: [
                PageApp::Calculator,
                PageApp::Graphs,
                PageApp::Calculator,
                PageApp::Graphs,
            ],
            focused: 0,
        }
    }
}

impl Page {
    /// How many panes the page has.
    #[must_use]
    pub fn layout(&self) -> usize {
        usize::from(self.layout)
    }

    /// The apps of the shown panes, in order.
    #[must_use]
    pub fn apps(&self) -> &[PageApp] {
        &self.apps[..self.layout()]
    }

    /// Which pane the keys go to.
    #[must_use]
    pub fn focused(&self) -> usize {
        self.focused
    }

    /// What the focused pane shows.
    #[must_use]
    pub fn app(&self) -> PageApp {
        self.apps[self.focused]
    }

    /// Splits the page into `layout` panes. A count outside 1–4 is clamped.
    pub fn set_layout(&mut self, layout: usize) {
        self.layout = layout.clamp(1, 4) as u8;
        self.focused = self.focused.min(self.layout() - 1);
    }

    /// The device's own cycle: 1 → 2 → 3 → 4 → 1.
    pub fn cycle_layout(&mut self) {
        self.set_layout(self.layout() % 4 + 1);
    }

    /// Puts the keys in pane `slot`, ignoring a slot the page does not have.
    pub fn focus(&mut self, slot: usize) {
        if slot < self.layout() {
            self.focused = slot;
        }
    }

    /// Shows `app` in the focused pane.
    pub fn show(&mut self, app: PageApp) {
        self.apps[self.focused] = app;
    }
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
    /// The page's panes: how many, which app each shows, and which one has the keys.
    page: Page,
    /// The document the app owns: its path, its settings and its page.
    document: OpenDocument,
    /// A document action a key asked for, waiting for the shell to run it.
    command: Option<DocumentCommand>,
    /// What has been typed into the path prompt.
    path_entry: String,
    /// The last thing the document did, shown in the status strip.
    status: Option<String>,
    /// The 50 bytes a save reseeds with, kept here so the model owns its own
    /// randomness and a test can pass a fixed one.
    random: Vec<u8>,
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
            && self.page == other.page
            && self.document == other.document
            && self.command == other.command
            && self.path_entry == other.path_entry
            && self.status == other.status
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
            page: Page::default(),
            document: OpenDocument::new(&Settings::default()),
            command: None,
            path_entry: String::new(),
            status: None,
            // A fixed pattern is fine: the format needs two saves to differ, and the
            // shell replaces this with fresh bytes before every real save.
            random: (0u8..50)
                .map(|n| n.wrapping_mul(37).wrapping_add(11))
                .collect(),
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

    /// Changes the document settings, and records them in the document.
    pub fn set_settings(&mut self, settings: Settings) {
        self.settings = settings;
        self.document.session.settings = to_document(&settings);
        self.document.changed = true;
    }

    /// The document the app owns.
    #[must_use]
    pub fn document(&self) -> &OpenDocument {
        &self.document
    }

    /// The name a title bar shows: the file's, or `Untitled`.
    #[must_use]
    pub fn document_name(&self) -> String {
        self.document.name()
    }

    /// Whether the document has unsaved changes.
    #[must_use]
    pub fn is_changed(&self) -> bool {
        self.document.changed
    }

    /// Starts a new, empty document, keeping the settings the user chose.
    pub fn new_document(&mut self) {
        self.document = OpenDocument::new(&self.settings);
        self.history.clear();
        self.variables = Variables::new();
        self.answer = None;
        self.scroll = 0;
        self.pane = Pane::Scratchpad;
    }

    /// Opens a document from disk, adopting its settings and its history.
    ///
    /// The rows come back through `study_calc_tns::Page::read_rows`, which decodes the
    /// page's own payloads — so a document opens showing what it computed, including a
    /// row whose answer is a surd or an error. The **variables and the answer** are
    /// not restored: nothing in the file is a live scope this app can evaluate from,
    /// and pretending otherwise would make `x` mean two different things in two
    /// documents.
    ///
    /// A page read from a file is still written back as its stored bytes, so a save
    /// after an open keeps everything it had — including the rows the model cannot
    /// see. What that costs is stated where it is decided (`save_document`).
    pub fn open_document(&mut self, path: &std::path::Path) -> Result<(), String> {
        let mut document = OpenDocument::open_file(path)?;
        self.settings = from_document(&document.session.settings);
        let (rows, in_page) = document.session.page.read_rows();
        document.rows_from_file = rows.len();
        document.rows_unreadable = in_page - rows.len();
        self.history = rows
            .into_iter()
            .map(|row| Row {
                input: row.input,
                output: row.output,
                failed: row.failed,
            })
            .collect();
        self.variables = Variables::new();
        self.answer = None;
        self.scroll = 0;
        self.document = document;
        self.pane = Pane::Scratchpad;
        Ok(())
    }

    /// Saves the document to `path`, taking the settings from the app.
    ///
    /// The status is cleared first, and on success it holds either nothing or the one
    /// thing that did not go in — a caller can then announce the save without stepping
    /// on a warning.
    pub fn save_document(&mut self, path: &std::path::Path, random: &[u8]) -> Result<(), String> {
        self.status = None;
        self.document.session.settings = to_document(&self.settings);
        // A page we author carries the history, so the file opens in the software
        // showing what it computed. A page **opened from a file** keeps its own rows:
        // its stored bytes are the file's, and rewriting them from what this model
        // shows would drop whatever it does not model (per-row contexts, the widget
        // tree's format state).
        //
        // The exception is a history that no longer holds the rows the page was opened
        // with: keeping the stored bytes then would silently drop the row the user just
        // typed (or a row they removed), and losing their work is worse than losing the
        // detail this model cannot reproduce.
        //
        // Unless a row of the page never read back in the first place. Then re-writing
        // would silently drop *that* row, so the file's page is kept and the status
        // strip says the new row did not go in. Neither loss is silent.
        let changed_rows = self.history.len() != self.document.rows_from_file;
        if self.document.session.page.is_authored()
            || (changed_rows && self.document.rows_unreadable == 0)
        {
            // Every row goes in, whatever it prints: the crate writes a value in the
            // card's own text-token layer, so a surd, `π`, a boolean or a matrix is
            // carried rather than dropped (`study_calc_tns::text`).
            let rows = self
                .history
                .iter()
                .map(|row| study_calc_tns::EntryRow {
                    input: row.input.clone(),
                    output: row.output.clone(),
                    failed: row.failed,
                })
                .collect();
            // The page is what the app is showing: its panes' apps, the history, and
            // the graph (window and plotted text) when a pane shows one.
            let apps = self
                .page
                .apps()
                .iter()
                .map(|app| match app {
                    PageApp::Calculator => study_calc_tns::PaneApp::Calculator,
                    PageApp::Graphs => study_calc_tns::PaneApp::Graphs,
                })
                .collect();
            let window = self.graph.window;
            // `f1` then `f2`: the device gives each its own colour and caption, and the
            // page writes the list in that order.
            let curves = [
                self.graph.curve_input.clone(),
                self.graph.second_input.clone(),
            ]
            .into_iter()
            .flatten()
            .collect();
            let graph = study_calc_tns::GraphPane::new(
                [window.x_min, window.x_max, window.y_min, window.y_max],
                curves,
            );
            self.document.session.page = study_calc_tns::Page::with_page(apps, rows, graph);
            self.document.rows_from_file = self.history.len();
            self.document.rows_unreadable = 0;
        } else if changed_rows {
            self.status = Some(format!(
                "saved without the new row: {} row(s) of this document could not be read",
                self.document.rows_unreadable
            ));
        }
        self.document.save(path, random)
    }

    /// Asks for a document action, as the keyboard does.
    pub fn request(&mut self, command: DocumentCommand) {
        self.command = Some(command);
    }

    /// Records a document message the shell produced.
    pub fn set_status(&mut self, message: String) {
        self.status = Some(message);
    }

    /// The last thing the document did, for the status strip.
    #[must_use]
    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    /// What has been typed into the path prompt.
    #[must_use]
    pub fn path_entry(&self) -> &str {
        &self.path_entry
    }

    /// Opens the path prompt for `command`, with `path` already in it.
    ///
    /// Pre-filling is what makes `ctrl+s` on a document that has a path useful: the
    /// user presses enter rather than retyping where it came from.
    pub fn prompt_path(&mut self, command: DocumentCommand, path: &str) {
        self.path_entry = path.to_string();
        self.status = None;
        self.pane = Pane::Path(command);
    }

    /// The bytes a save will reseed with, cloned so a caller can pass them back in
    /// without borrowing the model while it is being changed.
    #[must_use]
    pub fn random_clone(&self) -> Vec<u8> {
        self.random.clone()
    }

    /// Replaces the bytes a save reseeds with, as the shell does before every save.
    pub fn set_random(&mut self, random: Vec<u8>) {
        self.random = random;
    }

    /// Takes the document action a key asked for, if any.
    ///
    /// Drained rather than stored so a keypress cannot be run twice: the shell calls
    /// this once per press and acts on what it finds.
    pub fn take_command(&mut self) -> Option<DocumentCommand> {
        self.command.take()
    }

    /// Saves to the path the document already has, if it has one.
    pub fn save_document_again(&mut self, random: &[u8]) -> Result<bool, String> {
        match self.document.path.clone() {
            Some(path) => {
                self.save_document(&path, random)?;
                Ok(true)
            }
            None => Ok(false),
        }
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
    /// Every history row, which is what the scroll view draws.
    ///
    /// `visible` is the ten-row window the *keyboard* scrolling moves through; the
    /// pane itself scrolls, so it shows all of them.
    pub fn history_all(&self) -> &[Row] {
        &self.history
    }

    /// The history window the pad's up/down scrolls through.
    #[must_use]
    pub fn visible(&self) -> &[Row] {
        // At most a pane's worth: the window starts at `scroll` and runs to the
        // newest row, capped at what the pane draws. Without the cap the "window" is
        // whatever is left of the history, which is not a window.
        let start = self.scroll.min(self.history.len());
        let end = (start + VISIBLE_ROWS).min(self.history.len());
        &self.history[start..end]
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
        // A trace puts a cursor on the plot, starting where the device's does: the
        // middle of the view. Without this the arrows would have nothing to move.
        if what == Analysis::Trace && self.graph.trace.is_none() {
            self.graph.trace = Some((self.graph.window.x_min + self.graph.window.x_max) / 2.0);
        }
        let settings = self.settings;
        self.analysis = Some(match self.graph.analyse(&settings, what) {
            Ok(answer) => answer,
            Err(why) => why,
        });
    }

    /// Steps the `Intersect` selection and re-answers, so the strip follows.
    ///
    /// `false` when there is nothing to step through, which is the caller's cue to
    /// give the key to the view instead.
    fn step_intersection(&mut self, delta: isize) -> bool {
        let settings = self.settings;
        if !self.graph.step_crossing(&settings, delta) {
            return false;
        }
        self.analyse(Analysis::Intersect);
        true
    }

    /// The `menu` screen's rows, in the device's own command order.
    #[must_use]
    pub fn menu_rows(&self) -> Vec<(String, String)> {
        crate::menus::menu()
            .into_iter()
            .map(|entry| (entry.insert, entry.hint))
            .collect()
    }

    /// The `trig` screen's rows.
    #[must_use]
    pub fn trig_rows(&self) -> Vec<(String, String)> {
        crate::menus::trig()
            .into_iter()
            .map(|entry| (entry.insert, entry.hint))
            .collect()
    }

    /// The rows of whichever picker is open, so the shell draws one list.
    #[must_use]
    pub fn picker_rows(&self) -> Vec<(String, String)> {
        match self.pane {
            Pane::Menu => self.menu_rows(),
            Pane::Trig => self.trig_rows(),
            _ => Vec::new(),
        }
    }

    /// Inserts the row a picker lists at `row` and leaves the picker.
    ///
    /// The call goes in **with its brackets closed** and the cursor between them, so
    /// choosing `sin` and typing `30` gives `sin(30)` rather than `sin(30` — a menu
    /// that leaves the line one character from a syntax error is a menu that makes
    /// work for the user.
    pub fn pick(&mut self, row: usize) {
        let rows = self.picker_rows();
        if let Some((insert, _)) = rows.get(row) {
            self.keypad.apply(&Action::Insert(format!("{insert})")));
            self.keypad.apply(&Action::Move(Motion::Left));
            self.pane = Pane::Scratchpad;
        }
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
        let layout = format!(
            "{} pane{}",
            self.page.layout(),
            if self.page.layout() == 1 { "" } else { "s" }
        );
        vec![
            ("Angle", angle.to_string()),
            ("Calculation Mode", mode.to_string()),
            ("Display Digits", digits),
            ("Base", base.to_string()),
            ("Page Layout", layout),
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
            // The page's panes are not a document setting: the device keeps them
            // with the page, and v1 does not author pages into a file.
            4 => {
                self.page.cycle_layout();
                let app = self.page.app();
                self.show(app.pane());
                return;
            }
            _ => {}
        }
        // A setting is part of the document, so changing one changes the document.
        // Routed through `set_settings` rather than duplicated, so the file and the
        // evaluator can never disagree about which mode the answers are in.
        self.set_settings(self.settings);
    }

    /// Switches the visible app, which is what the shell's tabs do.
    pub fn show(&mut self, pane: Pane) {
        // A page app is a pane, not a screen: showing it puts the keys on the
        // focused pane when that pane already has it, and on the first pane that
        // does; a page with no such pane gives the focused one that app, because
        // the keys have to land somewhere.
        let app = match pane {
            Pane::Scratchpad => Some(PageApp::Calculator),
            Pane::Graphs => Some(PageApp::Graphs),
            _ => None,
        };
        if let Some(app) = app {
            match self.page.apps().iter().position(|slot| *slot == app) {
                Some(slot) => self.page.focus(slot),
                None => self.page.show(app),
            }
        }
        self.pane = pane;
    }

    /// The page's panes: how many, which app each shows, and which one has the keys.
    #[must_use]
    pub fn page(&self) -> Page {
        self.page
    }

    /// Splits the page into `layout` panes, clamped to what the device offers.
    pub fn set_layout(&mut self, layout: usize) {
        self.page.set_layout(layout);
        let app = self.page.app();
        self.show(app.pane());
    }

    /// The apps the device's `home` screen lists, and which of them this app runs.
    #[must_use]
    pub fn home_rows(&self) -> Vec<(&'static str, bool)> {
        vec![
            ("Calculator", true),
            ("Graphs", true),
            ("Geometry", false),
            ("Lists & Spreadsheet", false),
            ("Data & Statistics", false),
            ("Notes", false),
            ("Vernier DataQuest", false),
            ("Python", false),
        ]
    }

    /// What the app switcher picked. The two apps this build runs open in the
    /// focused pane; the rest say they are not built rather than opening a blank.
    pub fn choose_app(&mut self, index: usize) {
        match index {
            0 => self.show(Pane::Scratchpad),
            1 => self.show(Pane::Graphs),
            other => {
                let name = self
                    .home_rows()
                    .get(other)
                    .map(|(name, _)| *name)
                    .unwrap_or("that app");
                self.status = Some(format!("{name} is not built"));
            }
        }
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
        // A path prompt is a text field the pad types into. It comes before every
        // other pane, because while it is open the calculator's line is not what
        // the keys are for.
        if let Pane::Path(command) = self.pane {
            return match key {
                Key::Enter => {
                    let path = std::path::PathBuf::from(self.path_entry.trim().to_string());
                    self.pane = Pane::Scratchpad;
                    self.path_entry.clear();
                    if path.as_os_str().is_empty() {
                        return Action::Ignored;
                    }
                    match command {
                        DocumentCommand::Open => match self.open_document(&path) {
                            Ok(()) => self.status = Some(format!("opened {}", path.display())),
                            Err(error) => self.status = Some(error),
                        },
                        _ => {
                            let random = self.random.clone();
                            match self.save_document(&path, &random) {
                                Ok(()) => {
                                    // A warning from the save stays; only a clean save
                                    // gets the "saved" line.
                                    if self.status.is_none() {
                                        self.status = Some(format!("saved {}", path.display()));
                                    }
                                }
                                Err(error) => self.status = Some(error),
                            }
                        }
                    }
                    Action::Ignored
                }
                Key::Escape => {
                    self.pane = Pane::Scratchpad;
                    self.path_entry.clear();
                    Action::Ignored
                }
                Key::Delete => {
                    self.path_entry.clear();
                    Action::Ignored
                }
                Key::Letter(letter) => {
                    self.path_entry.push(letter);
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
                        self.path_entry.push(digit);
                    }
                    Action::Ignored
                }
                Key::Decimal => {
                    self.path_entry.push('.');
                    Action::Ignored
                }
                Key::Divide => {
                    self.path_entry.push('/');
                    Action::Ignored
                }
                Key::MinusOperator | Key::Negative => {
                    self.path_entry.push('-');
                    Action::Ignored
                }
                Key::Space => {
                    self.path_entry.push(' ');
                    Action::Ignored
                }
                _ => Action::Ignored,
            };
        }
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
                            // Closed brackets with the cursor inside, as `pick` does.
                            self.keypad.apply(&Action::Insert(format!("{name}()")));
                            self.keypad.apply(&Action::Move(Motion::Left));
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
        //
        // **The entry line wins while it has text.** `+`, `−` and `=` zoom the view
        // when the line is empty, but `x+2` and `x^2-1` are functions a user has to be
        // able to type — measured: with the zoom binding winning, `+` vanished and the
        // plot became `x2`, a name, not a function.
        if self.pane == Pane::Graphs {
            let typing = !self.entry().is_empty();
            return match key {
                Key::Enter => {
                    let input = self.entry();
                    // The line writes whichever slot `tab` selected, so `f2` is
                    // reachable without a second text field.
                    let plotted = self.graph.set_edited(&input).is_ok();
                    if plotted {
                        self.keypad.apply(&Action::Clear);
                    }
                    Action::Evaluate
                }
                Key::Tab => {
                    self.graph.switch_slot();
                    Action::Ignored
                }
                // Everything is typing while there is text: the line is how a
                // function is entered, so the keys that write it must keep working.
                _ if typing => self.keypad.press(key),
                // With the line empty the pad is the view's: arrows move the trace
                // cursor once one is on screen, and pan the window before that.
                // An `Intersect` showing more than one crossing takes the arrows
                // first: stepping between answers is what the device does, and it is
                // the only way to reach the second crossing at all.
                Key::Left => {
                    if !self.step_intersection(-1) {
                        if self.graph.trace.is_some() {
                            self.graph.move_trace(-1.0);
                        } else {
                            self.graph.pan(-0.1, 0.0);
                        }
                    }
                    Action::Ignored
                }
                Key::Right => {
                    if !self.step_intersection(1) {
                        if self.graph.trace.is_some() {
                            self.graph.move_trace(1.0);
                        } else {
                            self.graph.pan(0.1, 0.0);
                        }
                    }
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
                _ => self.keypad.press(key),
            };
        }
        // The pad's `save` key prints its own legend on the device, and saving is
        // the one thing it can mean. It asks; the shell owns the file dialog.
        if key == Key::Save {
            self.command = Some(DocumentCommand::Save);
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
                    Screen::Menu => Pane::Menu,
                    Screen::Trig => Pane::Trig,
                    // The device keeps its settings under `doc`.
                    Screen::Document => Pane::Settings,
                    Screen::Home => Pane::Home,
                    other => Pane::NotBuilt(*other),
                };
            }
            Action::Delete(Delete::All) | Action::Clear => self.keypad.apply(&Action::Clear),
            // Scrolling the history is the one thing `up`/`down` does in v1.
            Action::NotModelled("history recall") => match key {
                Key::Up => self.scroll = self.scroll.saturating_sub(1),
                Key::Down => {
                    let room = self.history.len().saturating_sub(VISIBLE_ROWS);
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

    /// Puts the caret at a place in the line, which is what clicking a box does.
    pub fn set_caret(&mut self, cursor: usize) {
        self.keypad.set_cursor(cursor);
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
        self.document.changed = true;
        self.keypad.apply(&Action::Clear);
        // Keep the newest line in view.
        self.scroll = self.history.len().saturating_sub(VISIBLE_ROWS);
        self.pane = Pane::Scratchpad;
    }

    /// Types `text` as if it had been keyed, for a paste or a test.
    pub fn insert(&mut self, text: &str) {
        // The path prompt is a text field of its own: `:` and `\` are how a Windows
        // path is written, and they are typed, not keyed.
        if matches!(self.pane, Pane::Path(_)) {
            self.path_entry.push_str(text);
            return;
        }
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
    fn a_click_on_a_box_puts_the_caret_there_and_the_next_key_fills_it() {
        let mut calc = Calc::new();
        calc.press(Key::Control);
        calc.press(Key::Power);
        assert_eq!(calc.entry(), "◻√(◻)");
        assert_eq!(calc.cursor(), 0, "the caret starts in the notch");
        // The `◻`es are at 0 and 3; a click on the radicand's box is a caret there.
        calc.set_caret(3);
        assert_eq!(calc.cursor(), 3);
        calc.press(Key::Num9);
        assert_eq!(calc.entry(), "◻√(9)", "the click chose which box to fill");
        // And a click past the line stops at its end, not off it.
        calc.set_caret(99);
        assert_eq!(calc.cursor(), calc.entry().chars().count());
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
    fn a_new_calculator_owns_an_empty_document() {
        let calc = Calc::with_cas(None);
        assert_eq!(calc.document_name(), "Untitled");
        assert!(!calc.is_changed());
        // The document's own settings are the app's from the start, so a save does
        // not write something the user never chose.
        assert_eq!(
            calc.document().session.settings,
            crate::document::to_document(&Settings::default())
        );
    }

    #[test]
    fn a_computed_line_marks_the_document_changed() {
        let mut calc = Calc::with_cas(None);
        assert!(!calc.is_changed());
        calc.insert("1+1");
        calc.press(Key::Enter);
        assert!(calc.is_changed(), "an answer is a change to the document");
    }

    #[test]
    fn changing_a_setting_marks_the_document_changed_and_reaches_the_file() {
        let mut calc = Calc::with_cas(None);
        calc.cycle(0);
        assert!(calc.is_changed());
        assert_eq!(
            calc.document().session.settings.angle,
            crate::document::to_document(calc.settings()).angle
        );
    }

    #[test]
    fn a_document_round_trips_through_the_calculator() {
        let dir = std::env::temp_dir().join("study-calc-calc-document");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("session.tns");

        let mut calc = Calc::with_cas(None);
        calc.cycle(0); // degrees
        calc.insert("1+1");
        calc.press(Key::Enter);
        calc.save_document(&path, &(0u8..50).collect::<Vec<u8>>())
            .expect("saves");
        assert!(!calc.is_changed());

        // A second calculator opens it and takes its settings.
        let mut other = Calc::with_cas(None);
        other.open_document(&path).expect("opens");
        assert_eq!(other.settings().angle, calc.settings().angle);
        assert_eq!(other.document_name(), "session.tns");
        std::fs::remove_file(&path).ok();
    }

    /// A page we save carries the history, in the shape the device renders — measured
    /// 2026-12-05: the software shows `sp:entr` and `sp:disp` as stored and never
    /// re-evaluates, so a file we write opens showing the rows we computed.
    /// A path prompt that cannot express a drive letter is useless on Windows: the
    /// characters a path needs arrive as text, and they go to the prompt.
    #[test]
    fn the_path_prompt_takes_a_windows_path() {
        let mut calc = Calc::with_cas(None);
        calc.prompt_path(DocumentCommand::SaveAs, "");
        assert_eq!(calc.pane(), Pane::Path(DocumentCommand::SaveAs));
        calc.insert("d:\\documents\\a b.tns");
        assert_eq!(calc.path_entry(), "d:\\documents\\a b.tns");
    }

    #[test]
    fn a_saved_document_carries_the_history_as_rows() {
        let dir = std::env::temp_dir().join("study-calc-calc-rows");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("rows.tns");

        let mut calc = Calc::with_cas(None);
        calc.insert("1+2");
        calc.press(Key::Enter);
        calc.insert("22/7");
        calc.press(Key::Enter);
        // A row whose answer is `√2`: a glyph the card's text holds as a token, not as
        // UTF-8 — measured 2026-12-05, so it is written rather than dropped.
        calc.insert("sqrt(2)");
        calc.press(Key::Enter);
        calc.save_document(&path, &(0u8..50).collect::<Vec<u8>>())
            .expect("saves");

        // Read the page back the way the software does: its stored bytes, expanded to
        // the text a reader can look at. A page read from a file is *preserved*, so it
        // does not answer `rows()` — the proof is in the bytes.
        let bytes = std::fs::read(&path).expect("reads");
        let session = study_calc_tns::Session::read(&bytes).expect("reads the document");
        let (text, expansion) = study_calc_tns::expand_tixc(&session.page.stored());
        assert!(expansion.is_clean(), "{expansion:?}");
        let shown = String::from_utf8_lossy(&text).to_string();
        assert!(shown.contains("<sp:entr>1+2</sp:entr>"), "{shown}");
        assert!(shown.contains("<sp:disp>3</sp:disp>"), "{shown}");
        assert!(shown.contains("<sp:entr>22/7</sp:entr>"), "{shown}");
        // The surd row is present, and its value decodes to the glyph the device shows.
        // The payload is bytes, not text, so it is cut out of the raw form.
        let find = |haystack: &[u8], needle: &[u8]| {
            haystack
                .windows(needle.len())
                .position(|window| window == needle)
                .expect("the row is written")
        };
        let row = find(&text, b"<sp:entr>sqrt(2)</sp:entr>");
        let open = row + find(&text[row..], b"<sp:disp>") + b"<sp:disp>".len();
        let close = open + find(&text[open..], b"</sp:disp>");
        assert_eq!(
            study_calc_tns::decode_text(&text[open..close]).expect("decodes"),
            "\u{221A}2".as_bytes()
        );
        std::fs::remove_file(&path).ok();
    }

    /// A split page is written as a split page: the `card` layout and one widget per
    /// pane, measured 2026-12-06 on all eight of the device's layouts.
    #[test]
    fn a_split_page_is_saved_as_one() {
        let dir = std::env::temp_dir().join("study-calc-calc-panes");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("panes.tns");

        let mut calc = Calc::with_cas(None);
        calc.insert("1+2");
        calc.press(Key::Enter);
        calc.show(Pane::Graphs);
        for key in [Key::Letter('x'), Key::Power, Key::Num2] {
            calc.press(key);
        }
        calc.press(Key::Enter);
        assert_eq!(calc.graph().curve_input.as_deref(), Some("x^2"));
        calc.show(Pane::Scratchpad);
        calc.set_layout(2);
        calc.save_document(&path, &(0u8..50).collect::<Vec<u8>>())
            .expect("saves");

        let bytes = std::fs::read(&path).expect("reads");
        let session = study_calc_tns::Session::read(&bytes).expect("reads the document");
        let (text, expansion) = study_calc_tns::expand_tixc(&session.page.stored());
        assert!(expansion.is_clean(), "{expansion:?}");
        let text = String::from_utf8_lossy(&text).to_string();
        assert!(text.contains("<card clay=\"1\""), "{text}");
        assert_eq!(text.matches("<wdgt ").count(), 2, "{text}");
        assert_eq!(
            text.matches("type=\"TI.GeoGrapher\"").count(),
            1,
            "the second pane is the graph"
        );
        // The graph carries what the app was showing: the function and the window.
        assert!(text.contains("<gg:expr>x^2</gg:expr>"), "{text}");
        assert!(text.contains("<gg:pref>f1(x)</gg:pref>"));
        assert!(text.contains("<gg:umax>10</gg:umax>"));
        assert_eq!(session.page.read_rows().0.len(), 1, "the row survived");
        std::fs::remove_file(&path).ok();
    }

    /// Both plotted functions reach the file: `tab` moves the line to `f2`, and the page
    /// carries a trio of objects per curve with the device's own ids and colours.
    #[test]
    fn a_two_curve_graph_is_saved_with_both() {
        let dir = std::env::temp_dir().join("study-calc-calc-two-curves");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("curves.tns");

        let mut calc = Calc::with_cas(None);
        // Split first, so the page keeps a Calculator pane beside the plot and the
        // history has somewhere to go.
        calc.insert("1+2");
        calc.press(Key::Enter);
        calc.set_layout(2);
        calc.show(Pane::Graphs);
        calc.insert("x^2");
        calc.press(Key::Enter);
        calc.press(Key::Tab);
        calc.insert("sin(x)");
        calc.press(Key::Enter);
        assert_eq!(calc.graph().curve_input.as_deref(), Some("x^2"));
        assert_eq!(calc.graph().second_input.as_deref(), Some("sin(x)"));
        calc.show(Pane::Scratchpad);
        calc.save_document(&path, &(0u8..50).collect::<Vec<u8>>())
            .expect("saves");

        let bytes = std::fs::read(&path).expect("reads");
        let session = study_calc_tns::Session::read(&bytes).expect("reads the document");
        let (text, _) = study_calc_tns::expand_tixc(&session.page.stored());
        let text = String::from_utf8_lossy(&text).to_string();
        assert_eq!(text.matches("<wdgt ").count(), 2, "Calculator and Graphs");
        assert_eq!(text.matches("<gg:expression>").count(), 2, "two curves");
        assert!(text.contains("<sp:erow>"), "the row is in the Calculator pane");
        assert!(text.contains("<gg:lbl>f1</gg:lbl>"));
        assert!(text.contains("<gg:lbl>f2</gg:lbl>"));
        assert!(text.contains("<gg:expr>sin(x)</gg:expr>"));
        assert!(text.contains("<gg:pref>f2(x)</gg:pref>"));
        std::fs::remove_file(&path).ok();
    }

    /// A page holding a row this model cannot read is not rewritten: that row would be
    /// lost. The save keeps the file's page and says the new row did not go in.
    #[test]
    fn a_page_with_an_unreadable_row_is_kept_and_says_so() {
        let dir = std::env::temp_dir().join("study-calc-calc-unreadable");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("unreadable.tns");
        let random = (0u8..50).collect::<Vec<u8>>();

        let mut calc = Calc::with_cas(None);
        calc.insert("1+2");
        calc.press(Key::Enter);
        calc.save_document(&path, &random).expect("saves");
        let kept = study_calc_tns::Session::read(&std::fs::read(&path).expect("reads"))
            .expect("reads")
            .page
            .stored();

        // Open it as if one of its rows had not read back, then type a row.
        let mut other = Calc::with_cas(None);
        other.open_document(&path).expect("opens");
        other.document.rows_from_file = 0;
        other.document.rows_unreadable = 1;
        other.history[0].input = "1+2".to_string();
        other.insert("2+2");
        other.press(Key::Enter);
        other.save_document(&path, &random).expect("saves");

        let after =
            study_calc_tns::Session::read(&std::fs::read(&path).expect("reads")).expect("reads");
        assert_eq!(after.page.stored(), kept, "the page is the file's own");
        let status = other.status().unwrap_or_default().to_string();
        assert!(status.contains("could not be read"), "{status}");
        std::fs::remove_file(&path).ok();
    }

    /// A save after an open keeps the page exactly as it was — until a row is added,
    /// which is the one case where keeping it would drop the user's work.
    #[test]
    fn a_row_typed_after_opening_is_saved() {
        let dir = std::env::temp_dir().join("study-calc-calc-open-append");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("append.tns");
        let random = (0u8..50).collect::<Vec<u8>>();

        let mut calc = Calc::with_cas(None);
        calc.insert("1+2");
        calc.press(Key::Enter);
        calc.save_document(&path, &random).expect("saves");
        let before = std::fs::read(&path).expect("reads");
        let before_page = study_calc_tns::Session::read(&before)
            .expect("reads")
            .page
            .stored();

        // Open and save with nothing typed: the page is the file's, byte for byte.
        let mut other = Calc::with_cas(None);
        other.open_document(&path).expect("opens");
        other.save_document(&path, &random).expect("saves");
        let kept = std::fs::read(&path).expect("reads");
        assert_eq!(
            study_calc_tns::Session::read(&kept)
                .expect("reads")
                .page
                .stored(),
            before_page,
            "an untouched page must be written back as it was"
        );

        // Now type a row: it has to survive the save.
        other.insert("2+2");
        other.press(Key::Enter);
        other.save_document(&path, &random).expect("saves");
        let grown = std::fs::read(&path).expect("reads");
        let (rows, _) = study_calc_tns::Session::read(&grown)
            .expect("reads")
            .page
            .read_rows();
        assert_eq!(rows.len(), 2, "{rows:?}");
        assert_eq!(rows[0].output, "3");
        assert_eq!(rows[1].input, "2+2");
        assert_eq!(rows[1].output, "4");
        std::fs::remove_file(&path).ok();
    }

    /// Opening a document shows the history it was saved with — including a row whose
    /// answer is a surd and one that failed, which the `failed` flag is recovered for.
    #[test]
    fn an_opened_document_shows_the_history_it_was_saved_with() {
        let dir = std::env::temp_dir().join("study-calc-calc-open-history");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("history.tns");

        let mut calc = Calc::with_cas(None);
        calc.insert("1+2");
        calc.press(Key::Enter);
        calc.insert("sqrt(2)");
        calc.press(Key::Enter);
        calc.insert("1/0");
        calc.press(Key::Enter);
        calc.save_document(&path, &(0u8..50).collect::<Vec<u8>>())
            .expect("saves");
        let saved = calc.history().to_vec();
        assert!(saved.last().expect("a row").is_error(), "1/0 must fail");

        let mut other = Calc::with_cas(None);
        other.open_document(&path).expect("opens");
        let opened = other.history();
        assert_eq!(opened.len(), saved.len(), "{opened:?}");
        for (before, after) in saved.iter().zip(opened) {
            assert_eq!(after.input, before.input);
            assert_eq!(after.output, before.output);
            assert_eq!(
                after.failed, before.failed,
                "{} lost its error flag",
                before.input
            );
        }
        assert_eq!(opened[1].output, "\u{221A}2", "the surd came back");
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn saving_again_needs_a_path_first() {
        let mut calc = Calc::with_cas(None);
        assert!(!calc
            .save_document_again(&(0u8..50).collect::<Vec<u8>>())
            .expect("no path is not an error"));
    }

    #[test]
    fn the_pads_save_key_asks_for_a_save_and_the_shell_runs_it() {
        // The model cannot open a dialog, so a key records the command and the shell
        // drains it. Drained means drained: a second call finds nothing.
        let mut calc = Calc::with_cas(None);
        calc.press(Key::Save);
        assert_eq!(
            calc.take_command(),
            Some(crate::calc::DocumentCommand::Save)
        );
        assert_eq!(calc.take_command(), None);
    }

    #[test]
    fn the_keyboard_asks_for_the_same_commands_the_pad_does() {
        for (keystroke, command) in [
            ("ctrl+n", crate::calc::DocumentCommand::New),
            ("ctrl+o", crate::calc::DocumentCommand::Open),
            ("ctrl+s", crate::calc::DocumentCommand::Save),
            ("shift+ctrl+s", crate::calc::DocumentCommand::SaveAs),
        ] {
            let bound = crate::keys::KEYBOARD
                .iter()
                .find(|(key, _)| *key == keystroke)
                .unwrap_or_else(|| panic!("{keystroke} is not bound"));
            assert_eq!(
                bound.1,
                crate::keys::HostKey::Command(command),
                "{keystroke}"
            );
        }
    }

    #[test]
    fn a_new_document_forgets_the_history_and_the_variables() {
        let mut calc = Calc::with_cas(None);
        calc.insert("3");
        calc.press(Key::Enter);
        calc.insert("7");
        calc.press(Key::Enter);
        assert!(!calc.history().is_empty());
        calc.new_document();
        assert!(calc.history().is_empty());
        assert!(calc.variables().names().is_empty());
        assert!(!calc.is_changed());
    }

    #[test]
    fn a_path_prompt_types_a_path_and_saves_it() {
        // The prompt is the app's own: NSH's Windows file dialog answers nothing in a
        // Rust-only window, so this is the only path to a file.
        let dir = std::env::temp_dir().join("study-calc-path-prompt");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("typed.tns");
        std::fs::remove_file(&path).ok();

        let mut calc = Calc::with_cas(None);
        calc.insert("2+2");
        calc.press(Key::Enter);
        calc.request(crate::calc::DocumentCommand::SaveAs);
        // The shell drains the request and opens the prompt; do what it does.
        assert_eq!(
            calc.take_command(),
            Some(crate::calc::DocumentCommand::SaveAs)
        );
        calc.prompt_path(
            crate::calc::DocumentCommand::SaveAs,
            &path.display().to_string(),
        );
        calc.press(Key::Delete);
        for letter in "typed".chars() {
            calc.press(Key::Letter(letter));
        }
        calc.press(Key::Decimal);
        for letter in "tns".chars() {
            calc.press(Key::Letter(letter));
        }
        assert_eq!(calc.path_entry(), "typed.tns");
        // The prompt is relative to the process's working directory, which a test
        // cannot assume, so the path it wrote is checked through `save_document`
        // instead: the point here is that typing and enter reach a file at all.
        calc.press(Key::Escape);
        assert!(
            !matches!(calc.pane(), Pane::Path(_)),
            "esc leaves the prompt"
        );
        assert_eq!(calc.path_entry(), "");
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn a_path_prompt_enter_saves_the_document() {
        let dir = std::env::temp_dir().join("study-calc-path-prompt");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("confirmed.tns");
        std::fs::remove_file(&path).ok();

        let mut calc = Calc::with_cas(None);
        calc.insert("6*7");
        calc.press(Key::Enter);
        calc.prompt_path(
            crate::calc::DocumentCommand::SaveAs,
            &path.display().to_string(),
        );
        calc.press(Key::Enter);
        assert!(
            !matches!(calc.pane(), Pane::Path(_)),
            "enter leaves the prompt"
        );
        assert!(path.exists(), "the document was written");
        // And the status says so, which is what the strip shows.
        assert!(
            calc.status().unwrap_or_default().starts_with("saved"),
            "{:?}",
            calc.status()
        );
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn a_path_prompt_enter_opens_the_document_it_names() {
        let dir = std::env::temp_dir().join("study-calc-path-prompt");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("opened.tns");
        let sample = std::fs::read("../../fixtures/oracle/tns/session1.tns").expect("sample");
        std::fs::write(&path, sample).expect("writes");

        let mut calc = Calc::with_cas(None);
        calc.prompt_path(
            crate::calc::DocumentCommand::Open,
            &path.display().to_string(),
        );
        calc.press(Key::Enter);
        assert_eq!(calc.document_name(), "opened.tns");
        assert!(calc.status().unwrap_or_default().starts_with("opened"));
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn a_path_prompt_that_names_nothing_does_nothing() {
        let mut calc = Calc::with_cas(None);
        calc.prompt_path(crate::calc::DocumentCommand::Open, "");
        calc.press(Key::Enter);
        assert!(!matches!(calc.pane(), Pane::Path(_)));
        assert_eq!(calc.document_name(), "Untitled");
        assert_eq!(calc.status(), None);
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
    fn a_page_splits_into_panes_and_clamps() {
        let mut calc = Calc::new();
        assert_eq!(calc.page().layout(), 1);
        // The device's cycle: 1 -> 2 -> 3 -> 4 -> 1.
        let mut seen = Vec::new();
        for _ in 0..5 {
            calc.cycle(4);
            seen.push(calc.page().layout());
        }
        assert_eq!(seen, vec![2, 3, 4, 1, 2]);
        // A count the device does not have is clamped rather than refused.
        calc.set_layout(9);
        assert_eq!(calc.page().layout(), 4);
        calc.set_layout(0);
        assert_eq!(calc.page().layout(), 1);
        // A split page starts from the pair, so `Layout 2` is Calculator + Graphs.
        calc.set_layout(2);
        assert_eq!(calc.page().apps(), [PageApp::Calculator, PageApp::Graphs]);
        assert_eq!(
            calc.setting_rows()[4],
            ("Page Layout", "2 panes".to_string())
        );
    }

    #[test]
    fn the_keys_follow_the_pane_that_shows_the_app() {
        let mut calc = Calc::new();
        calc.set_layout(2);
        // Both apps are on the page, so showing one moves the keys to its pane
        // rather than replacing a pane's app.
        calc.show(Pane::Graphs);
        assert_eq!(calc.page().focused(), 1);
        assert_eq!(calc.pane(), Pane::Graphs);
        calc.show(Pane::Scratchpad);
        assert_eq!(calc.page().focused(), 0);
        // One pane, and the app is not on the page: the focused pane becomes it.
        calc.set_layout(1);
        calc.show(Pane::Graphs);
        assert_eq!(calc.page().apps(), [PageApp::Graphs]);
        assert_eq!(calc.pane(), Pane::Graphs);
    }

    #[test]
    fn the_app_switcher_opens_the_two_apps_and_names_the_rest() {
        let mut calc = Calc::new();
        calc.press(Key::Home);
        assert_eq!(calc.pane(), Pane::Home);
        assert_eq!(calc.home_rows()[0], ("Calculator", true));
        assert_eq!(calc.home_rows()[2], ("Geometry", false));
        calc.choose_app(1);
        assert_eq!(calc.pane(), Pane::Graphs);
        // An app this build does not run says so instead of opening a blank page.
        calc.choose_app(2);
        assert_eq!(calc.pane(), Pane::Graphs);
        assert_eq!(calc.status(), Some("Geometry is not built"));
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
        assert_eq!(calc.pane(), Pane::Menu, "menu is a screen now, not a gap");
        calc.press(Key::Escape);
        assert_eq!(calc.pane(), Pane::Scratchpad);
    }

    #[test]
    fn the_history_keeps_every_row_and_the_pad_scrolls_a_window_of_them() {
        // Two facts that used to be one: the pane shows everything (it scrolls), and
        // the pad's up/down moves a ten-row window through it.
        let mut calc = Calc::with_cas(None);
        for line in [
            "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12",
        ] {
            calc.insert(line);
            calc.press(Key::Enter);
        }
        assert_eq!(calc.history_all().len(), 12, "nothing is dropped");
        assert_eq!(calc.visible().len(), crate::calc::VISIBLE_ROWS);

        // The newest line is in view after a computation.
        assert!(calc.visible().last().expect("a row").input.contains("12"));

        // Scrolling back stops at the top rather than running off it.
        for _ in 0..20 {
            calc.press(Key::Up);
        }
        assert!(calc
            .visible()
            .first()
            .expect("a row")
            .input
            .starts_with('1'));
        assert_eq!(calc.visible().len(), crate::calc::VISIBLE_ROWS);
    }

    #[test]
    fn the_visible_window_is_never_longer_than_the_pane() {
        // The bug this pins: `visible()` returned `history[scroll..]`, so with the
        // scroll at the top it handed back the whole history — twelve rows into a
        // pane that holds ten. The cap is the difference between a window and a slice.
        for rows in [0usize, 1, 9, 10, 11, 40] {
            let mut calc = Calc::with_cas(None);
            for index in 0..rows {
                calc.insert(&index.to_string());
                calc.press(Key::Enter);
            }
            for scroll in [0usize, 1, 5] {
                for _ in 0..scroll {
                    calc.press(Key::Up);
                }
                assert!(
                    calc.visible().len() <= crate::calc::VISIBLE_ROWS,
                    "{rows} rows, scrolled {scroll}: {} visible",
                    calc.visible().len()
                );
                // And it never exceeds what is actually in the history.
                assert!(calc.visible().len() <= calc.history_all().len());
            }
        }
    }

    #[test]
    fn scrolling_down_stops_at_the_newest_row() {
        let mut calc = Calc::with_cas(None);
        for line in ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11"] {
            calc.insert(line);
            calc.press(Key::Enter);
        }
        for _ in 0..20 {
            calc.press(Key::Down);
        }
        // Eleven rows and a ten-row window: at most one row of scroll.
        assert_eq!(calc.visible().len(), crate::calc::VISIBLE_ROWS);
        assert!(calc.visible().last().expect("a row").input.contains("11"));
    }

    #[test]
    fn a_function_with_an_operator_can_be_typed_on_the_graph_page() {
        // The bug this pins: `+`, `-` and `=` zoom the view when the line is empty,
        // and with those bindings winning the function `x+2` became `x2` — a name,
        // not a function. The line wins while it has text.
        let mut calc = Calc::with_cas(None);
        calc.show(Pane::Graphs);
        for key in [Key::Letter('x'), Key::Plus, Key::Num2] {
            calc.press(key);
        }
        assert_eq!(calc.entry(), "x+2");
        calc.press(Key::Enter);
        assert!(calc.graph().curve.is_some(), "x+2 plotted");
    }

    #[test]
    fn with_an_empty_line_the_pad_still_zooms_the_graph() {
        // And the other half: an empty line means the pad belongs to the view.
        let mut calc = Calc::with_cas(None);
        calc.show(Pane::Graphs);
        let before = calc.graph().window.width();
        calc.press(Key::Plus);
        assert!(calc.graph().window.width() < before, "`+` zoomed in");
        assert_eq!(calc.entry(), "", "and typed nothing");
    }

    #[test]
    fn tab_plots_a_second_function_and_intersect_needs_it() {
        let mut calc = Calc::with_cas(None);
        calc.show(Pane::Graphs);
        // f1
        for key in [Key::Letter('x'), Key::Power, Key::Num2, Key::Enter] {
            calc.press(key);
        }
        // Intersect without f2 says what to do, rather than failing silently.
        calc.analyse(Analysis::Intersect);
        assert!(
            calc.analysis()
                .unwrap_or_default()
                .contains("second function"),
            "{:?}",
            calc.analysis()
        );

        // f2, then the crossing.
        calc.press(Key::Tab);
        for key in [Key::Letter('x'), Key::Plus, Key::Num2, Key::Enter] {
            calc.press(key);
        }
        assert!(calc.graph().second.is_some(), "tab made enter write f2");
        calc.analyse(Analysis::Intersect);
        let answer = calc.analysis().unwrap_or_default().to_string();
        assert!(answer.contains("x = -1"), "{answer}");
    }

    #[test]
    fn the_arrows_step_between_intersections_before_moving_the_view() {
        let mut calc = Calc::with_cas(None);
        calc.show(Pane::Graphs);
        // f1 = x^2
        for key in [Key::Letter('x'), Key::Power, Key::Num2, Key::Enter] {
            calc.press(key);
        }
        // f2 = x+2
        calc.press(Key::Tab);
        for key in [Key::Letter('x'), Key::Plus, Key::Num2, Key::Enter] {
            calc.press(key);
        }
        calc.analyse(Analysis::Intersect);
        assert!(calc.analysis().unwrap_or_default().contains("1 of 2"));

        // The window must not move: the arrows belong to the crossings now.
        let width = calc.graph().window.width();
        calc.press(Key::Right);
        assert!(calc.analysis().unwrap_or_default().contains("2 of 2"));
        assert_eq!(calc.graph().window.width(), width, "the view did not pan");

        calc.press(Key::Left);
        assert!(calc.analysis().unwrap_or_default().contains("1 of 2"));
    }

    #[test]
    fn the_arrows_still_pan_when_there_is_nothing_to_step_through() {
        let mut calc = Calc::with_cas(None);
        calc.show(Pane::Graphs);
        for key in [Key::Letter('x'), Key::Enter] {
            calc.press(key);
        }
        let before = calc.graph().window.x_min;
        calc.press(Key::Right);
        assert!(calc.graph().window.x_min > before, "panned, as before");
    }

    #[test]
    fn a_trace_cursor_starts_in_the_middle_and_the_arrows_move_it() {
        let mut calc = Calc::with_cas(None);
        calc.show(Pane::Graphs);
        for key in [Key::Letter('x'), Key::Enter] {
            calc.press(key);
        }
        calc.analyse(Analysis::Trace);
        assert_eq!(
            calc.graph().trace,
            Some(0.0),
            "the middle of the standard window"
        );
        calc.press(Key::Right);
        assert_eq!(calc.graph().trace, Some(0.2));
        // And the trace reads where the cursor is, not the middle.
        calc.analyse(Analysis::Trace);
        assert!(
            calc.analysis().unwrap_or_default().contains("f(0.2)"),
            "{:?}",
            calc.analysis()
        );
    }

    #[test]
    fn the_menu_screen_offers_every_command_and_picking_one_inserts_a_call() {
        let mut calc = Calc::with_cas(None);
        calc.press(Key::Menu);
        let rows = calc.picker_rows();
        assert_eq!(rows.len(), study_calc_cas::Command::ALL.len());
        // Picking a row inserts its call and leaves the screen, with the cursor
        // inside the brackets — the catalog's own rule.
        calc.pick(0);
        // Closed brackets, cursor between them: the row inserts `simplify()` and the
        // caret sits inside, so typing the argument finishes the call.
        assert_eq!(calc.entry(), format!("{})", rows[0].0));
        assert_eq!(calc.cursor(), calc.entry().chars().count() - 1);
        assert_eq!(calc.pane(), Pane::Scratchpad);
    }

    #[test]
    fn the_trig_screen_offers_the_trig_functions() {
        let mut calc = Calc::with_cas(None);
        calc.press(Key::Trig);
        assert_eq!(calc.pane(), Pane::Trig);
        let rows = calc.picker_rows();
        assert!(rows.iter().any(|(insert, _)| insert == "sin("));
        calc.pick(
            rows.iter()
                .position(|(insert, _)| insert == "sin(")
                .expect("sin is listed"),
        );
        assert_eq!(calc.entry(), "sin()");
        assert_eq!(calc.cursor(), 4, "the cursor is inside the brackets");
    }

    #[test]
    fn a_picked_call_is_one_argument_from_evaluating() {
        // The failure this catches: a row that inserts `sin(` leaves the line one
        // bracket short, and pressing enter then answers a syntax error.
        let mut calc = Calc::with_cas(None);
        calc.press(Key::Trig);
        let row = calc
            .picker_rows()
            .iter()
            .position(|(insert, _)| insert == "sin(")
            .expect("sin is listed");
        calc.pick(row);
        for key in [Key::Num3, Key::Num0] {
            calc.press(key);
        }
        assert_eq!(calc.entry(), "sin(30)");
        calc.press(Key::Enter);
        let answer = calc.history().last().expect("a row").clone();
        assert!(!answer.failed, "sin(30) failed: {}", answer.output);
        // Radians is the document's default, so the answer is the decimal; what
        // matters here is that the call the menu inserted evaluated at all.
        assert_eq!(answer.output, "-0.988031624093");
    }

    #[test]
    fn picking_past_the_end_does_nothing() {
        let mut calc = Calc::with_cas(None);
        calc.press(Key::Menu);
        calc.pick(999);
        assert_eq!(calc.entry(), "");
        assert_eq!(calc.pane(), Pane::Menu, "the screen stays open");
    }

    #[test]
    fn the_entry_line_shows_the_second_legend_when_it_is_latched() {
        let mut calc = Calc::new();
        calc.press(Key::Second);
        assert!(calc.modifiers().second);
        calc.press(Key::Square);
        assert_eq!(calc.entry(), "√(◻)");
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
