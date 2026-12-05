//! The NSH shell: a screen pane and the CX II CAS keypad.
//!
//! Everything here is *drawing and wiring*. A press goes to
//! [`Calc::press`](crate::Calc::press) and whatever comes back redraws; no rule
//! about what a key means or what an answer is lives in this file, so the app's
//! behaviour is still proved by `cargo test` in `calc.rs`.

use nsh_base::theme;
use nsh_core::element::desktop::window as app_window;
use nsh_core::prelude::*;

use study_calc_keypad::{Key, Screen};
use study_calc_value::{AngleUnit, NumberMode};

use crate::calc::{Calc, Pane, Row};
use crate::graph::Analysis;
use crate::keys::HostKey;
use crate::mathbox::{layout_entry, MathBox};
use crate::pad::{Letter, LETTERS, ROWS, TOP_LEFT, TOP_RIGHT, TOUCHPAD};

/// The key colours, which are the handheld's rather than the theme's: a black body,
/// white keys for functions, slate keys for the digits, printed dark legends and
/// blue for the `ctrl` lamp. Using the light theme's `muted` here made the pad turn
/// into the background, because that token is the page's own tint.
const PAD_BG: u32 = 0x101215;
const KEY_FACE: u32 = 0xf4f5f6;
const KEY_INK: u32 = 0x101215;
const DIGIT_FACE: u32 = 0x3c4550;
const DIGIT_INK: u32 = 0xffffff;
const LIT_FACE: u32 = 0x4a9fd8;
/// The device's second legends: blue on the black body, above every cap.
const LEGEND_BLUE: u32 = 0x5bb4e5;

/// The width of one whole cap, and the gap between two caps.
///
/// Taken from the photograph by [`crate::pad`]'s measurement pass: a cap is about
/// twice as wide as it is tall, and the five columns of the number block sit one
/// gap apart. The letters are narrower still, which is why they have their own
/// constants.
const CAP_W: f32 = 62.0;
const CAP_H: f32 = 32.0;
const GAP: f32 = 7.0;
/// A letter cap, sized so seven of them and their gaps make the same width as the
/// number block — which is what the photograph shows, and what stops the letters'
/// last column from running past the pad's edge.
const LETTER_W: f32 = (PAD_W - LETTER_GAP * 6.0) / 7.0;

const LETTER_H: f32 = 30.0;
/// The letter block's gap, tighter than the number block's so seven columns fit the
/// same width the number block's five do.
const LETTER_GAP: f32 = 3.0;

/// Every cap on the pad is this wide, so the bands line up.
const PAD_W: f32 = CAP_W * 5.0 + GAP * 4.0;

/// One key of a named size.
fn cap(calc: Signal<Calc>, key: Key, width: f32, height: f32) -> impl IntoElement + use<> {
    cap_tinted(calc, key, width, height, false)
}

/// The blue legend above a key, and the space it keeps even when it is empty.
///
/// The device prints these above the cap in blue, and they are what `ctrl` turns the
/// key into. An empty string still reserves nothing, so a cap with no second legend
/// sits where the device puts it.
fn second_legend(key: Key, width: f32) -> impl IntoElement + use<> {
    let label = key.second_legend();
    view()
        .h(px(if label.is_empty() { 0.0 } else { 11.0 }))
        .child(
            text(label)
                .whitespace_nowrap()
                .text_size(px(if width < CAP_W { 8.5 } else { 9.5 }))
                .text_color(move || rgb(LEGEND_BLUE)),
        )
}

/// One key, dark if it is one of the number block's digit caps.
fn cap_tinted(
    calc: Signal<Calc>,
    key: Key,
    width: f32,
    height: f32,
    digit: bool,
) -> impl IntoElement + use<> {
    let latches = matches!(key, Key::Second | Key::Control);
    // A latched modifier is drawn in the accent colour, which is how the device's
    // own lamp reads.
    let lit = move || {
        let modifiers = calc.get().modifiers();
        latches
            && match key {
                Key::Second => modifiers.second,
                Key::Control => modifiers.control,
                _ => false,
            }
    };
    view()
        .flex_col()
        .w(px(width))
        .items_center()
        // The wrapper only draws: a touch on the legend's row belongs to the cap
        // beneath it, not to a column that has nothing to press.
        .pointer_events(PointerEvents::BoxNone)
        .child(second_legend(key, width))
        .child(
            view()
                .focusable(false)
                .w(px(width))
                .h(px(height))
                .items_center()
                .justify_center()
                .rounded(px(5.0))
                .bg(move || {
                    if lit() {
                        rgb(LIT_FACE)
                    } else if digit {
                        rgb(DIGIT_FACE)
                    } else {
                        rgb(KEY_FACE)
                    }
                })
                .active(|style| style.opacity(0.6))
                .on_press(move || {
                    calc.update(|model| {
                        model.press(key);
                    });
                })
                .child(
                    // A legend never wraps: `catalog` is wider than the half cap
                    // it sits in, and a wrapped legend reads as two keys.
                    text(legend_of(key))
                        .whitespace_nowrap()
                        .text_size(px(match legend_of(key).chars().count() {
                            0..=2 => 12.0,
                            3..=4 => 11.0,
                            // `catalog` is seven characters in a half cap: the
                            // device prints it as small type, and so does the pad.
                            _ => 8.5,
                        }))
                        .text_color(move || {
                            if lit() || digit {
                                rgb(DIGIT_INK)
                            } else {
                                rgb(KEY_INK)
                            }
                        }),
                ),
        )
}

/// Half of a split cap: two keys under one outline, divided by a rule.
///
/// The device does this three times (`catalog|templates`, `×|÷`, `+|−`) and twice
/// on the function column, so it is a shape of the pad and not a special case.
fn half_cap(calc: Signal<Calc>, key: Key, first: bool) -> impl IntoElement + use<> {
    let inner = cap(calc, key, CAP_W / 2.0, CAP_H);
    view()
        .flex_row()
        // The division between two halves is a rule of the body's own colour.
        .border_l(move || if first { px(0.0) } else { px(1.5) })
        .border_color(move || rgb(PAD_BG))
        .child(inner)
}

/// Binds the host's keyboard to the same [`Calc`] the keypad drives.
///
/// Every binding goes through `Calc::press`, so a typed key and a clicked key do
/// the same thing — which is what makes "keyboard + click parity" checkable rather
/// than aspirational. A keystroke NSH cannot name is skipped with a warning instead
/// of panicking, so a layout surprise degrades typing and not the app.
fn bind_keyboard(calc: Signal<Calc>) {
    for (keystroke, target) in crate::keys::KEYBOARD {
        if nsh_core::keymap::Keystroke::parse_with(keystroke, false).is_err() {
            log::warn!("skipping keyboard binding {keystroke:?}: NSH cannot name it");
            continue;
        }
        let target = *target;
        on_key(keystroke, move |_pressed| {
            calc.update(|model| match target {
                HostKey::Device(key) => {
                    model.press(key);
                }
                HostKey::Backspace => model.backspace(),
                HostKey::Text(text) => model.insert(text),
                HostKey::Command(command) => {
                    log::info!("key {keystroke:?} asked for {command:?}");
                    model.request(command);
                }
            });
            dispatch(calc);
        });
    }
}

/// Runs a press, then whatever document action it asked for.
///
/// Every path that changes the model goes through here, which is what stops a
/// `ctrl+s` typed on the keyboard behaving differently from the pad's `save` key.
fn dispatch(calc: Signal<Calc>) {
    let mut command = None;
    calc.update(|model| command = model.take_command());
    if let Some(command) = command {
        run_document_command(calc, command);
    }
}

/// Runs a document action: the file dialogs live here because they are the shell's.
///
/// The work is `spawn`ed rather than blocked on, because a modal dialog must not
/// stop the window drawing. Each branch writes back through the signal, so the
/// screen and the document agree once the dialog closes.
fn run_document_command(calc: Signal<Calc>, command: crate::calc::DocumentCommand) {
    use crate::calc::DocumentCommand;
    match command {
        DocumentCommand::New => calc.update(|model| model.new_document()),
        // Open and save-as are a path prompt rather than a platform dialog. NSH's
        // Windows dialog needs a control layer a Rust-only window does not have and
        // answers nothing at all rather than failing (measured 2026-12-04: the
        // request is sent and the `Answer` never resolves), so a `ctrl+s` that
        // depended on it would simply do nothing.
        DocumentCommand::Open => calc.update(|model| {
            model.prompt_path(DocumentCommand::Open, "");
        }),
        DocumentCommand::SaveAs => {
            // Pre-filled with where the document came from, so enter is enough.
            let existing = calc.get().document().path.clone();
            calc.update(|model| {
                model.prompt_path(
                    DocumentCommand::SaveAs,
                    &existing
                        .map(|path| path.display().to_string())
                        .unwrap_or_default(),
                );
            });
        }
        DocumentCommand::Save => {
            // A document with a path saves straight away; one without asks for one,
            // which is what `ctrl+s` does in every other app.
            let random = fresh_random();
            calc.update(|model| model.set_random(random.to_vec()));
            let mut saved = Ok(false);
            calc.update(|model| {
                let random = model.random_clone();
                saved = model.save_document_again(&random);
            });
            match saved {
                Ok(true) => calc.update(|model| model.clear_status()),
                Ok(false) => run_document_command(calc, DocumentCommand::SaveAs),
                Err(error) => calc.update(|model| model.set_status(error)),
            }
        }
    }
}

/// 50 bytes of per-save randomness: a seed and key material for each of the
/// document's two entries.
///
/// The format reseeds on every save, so a writer must too; the requirement is that
/// two saves differ, not that the bytes are unpredictable. `SystemTime` plus an
/// address and a counter is enough for that and keeps a `rand` dependency out of an
/// app whose engine promises determinism.
fn fresh_random() -> [u8; 50] {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::OnceLock;
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    let start = START.get_or_init(std::time::Instant::now);
    let nanos = start.elapsed().as_nanos() as u64;
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    let address = &nanos as *const u64 as u64;
    let mut out = [0u8; 50];
    let mut state = nanos ^ count.rotate_left(17) ^ address.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    for chunk in out.chunks_mut(8) {
        // xorshift64*: adequate to make two saves differ, and nothing more.
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        let value = state.wrapping_mul(0x2545_F491_4F6C_DD1D);
        chunk.copy_from_slice(&value.to_le_bytes()[..chunk.len()]);
    }
    out
}

/// What a key prints. A letter key is the one case the table cannot answer.
fn legend_of(key: Key) -> String {
    match key {
        Key::Letter(letter) => letter.to_uppercase().to_string(),
        other => other.legend().to_string(),
    }
}

/// One [`MathBox`] as views.
///
/// The three stacked shapes are drawn with layout rather than a canvas: a fraction
/// is a column (numerator, a one-pixel rule, denominator), a power is a row whose
/// exponent is smaller and lifted, and a radical is the sign with a rule over its
/// argument. That keeps the text selectable and lets the rows size themselves.
fn math(boxed: &MathBox, size: f32) -> AnyElement {
    let ink = move || theme().foreground;
    match boxed {
        MathBox::Sym(glyphs) => text(glyphs.clone())
            .text_size(px(size))
            .text_color(ink)
            .into_element(),
        MathBox::Row(items) => {
            let children: Vec<AnyElement> = items.iter().map(|item| math(item, size)).collect();
            view()
                .flex_row()
                .items_center()
                .children(children)
                .into_element()
        }
        MathBox::Fraction(numerator, denominator) => view()
            .flex_col()
            .items_center()
            .child(math(numerator, size))
            .child(view().h(px((size * 0.08).max(1.0))).w_full().bg(ink))
            .child(math(denominator, size))
            .into_element(),
        MathBox::Power(base, exponent) => view()
            .flex_row()
            .items_start()
            .child(math(base, size))
            .child(
                view()
                    .mt(px(-size * 0.35))
                    .child(math(exponent, size * 0.7)),
            )
            .into_element(),
        MathBox::Radical { degree, radicand } => {
            let radical = text("√").text_size(px(size * 1.1)).text_color(ink);
            let body = view()
                .border_t(px((size * 0.08).max(1.0)))
                .border_color(ink)
                .px(px(2.0))
                .child(math(radicand, size));
            let mut row = view().flex_row().items_center();
            if let Some(degree) = degree {
                row = row.child(view().mt(px(-size * 0.4)).child(math(degree, size * 0.55)));
            }
            row.child(radical).child(body).into_element()
        }
        MathBox::Group(inner) => view()
            .flex_row()
            .items_center()
            .child(text("(").text_size(px(size)).text_color(ink))
            .child(math(inner, size))
            .child(text(")").text_size(px(size)).text_color(ink))
            .into_element(),
    }
}

/// A line of entry text, drawn in 2D when it parses.
///
/// The device shows what you type as maths the moment it is maths: `1/3` becomes a
/// stacked fraction as the `/` lands. We do the same when the text parses, and fall
/// back to the plain characters while it is still being typed — a half-typed
/// expression has no tree, and pretending otherwise would make the line flicker.
fn entry_math(input: &str, size: f32) -> Option<AnyElement> {
    layout_entry(input).map(|boxed| math(&boxed, size))
}

/// One history row: what was typed, and what came back.
fn history_row(row: Row) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .w_full()
        .px(px(10.0))
        .py(px(3.0))
        .child(
            // The input is drawn from its own tree; a line that does not parse is
            // shown as typed, which is what it is.
            entry_math(&row.input, 13.0).unwrap_or_else(|| {
                text(row.input.clone())
                    .text_size(px(13.0))
                    .text_color(move || theme().muted_foreground)
                    .into_element()
            }),
        )
        .child(if row.failed {
            text(row.output.clone())
                .text_size(px(13.0))
                .text_color(move || theme().destructive)
                .into_element()
        } else {
            // An answer is maths too: `1/3` stacks, `√2` gets its bar.
            entry_math(&row.output, 14.0)
                .unwrap_or_else(|| text(row.output.clone()).text_size(px(14.0)).into_element())
        })
}

/// The entry line, with a block caret at the cursor.
fn entry_line(calc: Signal<Calc>) -> impl IntoElement + use<> {
    let caret = view()
        .w(px(2.0))
        .h(px(20.0))
        .mx(px(1.0))
        .bg(move || theme().foreground);
    // The whole line as maths, while the caret is at the end. Editing in the middle
    // of a stacked expression would need a caret per box; the plain form is honest
    // about not having that yet.
    let whole = move || {
        let model = calc.get();
        if model.cursor() == model.entry().chars().count() {
            entry_math(&model.entry(), 17.0)
        } else {
            None
        }
    };
    view()
        .flex_col()
        .px(px(10.0))
        .py(px(6.0))
        .child(view().flex_row().items_center().children(match whole() {
            Some(boxed) => vec![boxed, caret.into_element()],
            None => vec![
                text(move || {
                    calc.get()
                        .entry()
                        .chars()
                        .take(calc.get().cursor())
                        .collect::<String>()
                })
                .text_size(px(17.0))
                .into_element(),
                caret.into_element(),
                text(move || {
                    let model = calc.get();
                    let rest: String = model.entry().chars().skip(model.cursor()).collect();
                    if rest.is_empty() {
                        " ".to_string()
                    } else {
                        rest
                    }
                })
                .text_size(px(17.0))
                .into_element(),
            ],
        }))
}

/// The strip under the entry line: the document settings, and any screen that is
/// open but not built.
fn status(calc: Signal<Calc>) -> impl IntoElement + use<> {
    let label = move || {
        let model = calc.get();
        let settings = model.settings();
        let angle = match settings.angle {
            AngleUnit::Radian => "RAD",
            AngleUnit::Degree => "DEG",
            AngleUnit::Gradian => "GRAD",
        };
        let mode = match settings.mode {
            NumberMode::Exact => "EXACT",
            NumberMode::Auto => "AUTO",
            NumberMode::Approximate => "APPROX",
        };
        let document = if model.is_changed() {
            format!("{}*", model.document_name())
        } else {
            model.document_name()
        };
        let mut base = format!(
            "{angle}  {mode}  {} var  {document}",
            model.variables().names().len()
        );
        // What the document last did — a save, an open, or why either failed. A
        // silent failure here is a user who believes their work is saved.
        if let Some(status) = model.status() {
            base.push_str("   ");
            base.push_str(status);
        }
        match model.pane() {
            Pane::Scratchpad => base,
            Pane::Variables => format!("{base}   vars"),
            Pane::Catalog => {
                let rows = model.catalog_rows().len();
                format!(
                    "catalog   {} match{}   {}",
                    rows,
                    if rows == 1 { "" } else { "es" },
                    model.catalog_search()
                )
            }
            Pane::Settings => format!("{base}   settings"),
            Pane::Menu | Pane::Trig => {
                let what = if model.pane() == Pane::Menu {
                    "menu"
                } else {
                    "trig"
                };
                format!(
                    "{what}   {} entries   a row inserts it",
                    model.picker_rows().len()
                )
            }
            Pane::Prompt(prompt) => format!("{base}   {}", prompt.title().to_lowercase()),
            Pane::Path(_) => {
                let what = match model.pane() {
                    Pane::Path(crate::calc::DocumentCommand::Open) => "open",
                    _ => "save as",
                };
                format!(
                    "{what}   {}   enter to confirm, esc to cancel",
                    model.path_entry()
                )
            }
            Pane::Graphs => match model.graph().curve.as_ref() {
                Some(expression) => {
                    format!("{expression}   {}", window_label(model.graph().window))
                }
                None => "Graphs   type f(x) and press enter".to_string(),
            },
            // Named rather than swallowed: v1 has no catalog, menu or app switcher.
            Pane::NotBuilt(screen) => format!("{base}   [{} not built]", screen_name(screen)),
        }
    };
    view().px(px(10.0)).py(px(5.0)).child(
        text(label)
            .text_size(px(11.0))
            .text_color(move || theme().muted_foreground),
    )
}

/// The window as the device's own status line writes it, near enough to read.
fn window_label(window: study_calc_graph::Window) -> String {
    format!(
        "x∈[{:.1},{:.1}] y∈[{:.1},{:.1}]",
        window.x_min, window.x_max, window.y_min, window.y_max
    )
}

/// A screen's name, without its debug formatting.
fn screen_name(screen: Screen) -> &'static str {
    match screen {
        Screen::Document => "doc",
        Screen::Menu => "menu",
        Screen::Catalog => "catalog",
        Screen::Variables => "vars",
        Screen::Trig => "trig",
        Screen::Home => "home",
        Screen::Scratchpad => "scratchpad",
        Screen::Apps => "apps",
    }
}

/// The screen pane: history, the entry line, the status strip.
fn screen(calc: Signal<Calc>) -> AnyElement {
    // A conditional region, not an `if`: the pane changes long after this element
    // is built, so the choice has to be re-made when the signal moves.
    // One region per pane, each showing only while its condition holds. Nesting
    // `when` inside another's `otherwise` renders nothing, so they are siblings.
    view()
        .w(px(430.0))
        .h(px(600.0))
        .flex_col()
        .gap(px(6.0))
        .child(tabs(calc))
        .child(
            when(
                move || calc.get().pane() == Pane::Variables,
                move || variables_pane(calc),
            )
            .otherwise(view),
        )
        .child(
            when(
                move || calc.get().pane() == Pane::Catalog,
                move || catalog_pane(calc),
            )
            .otherwise(view),
        )
        .child(
            when(
                move || calc.get().pane() == Pane::Graphs,
                move || graph_pane(calc),
            )
            .otherwise(view),
        )
        .child(
            when(
                move || calc.get().pane() == Pane::Settings,
                move || settings_pane(calc),
            )
            .otherwise(view),
        )
        .child(
            when(
                move || matches!(calc.get().pane(), Pane::Prompt(_)),
                move || match calc.get().pane() {
                    Pane::Prompt(prompt) => prompt_pane(calc, prompt).into_element(),
                    _ => view().into_element(),
                },
            )
            .otherwise(view),
        )
        .child(
            when(
                move || matches!(calc.get().pane(), Pane::Menu | Pane::Trig),
                move || picker_pane(calc),
            )
            .otherwise(view),
        )
        .child(
            when(
                move || matches!(calc.get().pane(), Pane::Path(_)),
                move || match calc.get().pane() {
                    Pane::Path(command) => path_pane(calc, command).into_element(),
                    _ => view().into_element(),
                },
            )
            .otherwise(view),
        )
        .child(
            when(
                move || calc.get().pane() == Pane::Scratchpad,
                move || scratchpad(calc),
            )
            .otherwise(view),
        )
        .into_element()
}

/// The scratchpad: history, the entry line, the status strip.
fn scratchpad(calc: Signal<Calc>) -> AnyElement {
    view()
        .flex_col()
        .w(px(430.0))
        .h(px(560.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(move || theme().border)
        .child(
            // A scroll view, not a list capped at ten rows: the device's own history
            // scrolls, and a user who cannot reach an answer they just computed has
            // lost it.
            scroll().w_full().h(px(470.0)).child(
                view()
                    .flex_col()
                    .w_full()
                    .py(px(6.0))
                    // `each` keeps a row's nodes when its key is unchanged, so typing
                    // does not rebuild every line.
                    .child(each(
                        move || calc.get().history_all().to_vec(),
                        |row: &Row| (row.input.clone(), row.output.clone()),
                        |row, _index| history_row(row.get()),
                    )),
            ),
        )
        .child(view().h(px(1.0)).bg(move || theme().border))
        .child(entry_line(calc))
        .child(view().h(px(1.0)).bg(move || theme().border))
        .child(status(calc))
        .into_element()
}

/// The variables screen: what `a`–`z` hold.
fn variables_pane(calc: Signal<Calc>) -> impl IntoElement + use<> {
    let rows = move || {
        let model = calc.get();
        let listing = model.variable_listing();
        if listing.is_empty() {
            return vec![text("No variables")
                .text_size(px(14.0))
                .text_color(move || theme().muted_foreground)];
        }
        listing
            .into_iter()
            .map(|row| {
                text(row)
                    .text_size(px(15.0))
                    .text_color(move || theme().foreground)
            })
            .collect()
    };
    view()
        .w(px(430.0))
        .h(px(560.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(move || theme().border)
        .flex_col()
        .child(
            view()
                .px(px(10.0))
                .py(px(6.0))
                .child(text("Variables").text_size(px(13.0))),
        )
        .child(view().h(px(1.0)).bg(move || theme().border))
        .child(view().flex_col().gap(px(4.0)).p(px(10.0)).children(rows()))
        .child(
            view().px(px(10.0)).py(px(6.0)).child(
                text("a letter inserts that variable; esc leaves")
                    .text_size(px(11.0))
                    .text_color(move || theme().muted_foreground),
            ),
        )
}

/// The app tabs: Calculator, Graphs — what the device reaches from Home.
fn tabs(calc: Signal<Calc>) -> impl IntoElement + use<> {
    let tab = move |label: &'static str, pane: Pane| {
        let lit = move || calc.get().pane() == pane;
        view()
            .focusable(false)
            .px(px(12.0))
            .py(px(5.0))
            .rounded(px(4.0))
            .bg(move || {
                if lit() {
                    theme().primary
                } else {
                    theme().muted
                }
            })
            .active(|style| style.opacity(0.7))
            .on_press(move || {
                calc.update(|model| model.show(pane));
            })
            .child(text(label).text_size(px(12.0)).text_color(move || {
                if lit() {
                    theme().primary_foreground
                } else {
                    theme().foreground
                }
            }))
    };
    view()
        .flex_row()
        .gap(px(6.0))
        .child(tab("Calculator", Pane::Scratchpad))
        .child(tab("Graphs", Pane::Graphs))
}

/// The function catalog: what the engine answers, filtered as you type.
fn catalog_pane(calc: Signal<Calc>) -> impl IntoElement + use<> {
    let rows = move || {
        let model = calc.get();
        let listing = model.catalog_rows();
        if listing.is_empty() {
            return vec![text("no function matches")
                .text_size(px(13.0))
                .text_color(move || theme().muted_foreground)
                .into_element()];
        }
        let pick = model
            .catalog_rows()
            .first()
            .map(|(name, _)| name.clone())
            .unwrap_or_default();
        listing
            .into_iter()
            .take(40)
            .map(|(name, shape)| {
                let chosen = name == pick;
                view()
                    .flex_row()
                    .justify_between()
                    .px(px(8.0))
                    .py(px(2.0))
                    .rounded(px(3.0))
                    .bg(move || {
                        if chosen {
                            theme().primary
                        } else {
                            theme().background
                        }
                    })
                    .child(text(name).text_size(px(13.0)).text_color(move || {
                        if chosen {
                            theme().primary_foreground
                        } else {
                            theme().foreground
                        }
                    }))
                    .child(
                        text(shape)
                            .text_size(px(11.0))
                            .text_color(move || theme().muted_foreground),
                    )
                    .into_element()
            })
            .collect::<Vec<AnyElement>>()
    };
    view()
        .w(px(430.0))
        .h(px(560.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(move || theme().border)
        .flex_col()
        .child(
            view()
                .px(px(10.0))
                .py(px(6.0))
                .child(text("Catalog").text_size(px(13.0))),
        )
        .child(view().h(px(1.0)).bg(move || theme().border))
        .child(
            view().px(px(10.0)).py(px(4.0)).child(
                text(move || {
                    let search = calc.get().catalog_search().to_string();
                    if search.is_empty() {
                        "type to filter".to_string()
                    } else {
                        search
                    }
                })
                .text_size(px(14.0))
                .text_color(move || theme().foreground),
            ),
        )
        .child(view().h(px(1.0)).bg(move || theme().border))
        .child(
            view()
                .flex_col()
                .p(px(4.0))
                // `dynamic`, not `children`: the filter changes long after this is
                // built, and a plain `children` would freeze the first list.
                .child(dynamic(rows)),
        )
}

/// A symbol menu: the entries a key offered, one press to pick.
///
/// The list comes from [`Prompt::choices`](study_calc_keypad::Prompt::choices), so a
/// menu can only ever offer what the grammar can read.
fn prompt_pane(calc: Signal<Calc>, prompt: study_calc_keypad::Prompt) -> impl IntoElement + use<> {
    let rows = move || {
        let highlighted = calc.get().prompt_pick();
        prompt
            .choices()
            .iter()
            .enumerate()
            .map(|(index, choice)| {
                let chosen = index == highlighted;
                view()
                    .focusable(false)
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(4.0))
                    .bg(move || {
                        if chosen {
                            theme().primary
                        } else {
                            theme().muted
                        }
                    })
                    .active(|style| style.opacity(0.7))
                    .on_press(move || {
                        // The pad's `enter` is what commits a choice, so a click
                        // goes through the same key the device would use.
                        calc.update(|model| {
                            model.set_prompt_pick(index);
                            model.press(Key::Enter);
                        });
                    })
                    .child(text(*choice).text_size(px(15.0)).text_color(move || {
                        if chosen {
                            theme().primary_foreground
                        } else {
                            theme().foreground
                        }
                    }))
                    .into_element()
            })
            .collect::<Vec<AnyElement>>()
    };
    view()
        .w(px(430.0))
        .h(px(560.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(move || theme().border)
        .flex_col()
        .child(
            view()
                .px(px(10.0))
                .py(px(6.0))
                .child(text(prompt.title()).text_size(px(13.0))),
        )
        .child(view().h(px(1.0)).bg(move || theme().border))
        .child(
            view()
                .flex_col()
                .gap(px(4.0))
                .p(px(10.0))
                .child(dynamic(rows)),
        )
        .child(
            view().px(px(10.0)).py(px(6.0)).child(
                text("enter inserts the highlight; esc leaves")
                    .text_size(px(11.0))
                    .text_color(move || theme().muted_foreground),
            ),
        )
}

/// The `menu` and `trig` screens: one list, a press to insert.
///
/// Both are pickers like the catalog, so they share one drawing: the rows come from
/// `Picker rows`, which is the model's own list and therefore can never show a name
/// the engine does not answer.
fn picker_pane(calc: Signal<Calc>) -> impl IntoElement + use<> {
    let rows = move || {
        let listing = calc.get().picker_rows();
        listing
            .into_iter()
            .enumerate()
            .map(|(index, (insert, hint))| {
                view()
                    .focusable(false)
                    .flex_row()
                    .justify_between()
                    .px(px(8.0))
                    .py(px(2.0))
                    .rounded(px(3.0))
                    .bg(move || theme().background)
                    .active(|style| style.opacity(0.7))
                    .on_press(move || {
                        calc.update(|model| model.pick(index));
                    })
                    .child(
                        text(insert)
                            .text_size(px(13.0))
                            .text_color(move || theme().foreground),
                    )
                    .child(
                        text(hint)
                            .text_size(px(11.0))
                            .text_color(move || theme().muted_foreground),
                    )
                    .into_element()
            })
            .collect::<Vec<AnyElement>>()
    };
    view()
        .w(px(430.0))
        .h(px(560.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(move || theme().border)
        .flex_col()
        .child(
            view().px(px(10.0)).py(px(6.0)).child(
                text(move || {
                    if calc.get().pane() == Pane::Menu {
                        "Menu".to_string()
                    } else {
                        "Trig".to_string()
                    }
                })
                .text_size(px(13.0)),
            ),
        )
        .child(view().h(px(1.0)).bg(move || theme().border))
        .child(
            scroll().w_full().flex_1().child(
                view()
                    .flex_col()
                    .p(px(4.0))
                    // `dynamic`: the list is remade when the pane changes between menu
                    // and trig, which a plain `children` would freeze.
                    .child(dynamic(rows)),
            ),
        )
        .child(
            view().px(px(10.0)).py(px(6.0)).child(
                text("a row inserts it; esc leaves")
                    .text_size(px(11.0))
                    .text_color(move || theme().muted_foreground),
            ),
        )
}

/// The path prompt: a file path being typed, which is how open and save reach a
/// file without the platform dialog a Rust-only window cannot show.
fn path_pane(
    calc: Signal<Calc>,
    command: crate::calc::DocumentCommand,
) -> impl IntoElement + use<> {
    let title = match command {
        crate::calc::DocumentCommand::Open => "Open",
        _ => "Save as",
    };
    view()
        .w(px(430.0))
        .h(px(560.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(move || theme().border)
        .flex_col()
        .child(
            view()
                .px(px(10.0))
                .py(px(6.0))
                .child(text(title).text_size(px(13.0))),
        )
        .child(view().h(px(1.0)).bg(move || theme().border))
        .child(
            view().px(px(10.0)).py(px(8.0)).child(
                text(move || {
                    let typed = calc.get().path_entry().to_string();
                    if typed.is_empty() {
                        "type a path".to_string()
                    } else {
                        typed
                    }
                })
                .text_size(px(14.0))
                .text_color(move || theme().foreground),
            ),
        )
        .child(
            view().px(px(10.0)).py(px(6.0)).child(
                text("enter to confirm; esc leaves")
                    .text_size(px(11.0))
                    .text_color(move || theme().muted_foreground),
            ),
        )
}

/// Doc → Settings: the document's own settings, one press per value.
fn settings_pane(calc: Signal<Calc>) -> impl IntoElement + use<> {
    let rows = move || {
        let model = calc.get();
        model
            .setting_rows()
            .into_iter()
            .enumerate()
            .map(|(index, (name, value))| {
                view()
                    .focusable(false)
                    .flex_row()
                    .justify_between()
                    .px(px(10.0))
                    .py(px(8.0))
                    .rounded(px(4.0))
                    .bg(move || theme().muted)
                    .active(|style| style.opacity(0.7))
                    .on_press(move || {
                        calc.update(|model| model.cycle(index));
                    })
                    .child(
                        text(name)
                            .text_size(px(13.0))
                            .text_color(move || theme().foreground),
                    )
                    .child(
                        text(value)
                            .text_size(px(13.0))
                            .text_color(move || theme().primary),
                    )
                    .into_element()
            })
            .collect::<Vec<AnyElement>>()
    };
    view()
        .w(px(430.0))
        .h(px(560.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(move || theme().border)
        .flex_col()
        .child(
            view()
                .px(px(10.0))
                .py(px(6.0))
                .child(text("Settings").text_size(px(13.0))),
        )
        .child(view().h(px(1.0)).bg(move || theme().border))
        .child(
            view()
                .flex_col()
                .gap(px(6.0))
                .p(px(10.0))
                .child(dynamic(rows)),
        )
        .child(
            view().px(px(10.0)).py(px(6.0)).child(
                text("press a row to change it; esc leaves")
                    .text_size(px(11.0))
                    .text_color(move || theme().muted_foreground),
            ),
        )
}

/// The plotting surface.
const PLOT_W: f32 = 430.0;
const PLOT_H: f32 = 470.0;

/// Grid, axes and the sampled curve.
///
/// Nothing here decides anything: which function and which window come from
/// [`Calc::graph`](crate::Calc::graph), and the sampling is `study-calc-graph`'s.
fn plot(calc: Signal<Calc>) -> Painter {
    let model = calc.get();
    let window = model.graph().window;
    let points = model.graph().points(model.settings(), 700);
    // The second function and the trace cursor: both are part of the page's state,
    // so the plot only ever draws what the model says.
    let second = model.graph().second_points(model.settings(), 700);
    let trace = model.graph().trace;

    let across = |x: f64| ((x - window.x_min) / window.width() * f64::from(PLOT_W)) as f32;
    let down = |y: f64| ((window.y_max - y) / window.height() * f64::from(PLOT_H)) as f32;

    let grid = rgb(0xd8dbe0);
    let axis = rgb(0x9aa0a8);
    let ink = rgb(0x1f6feb);
    let cursor = rgb(0xe0563a);

    let mut painter = Painter::new()
        .fill_color(rgb(0xffffff))
        .fill_rect(0.0, 0.0, PLOT_W, PLOT_H)
        .stroke_color(grid)
        .line_width(1.0)
        .begin_path();
    // Ten columns and six rows, as the device's default grid.
    for step in 0..=10 {
        let x = PLOT_W * step as f32 / 10.0;
        painter = painter.move_to(x, 0.0).line_to(x, PLOT_H);
    }
    for step in 0..=6 {
        let y = PLOT_H * step as f32 / 6.0;
        painter = painter.move_to(0.0, y).line_to(PLOT_W, y);
    }
    painter = painter
        .stroke()
        .stroke_color(axis)
        .line_width(1.5)
        .begin_path();
    if window.x_min < 0.0 && window.x_max > 0.0 {
        let x = across(0.0);
        painter = painter.move_to(x, 0.0).line_to(x, PLOT_H);
    }
    if window.y_min < 0.0 && window.y_max > 0.0 {
        let y = down(0.0);
        painter = painter.move_to(0.0, y).line_to(PLOT_W, y);
    }
    painter = painter
        .stroke()
        .stroke_color(ink)
        .line_width(2.0)
        .begin_path();

    // A gap is a real thing: `1/x` at 0, and a root of a negative, break the path
    // rather than bridging it with a line that the function never draws.
    let mut drawing = false;
    for point in points.iter().flatten() {
        let (x, y) = (across(point.x), down(point.y));
        if !x.is_finite() || !y.is_finite() {
            drawing = false;
            continue;
        }
        painter = if drawing {
            painter.line_to(x, y)
        } else {
            painter.move_to(x, y)
        };
        drawing = true;
    }
    painter = painter
        .stroke()
        .stroke_color(cursor)
        .line_width(1.0)
        .begin_path();
    // The second curve, so `Intersect` has something visible to talk about.
    if !second.is_empty() {
        let mut drawing = false;
        for point in second.iter().flatten() {
            let (x, y) = (across(point.x), down(point.y));
            if !x.is_finite() || !y.is_finite() {
                drawing = false;
                continue;
            }
            painter = if drawing {
                painter.line_to(x, y)
            } else {
                painter.move_to(x, y)
            };
            drawing = true;
        }
        painter = painter
            .stroke()
            .stroke_color(cursor)
            .line_width(1.5)
            .begin_path();
    }
    // The trace cursor: a vertical line where it stands.
    if let Some(x) = trace {
        let at = across(x);
        painter = painter.move_to(at, 0.0).line_to(at, PLOT_H);
    }
    painter.stroke()
}

/// The Graphs app.
fn graph_pane(calc: Signal<Calc>) -> impl IntoElement + use<> {
    view()
        .w(px(PLOT_W))
        .h(px(560.0))
        .flex_col()
        .gap(px(6.0))
        .child(
            // The plot, with its axis numbers laid over it. They are views rather
            // than canvas text: canvas `fill_text` drew nothing here (measured), and
            // a label that does not render is worse than none.
            view()
                .w(px(PLOT_W))
                .h(px(PLOT_H))
                .bg(move || rgb(0xffffff))
                .child(canvas(move || plot(calc)).w(px(PLOT_W)).h(px(PLOT_H)))
                .child(dynamic(move || {
                    let window = calc.get().graph().window;
                    let mut labels: Vec<AnyElement> = Vec::with_capacity(16);
                    // One label per grid line that is not the origin, so the axis
                    // stays readable where the axes cross.
                    for step in 1..10 {
                        let x = window.x_min + window.width() * step as f64 / 10.0;
                        labels.push(
                            view()
                                .absolute()
                                .inset(px(0.0))
                                .ml(px(PLOT_W * step as f32 / 10.0 + 2.0))
                                .mt(px(PLOT_H - 12.0))
                                .child(
                                    text(crate::graph::axis_label(x))
                                        .text_size(px(9.0))
                                        .text_color(move || rgb(0x7a828c)),
                                )
                                .into_element(),
                        );
                    }
                    for step in 1..6 {
                        let y = window.y_max - window.height() * step as f64 / 6.0;
                        labels.push(
                            view()
                                .absolute()
                                .inset(px(0.0))
                                .ml(px(2.0))
                                .mt(px(PLOT_H * step as f32 / 6.0))
                                .child(
                                    text(crate::graph::axis_label(y))
                                        .text_size(px(9.0))
                                        .text_color(move || rgb(0x7a828c)),
                                )
                                .into_element(),
                        );
                    }
                    labels
                })),
        )
        .child(
            view()
                .flex_row()
                .gap(px(5.0))
                .children(
                    [
                        ("trace", Analysis::Trace),
                        ("zero", Analysis::Zero),
                        ("min", Analysis::Minimum),
                        ("max", Analysis::Maximum),
                        ("dy/dx", Analysis::Slope),
                        ("intersect", Analysis::Intersect),
                    ]
                    .into_iter()
                    .map(|(label, what)| {
                        view()
                            .focusable(false)
                            .px(px(8.0))
                            .py(px(4.0))
                            .rounded(px(4.0))
                            .bg(move || theme().muted)
                            .active(|style| style.opacity(0.7))
                            .on_press(move || {
                                calc.update(|model| model.analyse(what));
                            })
                            .child(text(label).text_size(px(12.0)))
                            .into_element()
                    }),
                )
                .child(
                    text(move || calc.get().analysis().unwrap_or("").to_string())
                        .text_size(px(12.0))
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(entry_line(calc))
                .child(
                    text(move || {
                        let model = calc.get();
                        match model.graph().curve.as_ref() {
                            Some(expression) => expression.to_string(),
                            None => "f1(x) = ".to_string(),
                        }
                    })
                    .text_size(px(12.0))
                    .text_color(move || theme().muted_foreground),
                ),
        )
}

/// One band of the number block: its cells left to right, with a gap between whole
/// caps.
///
/// A split cap is two halves drawn against each other with no gap, which is what
/// makes `×|÷` read as one cap divided — the photograph's own shape.
fn band(calc: Signal<Calc>, row: &crate::pad::Row) -> impl IntoElement + use<> {
    let mut children: Vec<AnyElement> = Vec::with_capacity(row.cells.len() * 2);
    let mut split: Option<AnyElement> = None;
    for cell in row.cells {
        match (cell.key, cell.width) {
            (Some(key), width) if width < 1.0 => match split.take() {
                // The second half: close the cap.
                Some(open) => children.push(
                    view()
                        .flex_row()
                        .child(open)
                        .child(half_cap(calc, key, false).into_element())
                        .into_element(),
                ),
                // The first half: open one.
                None => split = Some(half_cap(calc, key, true).into_element()),
            },
            (Some(key), _) => children.push(
                cap_tinted(calc, key, CAP_W, CAP_H, row.digits && !is_white_key(key))
                    .into_element(),
            ),
            (None, width) => children.push(
                view()
                    .w(px(CAP_W * width + GAP * (width - 1.0).max(0.0)))
                    .into_element(),
            ),
        }
    }
    if let Some(open) = split {
        children.push(open);
    }
    view().flex_row().gap(px(GAP)).children(children)
}

/// The six number caps are dark; the `enter` key in their last row is white, as the
/// photograph shows, so the digit tint is not the row's but the key's.
fn is_white_key(key: Key) -> bool {
    matches!(key, Key::Enter)
}

/// A stacked column of keys, which is how the top band's two command columns read.
fn column(calc: Signal<Calc>, keys: &[Key]) -> impl IntoElement + use<> {
    view()
        .flex_col()
        .gap(px(GAP))
        .children(keys.iter().map(|key| cap(calc, *key, CAP_W, CAP_H)))
}

/// The touchpad: a raised white block with the four directions on its edges and the
/// centre click in the middle.
///
/// Drawn with layout rather than as a cross of separate buttons, because that is
/// what the device is: one big pad, and the arrows are printed on it.
fn touchpad(calc: Signal<Calc>) -> impl IntoElement + use<> {
    let arrow = |key: Key| {
        let size = 20.0;
        view()
            .focusable(false)
            .w(px(size))
            .h(px(size))
            .items_center()
            .justify_center()
            .rounded(px(3.0))
            .active(|style| style.opacity(0.5))
            .on_press(move || {
                calc.update(|model| {
                    model.press(key);
                });
                dispatch(calc);
            })
            .child(
                text(key.legend())
                    .text_size(px(12.0))
                    .text_color(move || rgb(KEY_INK)),
            )
    };
    let centre = view()
        .focusable(false)
        .w(px(34.0))
        .h(px(34.0))
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .border_1()
        .border_color(move || theme().border)
        .active(|style| style.opacity(0.6))
        .on_press(move || {
            calc.update(|model| {
                model.press(Key::Center);
            });
            dispatch(calc);
        });
    view()
        .flex_col()
        .w(px(CAP_W * 3.0 + GAP * 2.0))
        .h(px(CAP_H * 4.0 + GAP * 3.0))
        .items_center()
        .justify_center()
        .gap(px(GAP))
        .rounded(px(12.0))
        .bg(move || rgb(KEY_FACE))
        .child(arrow(TOUCHPAD[0]))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(GAP))
                .child(arrow(TOUCHPAD[1]))
                .child(centre)
                .child(arrow(TOUCHPAD[3])),
        )
        .child(arrow(TOUCHPAD[4]))
}

/// The keypad, as the device lays it out: the command band, the number block under
/// it, then the letter block.
fn keypad(calc: Signal<Calc>) -> impl IntoElement + use<> {
    let bands = ROWS
        .iter()
        .map(|row| band(calc, row).into_element())
        .collect::<Vec<_>>();

    let letters = LETTERS
        .iter()
        .map(|row| {
            let keys: Vec<AnyElement> = row
                .iter()
                .map(|cell| match cell {
                    Letter::Char(letter) => {
                        cap(calc, Key::Letter(*letter), LETTER_W, LETTER_H).into_element()
                    }
                    Letter::Key(key) => cap(calc, *key, LETTER_W, LETTER_H).into_element(),
                    // The space bar: one wide key, which is what the device prints.
                    Letter::Space(spans) => cap(
                        calc,
                        Key::Space,
                        LETTER_W * spans + LETTER_GAP * (spans - 1.0),
                        LETTER_H,
                    )
                    .into_element(),
                    Letter::Empty => view().w(px(LETTER_W)).into_element(),
                })
                .collect();
            view().flex_row().gap(px(LETTER_GAP)).children(keys)
        })
        .collect::<Vec<_>>();

    view()
        .flex_col()
        // A definite width, so the bands cannot drift apart and the wrap point is
        // the keypad's real size.
        .w(px(PAD_W))
        .p(px(10.0))
        .rounded(px(12.0))
        .bg(move || rgb(PAD_BG))
        .gap(px(GAP))
        .child(
            view()
                .flex_row()
                .items_start()
                .gap(px(GAP))
                .child(column(calc, TOP_LEFT))
                .child(touchpad(calc))
                .child(column(calc, TOP_RIGHT)),
        )
        .children(bands)
        .child(view().h(px(8.0)))
        .child(view().flex_col().gap(px(LETTER_GAP)).children(letters))
}

/// Under this width the keypad goes under the screen. It is the width at which the
/// two side by side stop fitting: 430 (screen) + 12 (gap) + 345 (pad) + 20 (page
/// padding), rounded up.
const NARROW: f32 = 830.0;

/// The app.
#[component]
pub fn App() -> impl IntoElement {
    let calc = signal(Calc::new());
    // The window's own width. It has to be measured on a view that is the *window's*
    // size: a content-sized view reports its children's width, which is the screen
    // and keypad added up and therefore always "wide" — that is why the first attempt
    // never switched.
    let width = signal(1024.0_f32);
    bind_keyboard(calc);

    app_window().id("study-calc").content(move || {
        view()
            .w_full()
            .h_full()
            .p(px(10.0))
            .bg(move || theme().background)
            .text_color(move || theme().foreground)
            .on_layout(move |bounds: &Bounds<Points>| {
                let measured = bounds.size.width.0;
                // The epsilon keeps the write from feeding its own layout pass.
                if measured > 1.0 && (measured - width.get()).abs() > 0.5 {
                    width.set(measured);
                }
            })
            .child(
                // A region, not an `if`: the content closure is built once, so the
                // choice has to be re-made when the window moves.
                when(
                    move || width.get() >= NARROW,
                    move || {
                        view()
                            .w_full()
                            .flex_row()
                            .gap(px(12.0))
                            .child(screen(calc))
                            .child(keypad(calc))
                    },
                )
                .otherwise(move || {
                    // A phone, or a split pane: the keypad goes under the screen, and
                    // the pair scrolls, because stacked they are taller than a phone.
                    scroll().w_full().h_full().child(
                        view()
                            .w_full()
                            .flex_col()
                            .gap(px(8.0))
                            .child(screen(calc))
                            .child(keypad(calc)),
                    )
                }),
            )
    })
}
