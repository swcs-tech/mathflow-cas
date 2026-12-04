//! The P3 gate: graph analysis answers checked inside a stated tolerance.
//!
//! The fixtures in `fixtures/graphs.toml` are the device's own analyses —
//! zero, intersect, minimum, maximum, slope, integral, inflection — plus the
//! sampling rule and `ZoomFit`. They live here rather than in `golden.rs` because
//! the answers are floats with a tolerance, not display strings.

use std::fs;
use std::path::Path;

use serde::Deserialize;
use study_calc_graph::{
    extremum, fit, inflection, integral, intersect, sample, zero, Curve, Point, Window,
};
use study_calc_parse::parse;
use study_calc_value::{AngleUnit, Settings};

#[derive(Deserialize)]
struct File {
    #[serde(default)]
    case: Vec<Case>,
}

#[derive(Deserialize)]
struct WindowSpec {
    x_min: f64,
    x_max: f64,
    y_min: f64,
    y_max: f64,
}

#[derive(Deserialize)]
struct Case {
    check: String,
    expression: String,
    #[serde(default)]
    second: Option<String>,
    #[serde(default)]
    window: Option<WindowSpec>,
    angle: Option<String>,
    #[serde(default)]
    from: Option<f64>,
    #[serde(default)]
    to: Option<f64>,
    #[serde(default)]
    at: Option<f64>,
    #[serde(default)]
    steps: Option<usize>,
    near: f64,
    #[serde(default = "one_nanometre")]
    tolerance: f64,
}

fn one_nanometre() -> f64 {
    1e-9
}

impl Case {
    fn settings(&self) -> Settings {
        let mut settings = Settings::default();
        if let Some(angle) = &self.angle {
            settings.angle = match angle.as_str() {
                "deg" | "degree" | "degrees" => AngleUnit::Degree,
                "grad" | "gradian" => AngleUnit::Gradian,
                "rad" | "radian" => AngleUnit::Radian,
                other => panic!("graph fixture: unknown angle '{other}'"),
            };
        }
        settings
    }

    fn window(&self) -> Window {
        match self.window.as_ref() {
            Some(spec) => {
                Window::new(spec.x_min, spec.x_max, spec.y_min, spec.y_max).expect("a valid window")
            }
            // The device's own default view, which is what an unqualified case means.
            None => Window::standard(),
        }
    }

    fn from(&self) -> f64 {
        self.from.expect("this check needs `from`")
    }

    fn to(&self) -> f64 {
        self.to.expect("this check needs `to`")
    }

    fn at(&self) -> f64 {
        self.at.expect("this check needs `at`")
    }
}

fn answer(case: &Case) -> f64 {
    let settings = case.settings();
    let expression = parse(&case.expression)
        .unwrap_or_else(|error| panic!("'{}' does not parse: {error}", case.expression));
    let curve = Curve::new(&expression, settings);
    match case.check.as_str() {
        "zero" => zero(&curve, case.from(), case.to()).expect("a bracketed zero"),
        "intersect" => {
            let second_text = case.second.as_ref().expect("intersect needs `second`");
            let second = parse(second_text)
                .unwrap_or_else(|error| panic!("'{second_text}' does not parse: {error}"));
            let other = Curve::new(&second, settings);
            intersect(&curve, &other, case.from(), case.to()).expect("a bracketed intersection")
        }
        "minimum" => {
            extremum(&curve, case.from(), case.to(), false)
                .expect("a minimum")
                .y
        }
        "maximum" => {
            extremum(&curve, case.from(), case.to(), true)
                .expect("a maximum")
                .y
        }
        "slope" => study_calc_graph::derivative(&curve, case.at()).expect("a slope"),
        "integral" => integral(&curve, case.from(), case.to(), case.steps.unwrap_or(1000))
            .expect("an integral"),
        "inflection" => {
            let points = inflection(&curve, case.from(), case.to(), 201);
            let nearest = points
                .iter()
                .min_by(|a, b| {
                    (a.x - case.near)
                        .abs()
                        .partial_cmp(&(b.x - case.near).abs())
                        .expect("finite")
                })
                .unwrap_or_else(|| panic!("no inflection in [{}, {}]", case.from(), case.to()));
            nearest.x
        }
        "sample" => {
            let window = case.window();
            let points = sample(&curve, &window, 601);
            let nearest = points
                .iter()
                .flatten()
                .min_by(|a, b| {
                    (a.x - case.at())
                        .abs()
                        .partial_cmp(&(b.x - case.at()).abs())
                        .expect("finite")
                })
                .unwrap_or_else(|| panic!("nothing sampled"));
            nearest.y
        }
        "fit" => {
            // Frame a straight line over the window's x range: the fit keeps x and
            // bounds y, so the height is the answer.
            let window = case.window();
            let points: Vec<Option<Point>> = (0..=20)
                .map(|index| {
                    let x = window.x_min + window.width() * f64::from(index) / 20.0;
                    curve.at(x).map(|y| Point { x, y })
                })
                .collect();
            let fitted = fit(&window, &points);
            fitted.height()
        }
        other => panic!("graph fixture: unknown check '{other}'"),
    }
}

#[test]
fn graph_analyses_hold_inside_their_tolerances() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/graphs.toml");
    let text =
        fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let file: File =
        toml::from_str(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    assert!(!file.case.is_empty(), "no graph fixtures were found");

    let mut failures = Vec::new();
    for case in &file.case {
        let shown = answer(case);
        if !(shown - case.near).abs().is_finite() || (shown - case.near).abs() > case.tolerance {
            failures.push(format!(
                "{} of '{}' -> {shown}, expected {} ± {}",
                case.check, case.expression, case.near, case.tolerance
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} graph fixtures failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
    println!("{} graph fixtures hold", file.case.len());
}
