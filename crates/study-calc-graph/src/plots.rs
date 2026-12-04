//! The graph types the device's Graphs app offers beyond a plain `y = f(x)`.
//!
//! Every one of these is still *numbers*, not drawing: a parametric or polar
//! curve is a list of points, an inequality is a predicate sampled into a mask, and
//! a statistics plot is a bucket count. The renderer decides what to do with them.
//!
//! The device calls these *Graph Entry/Edit* types and each has its own entry
//! template; the maths below is what each template means:
//!
//! | Type | The device's entry | Here |
//! | --- | --- | --- |
//! | Function | `f1(x)=` | [`Curve`](crate::Curve) |
//! | Parametric | `xp1(t)=`, `yp1(t)=` | [`Parametric`] |
//! | Polar | `r1(θ)=` | [`Polar`] |
//! | Sequence | `u1(n)=` with `u1(1)=` | [`Sequence`] |
//! | Scatter | two lists | [`Scatter`] |

use num_traits::ToPrimitive;
use study_calc_eval::{evaluate_in, Scope};
use study_calc_parse::Expr;
use study_calc_value::{Number, Settings};

use crate::{Curve, Point, Window};

/// A parametric curve: `(xp(t), yp(t))` over a parameter range.
#[derive(Clone, Copy, Debug)]
pub struct Parametric<'a> {
    /// `xp(t)`.
    pub x: &'a Expr,
    /// `yp(t)`.
    pub y: &'a Expr,
    /// The parameter's lower bound, which the device keeps per problem.
    pub t_min: f64,
    /// The parameter's upper bound.
    pub t_max: f64,
    /// The document settings the two expressions are read under.
    pub settings: Settings,
}

impl<'a> Parametric<'a> {
    /// A curve of `x` and `y` over `[t_min, t_max]`.
    #[must_use]
    pub fn new(x: &'a Expr, y: &'a Expr, t_min: f64, t_max: f64, settings: Settings) -> Self {
        Parametric {
            x,
            y,
            t_min,
            t_max,
            settings,
        }
    }

    /// One point, or `None` where either coordinate has no value.
    #[must_use]
    pub fn at(&self, t: f64) -> Option<Point> {
        let x = value_at(self.x, "t", t, &self.settings)?;
        let y = value_at(self.y, "t", t, &self.settings)?;
        Some(Point { x, y })
    }

    /// `count` points along the parameter range.
    #[must_use]
    pub fn sample(&self, count: usize) -> Vec<Option<Point>> {
        if count < 2 {
            return Vec::new();
        }
        (0..count)
            .map(|index| {
                let t = index as f64 / (count - 1) as f64;
                self.at(self.t_min + t * (self.t_max - self.t_min))
            })
            .collect()
    }
}

/// A polar curve: `r(θ)`, plotted as `(r cos θ, r sin θ)`.
///
/// The angle is in the document's unit, exactly as a trigonometric argument is, so
/// `r = 1` in degrees still traces a circle.
#[derive(Clone, Copy, Debug)]
pub struct Polar<'a> {
    /// `r(θ)`.
    pub radius: &'a Expr,
    /// Where `θ` starts.
    pub theta_min: f64,
    /// Where `θ` ends.
    pub theta_max: f64,
    /// The document settings, which decide the angle unit.
    pub settings: Settings,
}

impl<'a> Polar<'a> {
    /// A curve of `radius` over `[theta_min, theta_max]`.
    #[must_use]
    pub fn new(radius: &'a Expr, theta_min: f64, theta_max: f64, settings: Settings) -> Self {
        Polar {
            radius,
            theta_min,
            theta_max,
            settings,
        }
    }

    /// The point at `theta`, in cartesian coordinates.
    #[must_use]
    pub fn at(&self, theta: f64) -> Option<Point> {
        let radius = value_at(self.radius, "θ", theta, &self.settings)?;
        // The device's angle setting decides what `θ` means: degrees and radians
        // are the same *plot*, so the conversion is to radians here once.
        let radians = match self.settings.angle {
            study_calc_value::AngleUnit::Radian => theta,
            study_calc_value::AngleUnit::Degree => theta.to_radians(),
            study_calc_value::AngleUnit::Gradian => theta.to_radians() * 0.9,
        };
        Some(Point {
            x: radius * radians.cos(),
            y: radius * radians.sin(),
        })
    }

    /// `count` points along the angle range.
    #[must_use]
    pub fn sample(&self, count: usize) -> Vec<Option<Point>> {
        if count < 2 {
            return Vec::new();
        }
        (0..count)
            .map(|index| {
                let t = index as f64 / (count - 1) as f64;
                self.at(self.theta_min + t * (self.theta_max - self.theta_min))
            })
            .collect()
    }
}

/// A recurrence `u(n) = f(u(n−1), n)`, the device's `Sequence` graph type.
///
/// The device's sequences are first-order recurrences with an initial term, so the
/// entry is `u1(n) = …u1(n−1)…` plus `u1(1) = …`. Compound interest is the
/// textbook case: `u1(n) = 1.05·u1(n−1)`, `u1(1) = 100`.
#[derive(Clone, Copy, Debug)]
pub struct Sequence<'a> {
    /// The recurrence, which may read `n` and `u(n−1)`.
    pub step: &'a Expr,
    /// The first term, `u(1)`.
    pub first: f64,
    /// How many terms to compute.
    pub terms: usize,
    /// The document settings.
    pub settings: Settings,
}

impl<'a> Sequence<'a> {
    /// A sequence of `terms` terms from `first`.
    #[must_use]
    pub fn new(step: &'a Expr, first: f64, terms: usize, settings: Settings) -> Self {
        Sequence {
            step,
            first,
            terms,
            settings,
        }
    }

    /// The terms `u(1) … u(terms)`, `None` as soon as one has no value.
    ///
    /// Plotted as points `(n, u(n))`, which is what the device shows.
    #[must_use]
    pub fn terms(&self) -> Vec<Option<Point>> {
        let mut out = Vec::with_capacity(self.terms);
        let mut previous = self.first;
        for index in 1..=self.terms {
            if index == 1 {
                out.push(Some(Point {
                    x: 1.0,
                    y: previous,
                }));
                continue;
            }
            let mut scope = Scope::of("n", Number::approx(index as f64));
            scope.set("u", Number::approx(previous));
            let value = match evaluate_in(self.step, &self.settings, &scope) {
                Ok(Number::Exact(rational)) => rational.to_f64(),
                Ok(Number::Approx(value)) => Some(value),
                _ => None,
            };
            match value {
                Some(value) => {
                    previous = value;
                    out.push(Some(Point {
                        x: index as f64,
                        y: value,
                    }));
                }
                // A recurrence that stops being defined stops the sequence.
                None => {
                    out.push(None);
                    break;
                }
            }
        }
        out
    }
}

/// A scatter plot: two lists of the same length, one point each.
#[derive(Clone, Debug)]
pub struct Scatter {
    /// The x values.
    pub x: Vec<f64>,
    /// The y values.
    pub y: Vec<f64>,
}

impl Scatter {
    /// A scatter plot, or `None` when the lists differ in length — the device
    /// refuses that too.
    #[must_use]
    pub fn new(x: Vec<f64>, y: Vec<f64>) -> Option<Self> {
        (x.len() == y.len() && !x.is_empty()).then_some(Scatter { x, y })
    }

    /// The points, in list order.
    #[must_use]
    pub fn points(&self) -> Vec<Point> {
        self.x
            .iter()
            .zip(self.y.iter())
            .map(|(x, y)| Point { x: *x, y: *y })
            .collect()
    }
}

/// The `dy/dx` at `x`, plus where the second derivative changes sign: the
/// device's `Inflection` analysis.
///
/// The roots of the second derivative are found as sign changes of
/// [`crate::derivative`]'s central difference, which is what the device's
/// numerically-plotted analysis does too.
#[must_use]
pub fn inflection(curve: &Curve<'_>, from: f64, to: f64, count: usize) -> Vec<Point> {
    let count = count.max(3);
    let mut out = Vec::new();
    let mut previous: Option<(f64, f64)> = None;
    for index in 0..=count {
        let x = from + (to - from) * index as f64 / count as f64;
        let Some(second) = second_derivative(curve, x) else {
            previous = None;
            continue;
        };
        if let Some((previous_x, previous_value)) = previous {
            // A sign change bracketed by two samples: bisect it.
            if (previous_value < 0.0) != (second < 0.0) {
                if let Some(x) = bisect_derivative(curve, previous_x, x) {
                    if let Some(y) = curve.at(x) {
                        let point = Point { x, y };
                        // Do not report the same inflection twice.
                        if out
                            .last()
                            .is_none_or(|last: &Point| (last.x - x).abs() > 1e-6)
                        {
                            out.push(point);
                        }
                    }
                }
            }
        }
        previous = Some((x, second));
    }
    out
}

/// A central second difference, the cheapest thing that has the right sign.
fn second_derivative(curve: &Curve<'_>, x: f64) -> Option<f64> {
    let h = 1e-3 * (1.0 + x.abs());
    let left = curve.at(x - h)?;
    let middle = curve.at(x)?;
    let right = curve.at(x + h)?;
    Some((right - 2.0 * middle + left) / (h * h))
}

fn bisect_derivative(curve: &Curve<'_>, from: f64, to: f64) -> Option<f64> {
    let (mut left, mut right) = (from, to);
    let mut left_value = second_derivative(curve, left)?;
    for _ in 0..200 {
        let middle = (left + right) / 2.0;
        let middle_value = second_derivative(curve, middle)?;
        if middle_value == 0.0 || (right - left).abs() < 1e-10 {
            return Some(middle);
        }
        if (middle_value < 0.0) == (left_value < 0.0) {
            left = middle;
            left_value = middle_value;
        } else {
            right = middle;
        }
    }
    Some((left + right) / 2.0)
}

/// `Box Zoom`: a window drawn by dragging a rectangle over the current view.
///
/// The dragged corners are in *pixel* space, so the conversion divides by the
/// view's size; the device's own rule is that the new window is exactly the
/// rectangle, with the aspect ratio left alone.
#[must_use]
pub fn box_zoom(
    window: &Window,
    pixels_wide: u32,
    pixels_high: u32,
    from: (u32, u32),
    to: (u32, u32),
) -> Window {
    if pixels_wide == 0 || pixels_high == 0 {
        return *window;
    }
    let x_at = |px: u32| window.x_min + window.width() * f64::from(px) / f64::from(pixels_wide);
    let y_at = |py: u32| window.y_max - window.height() * f64::from(py) / f64::from(pixels_high);
    let (x1, x2) = (x_at(from.0.min(to.0)), x_at(from.0.max(to.0)));
    let (y1, y2) = (y_at(from.1.max(to.1)), y_at(from.1.min(to.1)));
    // A degenerate drag is not a zoom: fall back to the window we were given.
    if (x2 - x1).abs() < 1e-12 || (y2 - y1).abs() < 1e-12 {
        return *window;
    }
    Window {
        x_min: x1,
        x_max: x2,
        y_min: y1,
        y_max: y2,
    }
}

/// `ZoomData`: frame the data's own extent rather than the curve's.
///
/// The difference from [`crate::fit`] is the margin rule the device uses for
/// statistics: the axes are padded by 10 % and then extended so that both span at
/// least one unit, which keeps a single point from filling the screen with axis.
#[must_use]
pub fn zoom_data(points: &[Point]) -> Option<Window> {
    let mut x_low = f64::INFINITY;
    let mut x_high = f64::NEG_INFINITY;
    let mut y_low = f64::INFINITY;
    let mut y_high = f64::NEG_INFINITY;
    for point in points {
        if point.x.is_finite() && point.y.is_finite() {
            x_low = x_low.min(point.x);
            x_high = x_high.max(point.x);
            y_low = y_low.min(point.y);
            y_high = y_high.max(point.y);
        }
    }
    if !x_low.is_finite() || !y_low.is_finite() {
        return None;
    }
    let span = |low: f64, high: f64| {
        let margin = ((high - low) * 0.1).max(0.5);
        (low - margin, high + margin)
    };
    let (x_min, x_max) = span(x_low, x_high);
    let (y_min, y_max) = span(y_low, y_high);
    Window::new(x_min, x_max, y_min, y_max).ok()
}

/// A statistics plot's shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatPlot {
    /// Each data pair as one point.
    Scatter,
    /// A histogram: values in equal-width buckets.
    Histogram,
    /// A box plot, summarised by [`BoxSummary`].
    Box,
}

/// The five numbers a box plot draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxSummary {
    /// The smallest value.
    pub minimum: f64,
    /// The first quartile.
    pub q1: f64,
    /// The median.
    pub median: f64,
    /// The third quartile.
    pub q3: f64,
    /// The largest value.
    pub maximum: f64,
}

/// A box plot's five numbers, quartiles by the device's own method (the median of
/// each half, excluding the centre on an odd count).
#[must_use]
pub fn box_summary(values: &[f64]) -> Option<BoxSummary> {
    let mut sorted: Vec<f64> = values
        .iter()
        .copied()
        .filter(|value| value.is_finite())
        .collect();
    if sorted.is_empty() {
        return None;
    }
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let centre = median(&sorted)?;
    let half = sorted.len() / 2;
    let lower = &sorted[..half];
    // An odd count leaves the centre out of both halves.
    let upper = &sorted[sorted.len() - half..];
    Some(BoxSummary {
        minimum: sorted[0],
        q1: median(lower).unwrap_or(sorted[0]),
        median: centre,
        q3: median(upper).unwrap_or(sorted[sorted.len() - 1]),
        maximum: sorted[sorted.len() - 1],
    })
}

fn median(sorted: &[f64]) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let middle = sorted.len() / 2;
    Some(if sorted.len().is_multiple_of(2) {
        (sorted[middle - 1] + sorted[middle]) / 2.0
    } else {
        sorted[middle]
    })
}

/// A histogram: `(lower edge, count)` per bucket, across the data's own range.
#[must_use]
pub fn histogram(values: &[f64], buckets: usize) -> Vec<(f64, usize)> {
    if buckets == 0 {
        return Vec::new();
    }
    let finite: Vec<f64> = values
        .iter()
        .copied()
        .filter(|value| value.is_finite())
        .collect();
    if finite.is_empty() {
        return Vec::new();
    }
    let low = finite.iter().copied().fold(f64::INFINITY, f64::min);
    let high = finite.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let width = if (high - low).abs() < 1e-12 {
        1.0
    } else {
        (high - low) / buckets as f64
    };
    let mut counts = vec![0usize; buckets];
    for value in finite {
        // The top edge belongs to the last bucket, as the device draws it.
        let index = ((value - low) / width).floor() as usize;
        counts[index.min(buckets - 1)] += 1;
    }
    (0..buckets)
        .map(|index| (low + width * index as f64, counts[index]))
        .collect()
}

/// An inequality's truth at `x`, for shading: `y1(x) < y2(x)` when the entry is
/// `<`, and so on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relation {
    /// `<`, shaded below the curve.
    Less,
    /// `>`, shaded above it.
    Greater,
    /// `≤`.
    LessOrEqual,
    /// `≥`.
    GreaterOrEqual,
}

impl Relation {
    /// Whether `left` satisfies the relation against `right`.
    #[must_use]
    pub fn holds(self, left: f64, right: f64) -> bool {
        match self {
            Relation::Less => left < right,
            Relation::Greater => left > right,
            Relation::LessOrEqual => left <= right,
            Relation::GreaterOrEqual => left >= right,
        }
    }
}

/// Which cells of a grid the inequality shades, as a row-major mask.
///
/// `value(x)` is the curve the inequality is against; a cell is shaded when its
/// own y satisfies the relation. This is what a renderer fills, one row at a time.
#[must_use]
pub fn shade(
    curve: &Curve<'_>,
    window: &Window,
    columns: usize,
    rows: usize,
    relation: Relation,
) -> Vec<bool> {
    let mut mask = vec![false; columns * rows];
    if columns == 0 || rows == 0 {
        return mask;
    }
    for column in 0..columns {
        let x = window.x_min + window.width() * (column as f64 + 0.5) / columns as f64;
        let Some(boundary) = curve.at(x) else {
            continue;
        };
        for row in 0..rows {
            let y = window.y_max - window.height() * (row as f64 + 0.5) / rows as f64;
            mask[row * columns + column] = relation.holds(y, boundary);
        }
    }
    mask
}

/// The value of `expression` with `name` bound, as a plain number.
fn value_at(expression: &Expr, name: &str, value: f64, settings: &Settings) -> Option<f64> {
    let scope = Scope::of(name, Number::approx(value));
    match evaluate_in(expression, settings, &scope) {
        Ok(Number::Exact(rational)) => rational.to_f64(),
        Ok(Number::Approx(value)) => Some(value),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use study_calc_parse::parse;

    fn settings() -> Settings {
        Settings::default()
    }

    #[test]
    fn a_circle_in_pixels_is_a_parametric_curve() {
        let x = parse("cos(t)").expect("parses");
        let y = parse("sin(t)").expect("parses");
        let circle = Parametric::new(&x, &y, 0.0, std::f64::consts::TAU, settings());
        let points = circle.sample(9);
        let zero = points[0].expect("a point");
        assert!(zero.x - 1.0 < 1e-9, "starts at (1, 0)");
        let quarter = points[2].expect("a point");
        assert!(quarter.x.abs() < 1e-9 && (quarter.y - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_polar_radius_is_plotted_in_the_documents_angle_unit() {
        // `r = 2` is a circle of radius 2 in every angle mode.
        let radius = parse("2").expect("parses");
        for angle in [
            study_calc_value::AngleUnit::Radian,
            study_calc_value::AngleUnit::Degree,
        ] {
            let mut document = settings();
            document.angle = angle;
            let polar = Polar::new(
                &radius,
                0.0,
                if angle == study_calc_value::AngleUnit::Radian {
                    std::f64::consts::TAU
                } else {
                    360.0
                },
                document,
            );
            let point = polar.at(0.0).expect("a point");
            assert!((point.x - 2.0).abs() < 1e-9, "{angle:?}");
            assert!(point.y.abs() < 1e-9, "{angle:?}");
        }
    }

    #[test]
    fn a_sequence_is_a_recurrence_with_a_first_term() {
        // 5 % interest: u(n) = 1.05·u(n−1), u(1) = 100.
        let step = parse("1.05*u").expect("parses");
        let sequence = Sequence::new(&step, 100.0, 3, settings());
        let terms = sequence.terms();
        let third = terms[2].expect("three terms");
        assert!((third.y - 110.25).abs() < 1e-9);
        assert!((third.x - 3.0).abs() < 1e-9);
    }

    #[test]
    fn a_scatter_needs_two_equal_lists() {
        assert!(Scatter::new(vec![1.0, 2.0], vec![3.0, 4.0]).is_some());
        assert!(Scatter::new(vec![1.0], vec![3.0, 4.0]).is_none());
        assert!(Scatter::new(Vec::new(), Vec::new()).is_none());
    }

    #[test]
    fn an_inflection_is_where_the_second_derivative_changes_sign() {
        let expression = parse("x^3").expect("parses");
        let curve = Curve::new(&expression, settings());
        let points = inflection(&curve, -2.0, 2.0, 41);
        assert_eq!(points.len(), 1, "{points:?}");
        assert!(points[0].x.abs() < 1e-3, "at x = 0: {}", points[0].x);
    }

    #[test]
    fn box_zoom_takes_the_dragged_rectangle_as_the_new_window() {
        let window = Window::standard();
        // The middle quarter of a 100 × 100 view.
        let zoomed = box_zoom(&window, 100, 100, (25, 25), (75, 75));
        assert!((zoomed.x_min - window.x_min * 0.5).abs() < 1e-9);
        assert!((zoomed.y_max - window.y_max * 0.5).abs() < 1e-9);
        assert!(zoomed.x_max < window.x_max);
    }

    #[test]
    fn a_degenerate_box_drag_leaves_the_window_alone() {
        let window = Window::standard();
        assert_eq!(box_zoom(&window, 100, 100, (10, 10), (10, 60)), window);
    }

    #[test]
    fn zoom_data_pads_the_data_and_never_collapses_a_single_point() {
        let single = zoom_data(&[Point { x: 3.0, y: 4.0 }]).expect("a window");
        // A lone point still gets a window at least one unit across.
        assert!(single.width() >= 1.0);
        assert!(single.height() >= 1.0);
        assert!(single.contains(3.0, 4.0));
    }

    #[test]
    fn a_box_plot_summarises_with_the_median_of_each_half() {
        let summary = box_summary(&[3.0, 1.0, 4.0, 1.0, 5.0, 9.0, 2.0, 6.0]).expect("a summary");
        assert_eq!(summary.minimum, 1.0);
        assert_eq!(summary.maximum, 9.0);
        // Sorted: 1 1 2 3 4 5 6 9 → median (3+4)/2 = 3.5, q1 (1+2)/2 = 1.5.
        assert_eq!(summary.median, 3.5);
        assert_eq!(summary.q1, 1.5);
        assert_eq!(summary.q3, 5.5);
    }

    #[test]
    fn a_histogram_puts_the_top_edge_in_the_last_bucket() {
        let buckets = histogram(&[0.0, 1.0, 2.0, 3.0, 4.0], 2);
        assert_eq!(buckets.len(), 2);
        assert_eq!(buckets[0].1 + buckets[1].1, 5);
        assert_eq!(buckets[1].1, 3, "2, 3 and 4 land in the second bucket");
    }

    #[test]
    fn shading_fills_the_side_the_relation_names() {
        let window = Window::new(0.0, 1.0, 0.0, 1.0).expect("a window");
        let expression = parse("0.5").expect("parses");
        let curve = Curve::new(&expression, settings());
        let below = shade(&curve, &window, 4, 4, Relation::Less);
        let above = shade(&curve, &window, 4, 4, Relation::Greater);
        // The two halves of the grid must not overlap and must cover it.
        assert!(below.iter().zip(above.iter()).all(|(a, b)| a != b));
        assert_eq!(below.iter().filter(|shaded| **shaded).count(), 8);
    }
}
