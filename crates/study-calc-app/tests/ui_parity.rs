//! The P6 acceptance line *"keyboard + click parity with the P0/P1 goldens"*.
//!
//! Both the keypad buttons and the host keyboard end in
//! [`study_calc_ui::Calc::press`], so running every golden through `Calc` proves the
//! app reproduces the corpus the engine is held to. It is a parity check, not a
//! second corpus: the expectations are read from the same `fixtures/*.toml`.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use study_calc_giac::Giac;
use study_calc_ui::Calc;
use study_calc_value::{AngleUnit, Base, FloatMode, NumberMode, Settings};

#[derive(Deserialize)]
struct File {
    #[serde(default)]
    case: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    input: String,
    #[serde(default)]
    expected: Option<String>,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    cas: bool,
    angle: Option<String>,
    base: Option<String>,
    mode: Option<String>,
    float: Option<String>,
}

impl Case {
    fn settings(&self) -> Settings {
        let mut settings = Settings::default();
        if let Some(angle) = &self.angle {
            settings.angle = match angle.as_str() {
                "deg" | "degree" | "degrees" => AngleUnit::Degree,
                "grad" | "gradian" => AngleUnit::Gradian,
                _ => AngleUnit::Radian,
            };
        }
        if let Some(mode) = &self.mode {
            settings.mode = match mode.as_str() {
                "approx" | "approximate" => NumberMode::Approximate,
                "exact" => NumberMode::Exact,
                _ => NumberMode::Auto,
            };
        }
        if let Some(base) = &self.base {
            settings.base = match base.as_str() {
                "bin" | "binary" => Base::Binary,
                "oct" | "octal" => Base::Octal,
                "hex" | "hexadecimal" => Base::Hex,
                _ => Base::Decimal,
            };
        }
        if let Some(float) = &self.float {
            settings.float = if let Some(digits) = float.strip_prefix("float") {
                FloatMode::Float(digits.parse().expect("digits after float"))
            } else if let Some(digits) = float.strip_prefix("fix") {
                FloatMode::Fix(digits.parse().expect("digits after fix"))
            } else if let Some(digits) = float.strip_prefix("sci") {
                FloatMode::Sci(digits.parse().expect("digits after sci"))
            } else {
                FloatMode::Auto
            };
        }
        settings
    }
}

fn fixture_files() -> Vec<PathBuf> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut files: Vec<PathBuf> = fs::read_dir(&directory)
        .unwrap_or_else(|error| panic!("fixtures at {}: {error}", directory.display()))
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "toml")
        })
        // `graphs.toml` holds graph analyses with tolerances, not entry lines.
        .filter(|path| path.file_stem().is_some_and(|stem| stem != "graphs"))
        .collect();
    files.sort();
    files
}

#[test]
fn the_app_reproduces_the_golden_corpus() {
    let has_cas = Giac::discover().is_ok();
    let mut checked = 0;
    let mut failures = Vec::new();

    for file in fixture_files() {
        let name = file
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let text = fs::read_to_string(&file).expect("fixture file is readable");
        let parsed: File =
            toml::from_str(&text).unwrap_or_else(|error| panic!("{}: {error}", file.display()));

        for case in parsed.case {
            // A command the algebra system answers is that system's business, and
            // the app reaches it through the same evaluator; without Xcas there is
            // nothing to compare against, so it is skipped rather than failed.
            if case.cas && !has_cas {
                continue;
            }
            checked += 1;

            // Built the way the shell builds it: with the algebra system
            // attached when one is installed.
            let mut calc = match Giac::discover() {
                Ok(system) => Calc::with_cas(Some(Box::new(system))),
                Err(_) => Calc::new(),
            };
            calc.set_settings(case.settings());
            let row = calc.run(&case.input);

            match case.error.as_deref() {
                Some(wanted) => {
                    if !row.output.contains(wanted) {
                        failures.push(format!(
                            "{name}: '{}' -> '{}', expected an error containing '{wanted}'",
                            case.input, row.output
                        ));
                    }
                }
                None => {
                    let expected = case.expected.as_deref().unwrap_or_default();
                    if row.output != expected {
                        failures.push(format!(
                            "{name}: '{}' -> '{}', expected '{expected}'",
                            case.input, row.output
                        ));
                    }
                }
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} of {checked} cases differ through the app:\n{}",
        failures.len(),
        failures.join("\n")
    );
    assert!(checked > 0, "no fixtures were found");
    println!("{checked} cases hold through the app");
}
