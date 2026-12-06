//! The Graphs app's state: which function is plotted, and the window it is seen in.
//!
//! Behaviour only — no drawing and no window. What the canvas does is read this and
//! paint; everything a test needs (which expression is plotted, what it samples to,
//! how far the view pans) is answerable here.

use study_calc_graph::{sample, Curve, Point, Window};
use study_calc_parse::{parse, Expr};
use study_calc_value::Settings;

/// What the device's Analyze menu offers, as far as this page asks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Analysis {
    /// The curve's value at the middle of the view, which is where the trace starts.
    Trace,
    /// A zero inside the view.
    Zero,
    /// The lowest point inside the view.
    Minimum,
    /// The highest point inside the view.
    Maximum,
    /// The slope at the middle of the view, the device's `dy/dx`.
    Slope,
    /// Where the two plotted functions cross, which is the device's `Intersect`.
    Intersect,
}

/// The graph page.
#[derive(Clone, Debug, PartialEq)]
pub struct Graph {
    /// The plotted expression, once the user has entered one.
    pub curve: Option<Expr>,
    /// That expression **as typed**, which is what a document stores: a `.tns` holds
    /// the text the device parses, not a tree.
    pub curve_input: Option<String>,
    /// The second plotted expression, which `Intersect` needs.
    pub second: Option<Expr>,
    /// That expression as typed, for the document — the same reason as `curve_input`.
    pub second_input: Option<String>,
    /// Which of the two the entry line writes: `0` is `f1`, `1` is `f2`.
    pub editing: usize,
    /// Which crossing `Intersect` is showing, once it has found more than one.
    ///
    /// The device steps through the crossings with the pad; this is that cursor.
    /// `None` until an `Intersect` has run, and reset when the curves change.
    pub crossing: Option<usize>,
    /// Where the trace cursor is, once the user has moved it.
    ///
    /// `None` is the device's starting position, the middle of the view; a number is
    /// where the pad has since moved it.
    pub trace: Option<f64>,
    /// The visible rectangle.
    pub window: Window,
    /// Why the last entry was refused, if it was.
    pub error: Option<String>,
}

impl Default for Graph {
    fn default() -> Self {
        Graph {
            curve: None,
            curve_input: None,
            second: None,
            second_input: None,
            editing: 0,
            crossing: None,
            trace: None,
            window: Window::standard(),
            error: None,
        }
    }
}

impl Graph {
    /// An empty graph page on the device's standard window.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Plots `input` as `f(x)`.
    ///
    /// The expression is not evaluated here beyond the parse: a function may be
    /// undefined at some `x` and that is not an error, it is a gap in the curve.
    /// An expression that is not about `x` at all still plots — as a horizontal
    /// line — which is what the device does with `f1(x)=3`.
    pub fn set_curve(&mut self, input: &str) -> Result<(), String> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err("no expression".to_string());
        }
        match parse(trimmed) {
            Ok(expression) => {
                self.curve = Some(expression);
                self.curve_input = Some(trimmed.to_string());
                self.error = None;
                Ok(())
            }
            Err(error) => {
                let message = error.to_string();
                self.error = Some(message.clone());
                Err(message)
            }
        }
    }

    /// The curve, ready to sample.
    #[must_use]
    pub fn curve_for(&self, settings: &Settings) -> Option<Curve<'_>> {
        self.curve
            .as_ref()
            .map(|expression| Curve::new(expression, *settings))
    }

    /// The second curve, when one is plotted.
    #[must_use]
    pub fn second_curve_for(&self, settings: &Settings) -> Option<Curve<'_>> {
        self.second
            .as_ref()
            .map(|expression| Curve::new(expression, *settings))
    }

    /// Plots `input` into the slot the entry line is editing.
    pub fn set_edited(&mut self, input: &str) -> Result<(), String> {
        if self.editing == 1 {
            self.set_second(input)
        } else {
            self.set_curve(input)
        }
    }

    /// Plots `input` as `f2(x)`.
    pub fn set_second(&mut self, input: &str) -> Result<(), String> {
        match parse(input) {
            Ok(expression) => {
                self.second = Some(expression);
                self.second_input = Some(input.trim().to_string());
                // A different second curve has different crossings: keep nothing that
                // was said about the old one.
                self.crossing = None;
                self.error = None;
                Ok(())
            }
            Err(error) => {
                self.error = Some(error.to_string());
                Err(error.to_string())
            }
        }
    }

    /// Steps the `Intersect` selection by `delta`, wrapping round.
    ///
    /// Returns whether there was anything to step through, so a caller can leave the
    /// arrows to the view when there is not.
    pub fn step_crossing(&mut self, settings: &Settings, delta: isize) -> bool {
        let (Some(first), Some(second)) =
            (self.curve_for(settings), self.second_curve_for(settings))
        else {
            return false;
        };
        let found = crossings(&first, &second, self.window.x_min, self.window.x_max);
        if found.len() < 2 {
            return false;
        }
        let current = self.crossing.unwrap_or(0).min(found.len() - 1) as isize;
        let next = (current + delta).rem_euclid(found.len() as isize);
        self.crossing = Some(next as usize);
        true
    }

    /// Switches the entry line between `f1` and `f2`.
    pub fn switch_slot(&mut self) {
        self.editing = 1 - self.editing.min(1);
    }

    /// Moves the trace cursor by `steps` hundredths of the view's width.
    ///
    /// The first move starts from the middle, which is where the device's own trace
    /// begins, so the pad never jumps to an edge on its first press.
    pub fn move_trace(&mut self, steps: f64) {
        let width = self.window.width();
        let middle = (self.window.x_min + self.window.x_max) / 2.0;
        let from = self.trace.unwrap_or(middle);
        let to = (from + width * steps / 100.0).clamp(self.window.x_min, self.window.x_max);
        self.trace = Some(to);
    }

    /// `count` points across the window, `None` where the function has no value.
    #[must_use]
    pub fn points(&self, settings: &Settings, count: usize) -> Vec<Option<Point>> {
        match self.curve_for(settings) {
            Some(curve) => sample(&curve, &self.window, count),
            None => Vec::new(),
        }
    }

    /// Every crossing of the two curves inside the window, left to right.
    ///
    /// Empty when only one curve is plotted: a curve does not cross itself here.
    #[must_use]
    pub fn crossings(&self, settings: &Settings) -> Vec<f64> {
        match (self.curve_for(settings), self.second_curve_for(settings)) {
            (Some(first), Some(second)) => {
                crossings(&first, &second, self.window.x_min, self.window.x_max)
            }
            _ => Vec::new(),
        }
    }

    /// The second curve's points, for the plot.
    #[must_use]
    pub fn second_points(&self, settings: &Settings, count: usize) -> Vec<Option<Point>> {
        match self.second_curve_for(settings) {
            Some(curve) => sample(&curve, &self.window, count),
            None => Vec::new(),
        }
    }

    /// Pans the view by a fraction of itself, which is what the four-way pad does.
    pub fn pan(&mut self, dx: f64, dy: f64) {
        let (x, y) = (self.window.width() * dx, self.window.height() * dy);
        self.window = Window {
            x_min: self.window.x_min + x,
            x_max: self.window.x_max + x,
            y_min: self.window.y_min + y,
            y_max: self.window.y_max + y,
        };
    }

    /// Zooms about the centre: `factor` under 1 is closer in.
    pub fn zoom(&mut self, factor: f64) {
        let (cx, cy) = (
            (self.window.x_min + self.window.x_max) / 2.0,
            (self.window.y_min + self.window.y_max) / 2.0,
        );
        let half_width = self.window.width() / 2.0 * factor;
        let half_height = self.window.height() / 2.0 * factor;
        self.window = Window {
            x_min: cx - half_width,
            x_max: cx + half_width,
            y_min: cy - half_height,
            y_max: cy + half_height,
        };
    }

    /// Runs one analysis over the visible x range.
    ///
    /// The device asks the user to move a cursor to a bracket first; here the range
    /// is the view, which is the bracket a user has already chosen by zooming.
    pub fn analyse(&self, settings: &Settings, what: Analysis) -> Result<String, String> {
        let Some(curve) = self.curve_for(settings) else {
            return Err("nothing to analyse: plot a function first".to_string());
        };
        let (from, to) = (self.window.x_min, self.window.x_max);
        match what {
            Analysis::Trace => {
                // Where the pad has moved the cursor, or the middle of the view.
                let x = self.trace.unwrap_or((from + to) / 2.0).clamp(from, to);
                match curve.at(x) {
                    Some(y) => Ok(format!("f({}) = {}", number(x), number(y))),
                    None => Err(format!("no value at x = {}", number(x))),
                }
            }
            Analysis::Zero => match find_zero(&curve, from, to) {
                Some(x) => Ok(format!("zero at x = {}", number(x))),
                None => Err("no zero in view".to_string()),
            },
            Analysis::Minimum => match study_calc_graph::extremum(&curve, from, to, false) {
                Ok(point) => Ok(format!(
                    "minimum ({}, {})",
                    number(point.x),
                    number(point.y)
                )),
                Err(_) => Err("no minimum in view".to_string()),
            },
            Analysis::Maximum => match study_calc_graph::extremum(&curve, from, to, true) {
                Ok(point) => Ok(format!(
                    "maximum ({}, {})",
                    number(point.x),
                    number(point.y)
                )),
                Err(_) => Err("no maximum in view".to_string()),
            },
            Analysis::Intersect => {
                let Some(second) = self.second_curve_for(settings) else {
                    return Err(
                        "Intersect needs a second function: press tab and plot f2".to_string()
                    );
                };
                let crossings = crossings(&curve, &second, from, to);
                if crossings.is_empty() {
                    return Err("no intersection in view".to_string());
                }
                let index = self.crossing.unwrap_or(0).min(crossings.len() - 1);
                let x = crossings[index];
                // "1 of 2" is the part that tells the user there is another one to
                // step to; the device's own trace names its position the same way.
                Ok(if crossings.len() == 1 {
                    format!("intersection at x = {}", number(x))
                } else {
                    format!(
                        "intersection {} of {} at x = {}",
                        index + 1,
                        crossings.len(),
                        number(x)
                    )
                })
            }
            Analysis::Slope => {
                let x = (from + to) / 2.0;
                match study_calc_graph::derivative(&curve, x) {
                    Some(slope) => Ok(format!("dy/dx at {} = {}", number(x), number(slope))),
                    None => Err(format!("no slope at x = {}", number(x))),
                }
            }
        }
    }

    /// `ZoomFit`: frame the curve in the current x range.
    pub fn zoom_fit(&mut self, settings: &Settings) {
        let points = self.points(settings, 400);
        self.window = study_calc_graph::fit(&self.window, &points);
    }
}

/// Every crossing of two curves inside `[from, to]`, left to right.
///
/// The view is scanned, then each sign change is bisected — the same shape `zero`
/// needs, because [`study_calc_graph::intersect`] takes a *bracket* and a view can
/// hold several crossings while both of its ends sit on the same side.
fn crossings(first: &Curve<'_>, second: &Curve<'_>, from: f64, to: f64) -> Vec<f64> {
    const STEPS: usize = 400;
    let mut found = Vec::new();
    let gap = |x: f64| match (first.at(x), second.at(x)) {
        (Some(a), Some(b)) => Some(a - b),
        _ => None,
    };
    let Some(mut previous) = gap(from).map(|value| (from, value)) else {
        return found;
    };
    for index in 1..=STEPS {
        let x = from + (to - from) * index as f64 / STEPS as f64;
        let Some(value) = gap(x) else {
            continue;
        };
        if value == 0.0 {
            found.push(x);
        } else if (previous.1 < 0.0) != (value < 0.0) {
            if let Ok(root) = study_calc_graph::intersect(first, second, previous.0, x) {
                // A crossing found again by the next step is the same one.
                if found.last().is_none_or(|last| (last - root).abs() > 1e-6) {
                    found.push(root);
                }
            }
        }
        previous = (x, value);
    }
    found
}

/// The first crossing of two curves inside `[from, to]`.
///
/// A zero inside `[from, to]`: the first sign change, bisected.
///
/// The whole view is the bracket, so a scan comes first — `zero` needs a change of
/// sign inside the range it is given, and a view can hold several.
fn find_zero(curve: &Curve<'_>, from: f64, to: f64) -> Option<f64> {
    const STEPS: usize = 200;
    let mut previous = (from, curve.at(from)?);
    for index in 1..=STEPS {
        let x = from + (to - from) * index as f64 / STEPS as f64;
        let Some(y) = curve.at(x) else {
            continue;
        };
        if y == 0.0 {
            return Some(x);
        }
        if (previous.1 < 0.0) != (y < 0.0) {
            return study_calc_graph::zero(curve, previous.0, x).ok();
        }
        previous = (x, y);
    }
    None
}

/// A number as the device writes it: `2`, not `2.000000000`.
/// A number as an **axis label**: one decimal at most, and no trailing `.0`.
///
/// An axis carries a scale, not an answer: `4.466667` is noise on a tick, and the
/// device writes its own ticks as `-8`, `-6`, `4`. Two decimals is the most that can
/// sit in a grid cell without overlapping the next.
#[must_use]
pub fn axis_label(value: f64) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    if rounded == 0.0 {
        return "0".to_string();
    }
    let text = format!("{rounded:.2}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    trimmed.to_string()
}

/// A number as the device writes it in an answer: enough digits to be the answer,
/// no trailing zeros.
#[must_use]
pub fn number(value: f64) -> String {
    let text = format!("{value:.6}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-" {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings::default()
    }

    #[test]
    fn an_entered_expression_becomes_the_plotted_curve() {
        let mut graph = Graph::new();
        assert!(graph.curve.is_none());
        assert!(graph.set_curve("x^2").is_ok());
        // The tree prints itself in the engine's own spacing, so compare that way.
        assert_eq!(
            graph.curve.as_ref().map(ToString::to_string),
            Some(parse("x^2").expect("parses").to_string())
        );
        // The sample at x = 2 is what the parabola is worth there.
        let curve = graph.curve_for(&settings()).expect("a curve");
        assert_eq!(curve.at(2.0), Some(4.0));
    }

    #[test]
    fn a_syntax_error_is_reported_and_keeps_the_old_curve() {
        let mut graph = Graph::new();
        graph.set_curve("x^2").expect("plots");
        assert!(graph.set_curve("x^").is_err());
        assert!(graph.error.is_some());
        // The previous curve is still there: refusing an entry must not blank the page.
        assert!(graph.curve.is_some());
    }

    #[test]
    fn an_empty_curve_samples_to_nothing_but_does_not_fail() {
        let graph = Graph::new();
        assert!(graph.points(&settings(), 100).is_empty());
    }

    #[test]
    fn a_pole_is_a_gap_in_the_curve_not_an_error() {
        let mut graph = Graph::new();
        graph.set_curve("1/x").expect("plots");
        let points = graph.points(&settings(), 401);
        assert_eq!(points.len(), 401);
        // The middle sample lands on x = 0, where the device plots nothing.
        assert!(points.iter().filter(|point| point.is_none()).count() >= 1);
        assert!(points.iter().flatten().any(|point| point.y.is_finite()));
    }

    #[test]
    fn panning_moves_the_window_without_resizing_it() {
        let mut graph = Graph::new();
        let before = graph.window;
        graph.pan(0.1, 0.0);
        assert!(graph.window.x_min > before.x_min);
        assert!((graph.window.width() - before.width()).abs() < 1e-9);
        assert!((graph.window.height() - before.height()).abs() < 1e-9);
    }

    #[test]
    fn zooming_keeps_the_centre_and_scales_both_axes() {
        let mut graph = Graph::new();
        let centre = (
            (graph.window.x_min + graph.window.x_max) / 2.0,
            (graph.window.y_min + graph.window.y_max) / 2.0,
        );
        graph.zoom(0.5);
        assert!(
            (graph.window.width() / 2.0 - 5.0).abs() < 1e-9,
            "standard is 20 wide"
        );
        assert!(((graph.window.x_min + graph.window.x_max) / 2.0 - centre.0).abs() < 1e-9);
        assert!(((graph.window.y_min + graph.window.y_max) / 2.0 - centre.1).abs() < 1e-9);
    }

    #[test]
    fn the_zero_analysis_finds_the_first_crossing_in_view() {
        let mut graph = Graph::new();
        graph.set_curve("x^2 - 4").expect("plots");
        // The standard window holds both zeros; the first from the left is -2.
        let found = graph.analyse(&settings(), Analysis::Zero).expect("a zero");
        assert_eq!(found, "zero at x = -2");
    }

    #[test]
    fn the_extrema_are_found_inside_the_view() {
        let mut graph = Graph::new();
        graph.set_curve("x^2").expect("plots");
        assert_eq!(
            graph
                .analyse(&settings(), Analysis::Minimum)
                .expect("a minimum"),
            "minimum (0, 0)"
        );
        graph.set_curve("-(x-1)^2 + 3").expect("plots");
        assert_eq!(
            graph
                .analyse(&settings(), Analysis::Maximum)
                .expect("a maximum"),
            "maximum (1, 3)"
        );
    }

    #[test]
    fn trace_reads_the_middle_of_the_view() {
        let mut graph = Graph::new();
        graph.set_curve("x^2").expect("plots");
        // The standard window is symmetric, so the middle is x = 0.
        assert_eq!(
            graph
                .analyse(&settings(), Analysis::Trace)
                .expect("a point"),
            "f(0) = 0"
        );
    }

    #[test]
    fn the_slope_analysis_reads_the_middle_of_the_view() {
        let mut graph = Graph::new();
        graph.set_curve("x^2").expect("plots");
        // The standard window's middle is 0, where `x^2` is flat.
        assert_eq!(
            graph
                .analyse(&settings(), Analysis::Slope)
                .expect("a slope"),
            "dy/dx at 0 = 0"
        );
    }

    #[test]
    fn an_analysis_with_nothing_plotted_says_so() {
        let graph = Graph::new();
        let error = graph
            .analyse(&settings(), Analysis::Zero)
            .expect_err("refuses");
        assert!(error.contains("plot a function"));
    }

    #[test]
    fn a_curve_with_no_zero_in_view_is_reported() {
        let mut graph = Graph::new();
        graph.set_curve("x^2 + 1").expect("plots");
        assert!(graph.analyse(&settings(), Analysis::Zero).is_err());
    }

    #[test]
    fn zoom_fit_frames_a_curve_that_leaves_the_window() {
        let mut graph = Graph::new();
        graph.set_curve("x^2").expect("plots");
        let before = graph.window.y_max;
        graph.zoom_fit(&settings());
        // `x^2` over the standard x range reaches 100, well past the default 6.7.
        assert!(graph.window.y_max > before);
    }

    #[test]
    fn intersect_needs_a_second_function_and_then_finds_the_crossing() {
        let settings = Settings::default();
        let mut graph = Graph::new();
        graph.set_curve("x^2").expect("f1");
        // Without f2 there is nothing to intersect, and the message says what to do.
        let error = graph
            .analyse(&settings, Analysis::Intersect)
            .expect_err("needs f2");
        assert!(error.contains("second function"), "{error}");

        graph.set_second("x+2").expect("f2");
        // x^2 = x+2 at x = 2 and x = -1; the view is [-10,10], so the first crossing
        // the scan meets is the leftmost one.
        let answer = graph
            .analyse(&settings, Analysis::Intersect)
            .expect("crosses");
        assert!(
            answer.contains("x = -1") || answer.contains("x = -0.999"),
            "{answer}"
        );
    }

    #[test]
    fn intersect_through_the_entry_line_finds_a_real_crossing() {
        // The exact path the app takes: plot f1, switch slot, plot f2, intersect.
        let settings = Settings::default();
        let mut graph = Graph::new();
        graph.set_edited("x^2").expect("f1");
        graph.switch_slot();
        graph.set_edited("x+2").expect("f2");
        assert!(graph.curve.is_some() && graph.second.is_some());
        let answer = graph
            .analyse(&settings, Analysis::Intersect)
            .expect("crosses");
        assert!(
            answer.contains("x = -1") || answer.contains("x = -0.99"),
            "{answer}"
        );
    }

    #[test]
    fn the_entry_line_writes_whichever_slot_tab_selected() {
        let mut graph = Graph::new();
        graph.set_edited("x").expect("f1");
        assert!(graph.curve.is_some());
        assert!(graph.second.is_none());

        graph.switch_slot();
        graph.set_edited("2x").expect("f2");
        assert!(graph.second.is_some(), "tab made the line write f2");
        graph.switch_slot();
        graph.set_edited("x^3").expect("f1 again");
        assert!(graph.second.is_some(), "f2 is kept when the slot changes");
    }

    #[test]
    fn the_trace_cursor_starts_in_the_middle_and_the_steps_move_it() {
        let settings = Settings::default();
        let mut graph = Graph::new();
        graph.set_curve("x").expect("plots");
        // Nothing moved: the trace reads the middle, as the device does.
        let middle = graph.analyse(&settings, Analysis::Trace).expect("traces");
        assert!(middle.contains("f(0)"), "{middle}");

        // One step is a hundredth of the view: the standard window is 20 wide, so
        // the cursor lands at 0.2.
        graph.trace = Some(0.0);
        graph.move_trace(1.0);
        let moved = graph.analyse(&settings, Analysis::Trace).expect("traces");
        assert!(moved.contains("f(0.2)"), "{moved}");
    }

    #[test]
    fn the_trace_cursor_stops_at_the_edges() {
        let mut graph = Graph::new();
        graph.trace = Some(graph.window.x_max - 0.01);
        for _ in 0..10 {
            graph.move_trace(1.0);
        }
        assert_eq!(graph.trace, Some(graph.window.x_max));
    }

    #[test]
    fn an_axis_label_is_a_scale_not_an_answer() {
        // `4.466667` on a tick is noise; the device writes `-8`, `-6`, `4`.
        assert_eq!(axis_label(4.466_666_6), "4.47");
        assert_eq!(axis_label(-8.0), "-8");
        assert_eq!(axis_label(0.0), "0");
        assert_eq!(axis_label(-0.0), "0");
        assert_eq!(axis_label(2.0), "2");
        assert_eq!(axis_label(-2.233_333), "-2.23");
    }

    #[test]
    fn two_crossings_are_both_found_and_the_second_is_stepable() {
        // x^2 and x+2 cross at -1 and 2: naming only the leftmost was the gap.
        let settings = Settings::default();
        let mut graph = Graph::new();
        graph.set_curve("x^2").expect("f1");
        graph.set_second("x+2").expect("f2");
        let found = graph.crossings(&settings);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!((found[0] + 1.0).abs() < 1e-6, "{found:?}");
        assert!((found[1] - 2.0).abs() < 1e-6, "{found:?}");

        // The first answer names its position, so the user knows there is another.
        let first = graph
            .analyse(&settings, Analysis::Intersect)
            .expect("crosses");
        assert!(first.contains("1 of 2"), "{first}");

        // Stepping moves to the other one, and wraps.
        assert!(graph.step_crossing(&settings, 1));
        let second = graph
            .analyse(&settings, Analysis::Intersect)
            .expect("crosses");
        assert!(second.contains("2 of 2"), "{second}");
        assert!(second.contains("x = 2"), "{second}");
        assert!(graph.step_crossing(&settings, 1), "wraps to the first");
        let again = graph
            .analyse(&settings, Analysis::Intersect)
            .expect("crosses");
        assert!(again.contains("1 of 2"), "{again}");
    }

    #[test]
    fn one_crossing_says_so_plainly_and_does_not_step() {
        let settings = Settings::default();
        let mut graph = Graph::new();
        graph.set_curve("x").expect("f1");
        graph.set_second("0").expect("f2");
        let answer = graph
            .analyse(&settings, Analysis::Intersect)
            .expect("crosses");
        assert!(
            !answer.contains(" of "),
            "a single crossing needs no count: {answer}"
        );
        // Nothing to step to, so the arrows stay with the view.
        assert!(!graph.step_crossing(&settings, 1));
    }

    #[test]
    fn a_new_curve_forgets_the_selected_crossing() {
        // A selection is a fact about two particular curves; keeping it after one of
        // them changes would name a crossing that no longer exists.
        let settings = Settings::default();
        let mut graph = Graph::new();
        graph.set_curve("x^2").expect("f1");
        graph.set_second("x+2").expect("f2");
        graph
            .analyse(&settings, Analysis::Intersect)
            .expect("crosses");
        assert!(graph.step_crossing(&settings, 1));
        assert_eq!(graph.crossing, Some(1));

        graph.set_second("x+3").expect("a different f2");
        assert_eq!(graph.crossing, None);
    }
}
