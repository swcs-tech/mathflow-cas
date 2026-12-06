//! The NSH shell: a screen pane and the CX II CAS keypad.
//!
//! Everything here is *drawing and wiring*. A press goes to
//! [`Calc::press`](crate::Calc::press) and whatever comes back redraws; no rule
//! about what a key means or what an answer is lives in this file, so the app's
//! behaviour is still proved by `cargo test` in `calc.rs`.

use std::time::Duration;

use nsh_base::theme;
use nsh_core::element::desktop::window as app_window;
use nsh_core::prelude::*;

use study_calc_keypad::{Key, Screen};
use study_calc_value::{AngleUnit, NumberMode};

use crate::calc::{Calc, Pane, Row};
use crate::graph::{axis_label, Analysis};
use crate::keys::HostKey;
use crate::mathbox::{layout_entry, MathBox};
use crate::pad::{Letter, LETTERS, ROWS, TOP_LEFT, TOP_RIGHT, TOUCHPAD};

/// The key colours: a smoked-glass charcoal body, luminous porcelain function
/// keys, slate-glass digit keys, and iOS system blue for latched modifiers.
const PAD_BG: u32 = 0x161a24e8;
const PAD_BORDER: u32 = 0xffffff2b;
const KEY_FACE: u32 = 0xfafcff;
const KEY_FACE_HOVER: u32 = 0xffffff;
const KEY_BORDER: u32 = 0xdbe4f0;
const KEY_LIP: u32 = 0xb8c5d8;
const KEY_INK: u32 = 0x0f172a;
const DIGIT_FACE: u32 = 0x2c3444;
const DIGIT_FACE_HOVER: u32 = 0x3a4458;
const DIGIT_BORDER: u32 = 0x4b566c;
const DIGIT_LIP: u32 = 0x1b212d;
const DIGIT_INK: u32 = 0xffffff;
const LIT_FACE: u32 = 0x0a84ff;
const LIT_LIP: u32 = 0x0062cc;
/// The device's second legends: sky blue on the dark glass body, above every cap.
const LEGEND_BLUE: u32 = 0x5ac8fa;

/// Liquid Glass surface helpers, adapting cleanly to light and dark themes.
fn glass(light: Rgba, dark: Rgba) -> AdaptiveColor {
    AdaptiveColor::new(light, dark)
}

fn glass_card_bg() -> AdaptiveColor {
    glass(rgba(0xffffffd8), rgba(0x1c212cd9))
}

fn glass_card_border() -> AdaptiveColor {
    glass(rgba(0xffffffea), rgba(0xffffff24))
}

fn glass_chrome_bg() -> AdaptiveColor {
    glass(rgba(0xf4f7fce0), rgba(0x161a23e0))
}

fn glass_hairline() -> AdaptiveColor {
    glass(rgba(0x0f172a14), rgba(0xffffff1a))
}

fn glass_pill_bg() -> AdaptiveColor {
    glass(rgba(0xffffffc4), rgba(0x283040cc))
}

fn glass_pill_hover() -> AdaptiveColor {
    glass(rgb(0xffffff), rgba(0x333d52e6))
}

fn glass_row_alt() -> AdaptiveColor {
    glass(rgba(0xf1f5fa99), rgba(0xffffff0a))
}

fn glass_capsule_bg() -> AdaptiveColor {
    glass(rgba(0xffffff80), rgba(0x1c212c99))
}

fn glass_active_tab_bg() -> AdaptiveColor {
    glass(rgb(0xffffff), rgba(0x2c3446f2))
}

fn glass_entry_bg() -> AdaptiveColor {
    glass(rgba(0xffffffb8), rgba(0x161a23b8))
}

/// The page bar, sampled off the handheld's own screen and finished as frosted
/// dark glass with a pill page tab and iOS green battery cell.
const PAGE_BAR: u32 = 0x1b202be0;
const PAGE_TAB: u32 = 0xffffffea;
const PAGE_INK: u32 = 0x0f172a;
const PAGE_TEXT: u32 = 0xf8fafc;
const PAGE_BATTERY: u32 = 0x34c759;

/// The width of one whole cap, and the gap between two caps.
///
/// Five columns of `CAP_W` and four `GAP`s make `PAD_INNER_W`; the outer body
/// adds `PAD_PADDING` on each side so no key ever clips or overflows the bezel.
const CAP_W: f32 = 64.0;
const CAP_H: f32 = 30.0;
const GAP: f32 = 6.0;
const PAD_PADDING: f32 = 12.0;
const PAD_INNER_W: f32 = CAP_W * 5.0 + GAP * 4.0;
const PAD_OUTER_W: f32 = PAD_INNER_W + PAD_PADDING * 2.0;

/// Every key reserves the same second-legend row height so caps in the same
/// band sit on a single horizontal baseline.
const LEGEND_H: f32 = 12.0;

/// The letter block has nine columns per row (`Ee, a..g, ?`). Sizing each cap to
/// `(PAD_INNER_W - LETTER_GAP * 8.0) / 9.0` aligns all nine columns flush with
/// the number block above them.
const LETTER_GAP: f32 = 3.5;
const LETTER_W: f32 = (PAD_INNER_W - LETTER_GAP * 8.0) / 9.0;
const LETTER_H: f32 = 28.0;

/// One key of a named size.
fn cap(calc: Signal<Calc>, key: Key, width: f32, height: f32) -> impl IntoElement + use<> {
    cap_styled(calc, key, width, height, false, None)
}

/// The blue legend above a key, reserving a fixed height so caps stay aligned.
fn second_legend(key: Key, width: f32) -> impl IntoElement + use<> {
    let label = key.second_legend();
    view()
        .h(px(LEGEND_H))
        .items_center()
        .justify_end()
        .pb(px(1.0))
        .child(
            text(label)
                .whitespace_nowrap()
                .text_size(px(if width < CAP_W { 8.0 } else { 9.0 }))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || rgb(LEGEND_BLUE)),
        )
}

/// Which side of a split keycap this half occupies, if any.
#[derive(Clone, Copy)]
enum SplitSide {
    Left,
    Right,
}

/// One key, dark if it is one of the number block's digit caps.
fn cap_tinted(
    calc: Signal<Calc>,
    key: Key,
    width: f32,
    height: f32,
    digit: bool,
) -> impl IntoElement + use<> {
    cap_styled(calc, key, width, height, digit, None)
}

fn cap_styled(
    calc: Signal<Calc>,
    key: Key,
    width: f32,
    height: f32,
    digit: bool,
    split: Option<SplitSide>,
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
    let mut face = view()
        .focusable(false)
        .cursor_pointer()
        .w(px(width))
        .h(px(height))
        .items_center()
        .justify_center()
        .border_1()
        .border_b(px(2.0))
        .border_color(move || {
            if lit() {
                rgb(LIT_FACE)
            } else if digit {
                rgb(DIGIT_BORDER)
            } else {
                rgb(KEY_BORDER)
            }
        })
        .border_b_color(move || {
            if lit() {
                rgb(LIT_LIP)
            } else if digit {
                rgb(DIGIT_LIP)
            } else {
                rgb(KEY_LIP)
            }
        })
        .bg(move || {
            if lit() {
                rgb(LIT_FACE)
            } else if digit {
                rgb(DIGIT_FACE)
            } else {
                rgb(KEY_FACE)
            }
        })
        .hover(move |style| {
            style.bg(if digit {
                rgb(DIGIT_FACE_HOVER)
            } else {
                rgb(KEY_FACE_HOVER)
            })
        })
        .active(|style| style.opacity(0.75))
        .on_press(move || {
            calc.update(|model| {
                model.press(key);
            });
            dispatch(calc);
        })
        .child(
            // A legend never wraps: `catalog` is wider than the half cap
            // it sits in, and a wrapped legend reads as two keys.
            text(legend_of(key))
                .whitespace_nowrap()
                .font_weight(if digit {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_size(px(match legend_of(key).chars().count() {
                    0..=2 => 12.0,
                    3..=4 => 10.5,
                    // `catalog` is seven characters in a half cap: the
                    // device prints it as small type, and so does the pad.
                    _ => 8.0,
                }))
                .text_color(move || {
                    if lit() || digit {
                        rgb(DIGIT_INK)
                    } else {
                        rgb(KEY_INK)
                    }
                }),
        );
    face = match split {
        Some(SplitSide::Left) => face.rounded_l(px(9.0)).rounded_r(px(0.0)),
        Some(SplitSide::Right) => face.rounded_r(px(9.0)).rounded_l(px(0.0)),
        None => face.rounded(px(9.0)),
    };
    view()
        .flex_col()
        .w(px(width))
        .items_center()
        // The wrapper only draws: a touch on the legend's row belongs to the cap
        // beneath it, not to a column that has nothing to press.
        .pointer_events(PointerEvents::BoxNone)
        .child(second_legend(key, width))
        .child(face)
}

/// Half of a split cap: two keys under one outline, divided by a crisp seam.
fn half_cap(calc: Signal<Calc>, key: Key, first: bool) -> impl IntoElement + use<> {
    let side = if first {
        SplitSide::Left
    } else {
        SplitSide::Right
    };
    cap_styled(calc, key, CAP_W / 2.0, CAP_H, false, Some(side))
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
                // A save clears its own status and leaves a warning if it has one.
                Ok(true) => {}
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

/// The boxes of the line being drawn: where each one sits in the text, and which
/// one the caret is in.
///
/// A history row has no boxes, so it draws through [`Slots::none`].
struct Slots<'a> {
    /// The line position of each box, in drawing order.
    positions: &'a [usize],
    /// Where the caret is, as a line position.
    caret: usize,
    /// How many boxes have been drawn so far.
    drawn: usize,
    /// The app, so a click on a box can put the caret in it.
    calc: Option<Signal<Calc>>,
    /// The blink the caret follows, when this line has a caret at all.
    blink: Option<Signal<bool>>,
}

impl Slots<'_> {
    fn none() -> Self {
        Self {
            positions: &[],
            caret: 0,
            drawn: 0,
            calc: None,
            blink: None,
        }
    }
}

/// One [`MathBox`] as views.
///
/// The three stacked shapes are drawn with layout rather than a canvas: a fraction
/// is a column (numerator, a one-pixel rule, denominator), a power is a row whose
/// exponent is smaller and lifted, and a radical is the sign with a rule over its
/// argument. That keeps the text selectable and lets the rows size themselves.
fn math(boxed: &MathBox, size: f32) -> AnyElement {
    math_slots(boxed, size, &mut Slots::none())
}

fn math_slots(boxed: &MathBox, size: f32, slots: &mut Slots<'_>) -> AnyElement {
    let ink = move || theme().foreground;
    match boxed {
        MathBox::Sym(glyphs) => text(glyphs.clone())
            .text_size(px(size))
            .text_color(ink)
            .into_element(),
        // The caret, standing in the maths: inside a radical, a fraction or a
        // bracket, where the next character will land.
        MathBox::Caret => caret(size, slots.blink).into_element(),
        // The device's empty box: a dashed outline where a template waits for what
        // goes in it. A box the line has is a place in the line, so a click puts the
        // caret in it, and the caret is drawn inside the box it is in. A box the
        // picture invented has no place, and nothing to click.
        MathBox::Slot | MathBox::Blank => {
            let position = match boxed {
                MathBox::Slot => {
                    let index = slots.drawn;
                    slots.drawn += 1;
                    slots.positions.get(index).copied()
                }
                _ => None,
            };
            let mut slot = view()
                // Room around the box, so it reads as a place of its own beside the
                // value next to it rather than a glyph wedged against it.
                .w(px(size * 0.8))
                .h(px(size * 1.12))
                .mx(px(size * 0.1))
                .items_center()
                .justify_center()
                .border_1()
                .border_dashed()
                .border_color(move || theme().muted_foreground);
            if position == Some(slots.caret) {
                slot = slot.child(caret(size, slots.blink));
            }
            if let (Some(position), Some(calc)) = (position, slots.calc) {
                slot = slot
                    .focusable(false)
                    .cursor_pointer()
                    .hover(move |style| style.bg(theme().border))
                    .on_press(move || {
                        calc.update(|model| model.set_caret(position));
                    });
            }
            slot.into_element()
        }
        MathBox::Row(items) => {
            let children: Vec<AnyElement> = items
                .iter()
                .map(|item| math_slots(item, size, slots))
                .collect();
            view()
                .flex_row()
                .items_center()
                .children(children)
                .into_element()
        }
        MathBox::Fraction(numerator, denominator) => view()
            .flex_col()
            .items_center()
            .child(math_slots(numerator, size, slots))
            .child(view().h(px((size * 0.08).max(1.0))).w_full().bg(ink))
            .child(math_slots(denominator, size, slots))
            .into_element(),
        MathBox::Power(base, exponent) => view()
            .flex_row()
            .items_start()
            .child(math_slots(base, size, slots))
            .child(
                view()
                    .mt(px(-size * 0.35))
                    .child(math_slots(exponent, size * 0.7, slots)),
            )
            .into_element(),
        MathBox::Radical { degree, radicand } => {
            // The sign reaches the bar over every row of the radicand, and its top
            // is the bar's line, which is why the row starts at the top.
            let height = radical_height(size, radicand.rows());
            let radical = radical_sign(size, height);
            // The bar clears the radicand's caps by 0.6 of a cap height and hangs
            // 0.5 of a cap past the text on each side, both measured off the device.
            // The radicand sits at the bottom of the box rather than at its top:
            // that is what puts the extra height of a raised exponent above the
            // maths, where the device puts it, instead of below the sign.
            let body = view()
                .flex_col()
                .justify_end()
                .min_h(px(height))
                .border_t(px((size * 0.072).max(1.0)))
                .border_color(ink)
                .px(px(size * 0.32))
                .child(math_slots(radicand, size, slots));
            let mut row = view().flex_row().items_start();
            if let Some(degree) = degree {
                row = row.child(
                    view()
                        .mt(px(-size * 0.35))
                        .child(math_slots(degree, size * 0.55, slots)),
                );
            }
            row.child(radical).child(body).into_element()
        }
        MathBox::Group(inner) => view()
            .flex_row()
            .items_center()
            .child(text("(").text_size(px(size)).text_color(ink))
            .child(math_slots(inner, size, slots))
            .child(text(")").text_size(px(size)).text_color(ink))
            .into_element(),
    }
}

/// The radical sign, drawn rather than typed.
///
/// A font's `√` is a chevron that reads as a check mark beside a box; the device
/// draws the sign itself, and this is that shape measured off its screen at 200%
/// and 400% zoom (`fixtures/oracle/screens/device-radical.png`): a narrow, tall V —
/// a hook a fixed three quarters of a cap long, a rising stroke within 7° of
/// vertical, and a tip that meets the bar. The sign is 0.6 of a cap wide and its
/// stroke and bar are one device pixel.
fn radical_sign(size: f32, height: f32) -> impl IntoElement {
    let width = size * 0.43;
    // The hook is the same length whatever the sign's height: the radicand grows the
    // stroke above it, not the tick below.
    let hook = size * 0.53;
    canvas(move || {
        Painter::new()
            .stroke_color(color(theme().foreground))
            .line_width((size * 0.072).max(1.0))
            .begin_path()
            // The hook's tip, then the vertex under the radicand's baseline, then
            // up to the box's own edge, so the stroke meets the bar's left end.
            .move_to(width * 0.05, height - hook)
            .line_to(width * 0.5, height * 0.99)
            .line_to(width, height * 0.02)
            .stroke()
    })
    .w(px(width))
    .h(px(height))
}

/// How tall the sign is, in pixels: measured off the device over three radicands —
/// one row is 2.0 cap heights, a raised exponent 2.7, and a stacked fraction 4.4
/// (`√2`, `√(x²+2x−5)`, `√(1/2)` at 200% zoom). A cap is 0.71 of the font size, and
/// the growth is not linear: a stacked row is taller than a lifted one, which is
/// why the fit below bends.
fn radical_height(size: f32, rows: u32) -> f32 {
    let extra = rows.saturating_sub(1) as f32;
    size * (1.38 + 0.18 * extra + 0.32 * extra * extra)
}

/// The device's page bar: the `1.1` tab, the document's name, the angle unit and
/// the battery, in a charcoal strip 23 px tall measured off the handheld.
///
/// It is furniture — nothing here is a control of its own yet. The page arrows, the
/// `+page` legend and the app switcher are page layouts, which are not built.
fn page_bar(calc: Signal<Calc>) -> impl IntoElement + use<> {
    let angle = move || match calc.get().settings().angle {
        AngleUnit::Radian => "RAD",
        AngleUnit::Degree => "DEG",
        AngleUnit::Gradian => "GRAD",
    };
    // A document with unsaved changes carries a star before its name, as the
    // device marks it.
    let name = move || {
        let model = calc.get();
        if model.is_changed() {
            format!("*{}", model.document_name())
        } else {
            model.document_name()
        }
    };
    view()
        .w_full()
        .h(px(26.0))
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .px(px(8.0))
        .bg(move || rgba(PAGE_BAR))
        .backdrop_blur(px(14.0))
        .border_b_1()
        .border_color(move || rgba(0xffffff1a))
        .child(
            // The tab of page 1.1: frosted pill, and the one part of the bar the device
            // lets a reader press to change page.
            view()
                .w(px(34.0))
                .h(px(18.0))
                .rounded_full()
                .items_center()
                .justify_center()
                .bg(move || rgba(PAGE_TAB))
                .child(
                    text("1.1")
                        .text_size(px(9.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || rgb(PAGE_INK)),
                ),
        )
        .child(
            // A long document name is clipped, not wrapped: the bar is 23 px tall and
            // the device shortens the name rather than growing a second line.
            view()
                .flex_1()
                .h_full()
                .items_center()
                .justify_center()
                .overflow_hidden()
                .child(
                    text(name)
                        .whitespace_nowrap()
                        .text_size(px(10.0))
                        .text_color(move || rgb(PAGE_TEXT)),
                ),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(5.0))
                .child(
                    text(angle)
                        .text_size(px(9.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || rgb(PAGE_TEXT)),
                )
                .child(battery()),
        )
}

/// The battery, upright with its nub, as the device's own status glyph draws it.
fn battery() -> impl IntoElement {
    view()
        .flex_col()
        .items_center()
        .child(
            view()
                .w(px(5.0))
                .h(px(2.0))
                .rounded_t(px(1.5))
                .bg(move || rgb(PAGE_TEXT)),
        )
        .child(
            view()
                .w(px(9.0))
                .h(px(13.0))
                .rounded(px(2.5))
                .p(px(1.0))
                .border_1()
                .border_color(move || rgb(PAGE_TEXT))
                .child(
                    view()
                        .w_full()
                        .h_full()
                        .rounded(px(1.5))
                        .bg(move || rgb(PAGE_BATTERY)),
                ),
        )
}

/// The block caret: a term in a box, and at the end of the line. It is sized from
/// the text it stands in, so the caret in a root's notch is the notch's height.
///
/// It blinks, which is what tells a reader the line is live rather than a picture of
/// one. With no blink given it stays lit: a history row's maths has no caret.
fn caret(size: f32, blink: Option<Signal<bool>>) -> impl IntoElement {
    view()
        .w(px(2.0))
        .h(px(size * 1.1))
        .mx(px(1.5))
        .rounded_full()
        .bg(move || rgb(LIT_FACE))
        .opacity(move || match blink {
            Some(blink) if !blink.get() => 0.0_f32,
            _ => 1.0_f32,
        })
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
fn history_row(row: Row, index: usize) -> impl IntoElement {
    let odd = index % 2 == 1;
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .w_full()
        .gap(px(12.0))
        // The device's row metrics, measured at 150% zoom: six pixels in on the
        // left, ten out on the right, 32 tall, and no rule between rows — the
        // alternating shading is the only separator it draws.
        .pl(px(12.0))
        .pr(px(14.0))
        .py(px(8.0))
        .bg(move || {
            if odd {
                glass_row_alt()
            } else {
                AdaptiveColor::TRANSPARENT
            }
        })
        .child(
            // The input is drawn from its own tree; a line that does not parse is
            // shown as typed, which is what it is.
            entry_math(&row.input, 14.0).unwrap_or_else(|| {
                text(row.input.clone())
                    .text_size(px(14.0))
                    .text_color(move || theme().muted_foreground)
                    .into_element()
            }),
        )
        .child(if row.failed {
            text(row.output.clone())
                .text_size(px(13.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().destructive)
                .into_element()
        } else {
            // An answer is maths too: `1/3` stacks, `√2` gets its bar.
            entry_math(&row.output, 15.5)
                .unwrap_or_else(|| {
                    text(row.output.clone())
                        .text_size(px(15.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .into_element()
                })
        })
}

/// The entry line, with a crisp caret at the cursor.
///
/// A [`dynamic`] region, not an `if`: the content closure is built once, and a
/// [`when`] branch is made again only when its condition *flips* — so a static tree
/// answered "plain, maths, done" and then showed the first keystroke forever. This
/// is made again on every change the line makes.
fn entry_line(calc: Signal<Calc>) -> impl IntoElement + use<> {
    // The caret blinks. The task lives as long as this build, so it goes with the
    // line it was made for.
    let blink = signal(true);
    set_interval(Duration::from_millis(530), move || {
        blink.update(|lit| *lit = !*lit);
    });
    view()
        .flex_col()
        .w_full()
        .min_h(px(46.0))
        .justify_center()
        // The same insets as a row: the device writes the line where a row's
        // maths starts.
        .pl(px(12.0))
        .pr(px(14.0))
        .py(px(11.0))
        .bg(glass_entry_bg)
        .child(dynamic(move || {
            let model = calc.get();
            let entry = model.entry();
            let at = model.cursor();
            let rest: String = entry.chars().skip(at).collect();
            let on_a_box = entry.chars().nth(at) == Some(study_calc_keypad::BOX);
            // Maths at the end of the line, on a box, or with only boxes and closing
            // brackets right of the caret, and only when the text makes a tree. A
            // caret anywhere else would need a caret per box; the plain form is
            // honest about not having that yet.
            let right_of_caret = rest
                .chars()
                .all(|c| matches!(c, ')' | ']' | '}' | study_calc_keypad::BOX));
            // Each `◻` in the text is a box in the picture, in the same order, so a
            // click on one puts the caret at its place in the line.
            let positions: Vec<usize> = entry
                .chars()
                .enumerate()
                .filter(|(_, glyph)| *glyph == study_calc_keypad::BOX)
                .map(|(index, _)| index)
                .collect();
            let mut slots = Slots {
                positions: &positions,
                caret: at,
                drawn: 0,
                calc: Some(calc),
                blink: Some(blink),
            };
            let mut row = view().flex_row().items_center();
            let whole = layout_entry(&entry);
            // 1. The whole line, when the caret is somewhere the picture can put it:
            //    at the end, in a box, or with only boxes and closing brackets after.
            if let Some(boxed) = whole.as_ref().filter(|_| right_of_caret || on_a_box) {
                row = row.child(math_slots(boxed, 18.0, &mut slots));
                // The caret is drawn inside the box it is in.
                if !on_a_box {
                    row = row.child(caret(20.0, Some(blink)));
                }
                return row.into_element();
            }
            // 2. The caret is in the middle of the line: it is drawn in the maths
            //    itself, inside the bracket or the value that holds it. This keeps
            //    the shape whole — a `÷` to the left of the caret is still a fraction
            //    — where cutting the text in two would invent a box beside it.
            if let Some(boxed) = crate::mathbox::layout_caret(&entry, at) {
                return row
                    .child(math_slots(&boxed, 18.0, &mut slots))
                    .into_element();
            }
            // 3. The shape, with the caret after it: the picture then only lies about
            //    where the caret is, where the characters would lie about the maths.
            if let Some(boxed) = whole {
                return row
                    .child(math_slots(&boxed, 18.0, &mut slots))
                    .child(caret(20.0, Some(blink)))
                    .into_element();
            }
            // 4. Nothing makes a tree: the characters, as typed.
            row = row
                .child(text(entry.chars().take(at).collect::<String>()).text_size(px(18.0)))
                .child(caret(20.0, Some(blink)))
                .child(
                    text(if rest.is_empty() {
                        " ".to_string()
                    } else {
                        rest
                    })
                    .text_size(px(18.0)),
                );
            row.into_element()
        }))
}

/// A compact status badge pill.
fn status_pill(label: impl IntoReactive<SharedString>) -> impl IntoElement {
    view()
        .px(px(9.0))
        .py(px(2.5))
        .rounded_full()
        .bg(glass_pill_bg)
        .border_1()
        .border_color(glass_hairline)
        .child(
            text(label)
                .text_size(px(10.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
}

/// The strip under the entry line: the document settings, and any screen that is
/// open.
fn status(calc: Signal<Calc>) -> impl IntoElement + use<> {
    let mode = move || match calc.get().settings().mode {
        NumberMode::Exact => "EXACT",
        NumberMode::Auto => "AUTO",
        NumberMode::Approximate => "APPROX",
    };
    let vars = move || {
        let count = calc.get().variables().names().len();
        format!("{count} var{}", if count == 1 { "" } else { "s" })
    };
    let detail = move || {
        let model = calc.get();
        let mut parts = Vec::new();
        if let Some(status) = model.status() {
            parts.push(status.to_string());
        }
        match model.pane() {
            Pane::Scratchpad => {}
            Pane::Variables => parts.push("vars".to_string()),
            Pane::Catalog => {
                let rows = model.catalog_rows().len();
                parts.push(format!(
                    "catalog: {} match{}",
                    rows,
                    if rows == 1 { "" } else { "es" }
                ));
            }
            Pane::Settings => parts.push("settings".to_string()),
            Pane::Home => parts.push("home".to_string()),
            Pane::Menu => parts.push(format!("menu ({} items)", model.picker_rows().len())),
            Pane::Trig => parts.push(format!("trig ({} items)", model.picker_rows().len())),
            Pane::Prompt(prompt) => parts.push(prompt.title().to_lowercase()),
            Pane::Path(cmd) => {
                let what = match cmd {
                    crate::calc::DocumentCommand::Open => "open",
                    _ => "save as",
                };
                parts.push(format!("{what}: {}", model.path_entry()));
            }
            Pane::Graphs => match model.graph().curve.as_ref() {
                Some(expression) => {
                    parts.push(format!("{expression}  {}", window_label(model.graph().window)));
                }
                None => parts.push("type f(x) and press enter".to_string()),
            },
            Pane::NotBuilt(screen) => parts.push(format!("[{} not built]", screen_name(screen))),
        }
        parts.join("  ·  ")
    };
    view()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .px(px(12.0))
        .py(px(7.0))
        .bg(glass_chrome_bg)
        .child(
            view()
                .flex_row()
                .items_center()
                // The angle unit and the document's name live in the page bar, as
                // they do on the device, so the strip carries only what it cannot.
                .gap(px(5.0))
                .child(status_pill(mode))
                .child(status_pill(vars)),
        )
        .child(
            text(detail)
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

/// Shared card shell for the screen's active pane.
fn pane_card() -> View {
    view()
        .w_full()
        .h_full()
        .flex_col()
        .rounded(px(22.0))
        .border_1()
        .border_color(glass_card_border)
        .bg(glass_card_bg)
        .backdrop_blur(px(20.0))
        .shadow_lg()
        .overflow_hidden()
}

/// Shared pane header bar.
fn pane_header(title: impl IntoReactive<SharedString>) -> impl IntoElement {
    view()
        .w_full()
        .px(px(16.0))
        .py(px(11.0))
        .border_b_1()
        .border_color(glass_hairline)
        .bg(glass_chrome_bg)
        .child(
            text(title)
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        )
}

/// Shared pane footer hint bar.
fn pane_footer(hint: &'static str) -> impl IntoElement {
    view()
        .w_full()
        .px(px(16.0))
        .py(px(8.0))
        .border_t_1()
        .border_color(glass_hairline)
        .bg(glass_chrome_bg)
        .child(
            text(hint)
                .text_size(px(11.0))
                .text_color(move || theme().muted_foreground),
        )
}

/// The screen pane: tabs on top, and the active pane filling the rest.
fn screen(calc: Signal<Calc>, plot_size: Signal<(f32, f32)>) -> AnyElement {
    // One container with zero gap holds all conditional panes so inactive panes
    // contribute zero spacing.
    view()
        .flex_1()
        .h_full()
        .flex_col()
        .gap(px(8.0))
        .child(tabs(calc))
        .child(page_bar(calc))
        .child(
            view()
                .flex_1()
                .w_full()
                .overflow_hidden()
                .child(
                    when(
                        move || is_page(calc.get().pane()),
                        move || page(calc, plot_size),
                    )
                    .otherwise(|| view().hidden()),
                )
                .child(
                    when(
                        move || calc.get().pane() == Pane::Home,
                        move || home_pane(calc),
                    )
                    .otherwise(|| view().hidden()),
                )
                .child(
                    when(
                        move || calc.get().pane() == Pane::Variables,
                        move || variables_pane(calc),
                    )
                    .otherwise(|| view().hidden()),
                )
                .child(
                    when(
                        move || calc.get().pane() == Pane::Catalog,
                        move || catalog_pane(calc),
                    )
                    .otherwise(|| view().hidden()),
                )
                .child(
                    when(
                        move || calc.get().pane() == Pane::Settings,
                        move || settings_pane(calc),
                    )
                    .otherwise(|| view().hidden()),
                )
                .child(
                    when(
                        move || matches!(calc.get().pane(), Pane::Prompt(_)),
                        move || match calc.get().pane() {
                            Pane::Prompt(prompt) => prompt_pane(calc, prompt).into_element(),
                            _ => view().hidden().into_element(),
                        },
                    )
                    .otherwise(|| view().hidden()),
                )
                .child(
                    when(
                        move || matches!(calc.get().pane(), Pane::Menu | Pane::Trig),
                        move || picker_pane(calc),
                    )
                    .otherwise(|| view().hidden()),
                )
                .child(
                    when(
                        move || matches!(calc.get().pane(), Pane::Path(_)),
                        move || match calc.get().pane() {
                            Pane::Path(command) => path_pane(calc, command).into_element(),
                            _ => view().hidden().into_element(),
                        },
                    )
                    .otherwise(|| view().hidden()),
                )
        )
        .into_element()
}

/// Whether the screen is one of the page's apps, rather than a screen on top of them.
fn is_page(pane: Pane) -> bool {
    matches!(pane, Pane::Scratchpad | Pane::Graphs)
}

/// The page: one to four panes, each showing one of the two apps.
///
/// The device's `doc → Page Layout` splits a page into panes, and the apps inside
/// them are the ones this app already runs — so a split page is layout over state
/// that exists, with both panes reading and writing the same Calculator and plot.
fn page(calc: Signal<Calc>, plot_size: Signal<(f32, f32)>) -> AnyElement {
    // Which panes the layout shows. Three is one row of three; four is two rows of
    // two, as the device arranges them.
    let shown = move |index: usize| {
        let layout = calc.get().page().layout();
        match index {
            0 => true,
            1 => layout >= 2,
            2 => layout == 3 || layout == 4,
            3 => layout == 4,
            _ => false,
        }
    };
    let slot = move |index: usize| -> AnyElement {
        let app = move || {
            calc.get()
                .page()
                .apps()
                .get(index)
                .copied()
                .unwrap_or(crate::calc::PageApp::Calculator)
        };
        // The pane the keys are on is the one outlined, worked out from the screen
        // rather than trusted from a second field: the outline can then never say a
        // pane has the keys when the keys are elsewhere.
        let active = move || {
            calc.get()
                .page()
                .apps()
                .iter()
                .position(|app| app.pane() == calc.get().pane())
                == Some(index)
        };
        view()
            .flex_1()
            .h_full()
            .rounded(px(10.0))
            .border_1()
            .border_color(move || {
                if active() {
                    theme().primary
                } else {
                    theme().border
                }
            })
            .child(
                when(
                    move || app() == crate::calc::PageApp::Calculator,
                    move || scratchpad(calc),
                )
                .otherwise(|| view().hidden()),
            )
            .child(
                when(
                    move || app() == crate::calc::PageApp::Graphs,
                    move || graph_pane(calc, plot_size),
                )
                .otherwise(|| view().hidden()),
            )
            .into_element()
    };
    view()
        .w_full()
        .h_full()
        .flex_col()
        .gap(px(6.0))
        .child(
            view()
                .flex_1()
                .w_full()
                .flex_row()
                .gap(px(6.0))
                .child(slot(0))
                .child(
                    when(move || shown(1), move || slot(1))
                        .otherwise(|| view().hidden()),
                )
                .child(
                    when(
                        move || calc.get().page().layout() == 3,
                        move || slot(2),
                    )
                    .otherwise(|| view().hidden()),
                ),
        )
        .child(
            when(
                move || calc.get().page().layout() == 4,
                move || {
                    view()
                        .flex_1()
                        .w_full()
                        .flex_row()
                        .gap(px(6.0))
                        .child(slot(2))
                        .child(slot(3))
                },
            )
            .otherwise(|| view().hidden()),
        )
        .into_element()
}

/// The app switcher: the device's `home` screen, which picks an app for the pane.
fn home_pane(calc: Signal<Calc>) -> impl IntoElement + use<> {
    let rows = move || {
        calc.get()
            .home_rows()
            .into_iter()
            .enumerate()
            .map(|(index, (name, live))| {
                view()
                    .focusable(false)
                    .cursor_pointer()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px(px(12.0))
                    .py(px(9.0))
                    .rounded(px(8.0))
                    .bg(move || {
                        if live {
                            theme().background
                        } else {
                            theme().muted
                        }
                    })
                    .border_1()
                    .border_color(move || theme().border)
                    .hover(move |style| style.bg(theme().background))
                    .active(|style| style.opacity(0.75))
                    .on_press(move || {
                        calc.update(|model| model.choose_app(index));
                    })
                    .child(
                        text(name)
                            .text_size(px(13.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || {
                                if live {
                                    theme().foreground
                                } else {
                                    theme().muted_foreground
                                }
                            }),
                    )
                    .child(
                        text(if live { "open" } else { "not built" })
                            .text_size(px(11.0))
                            .text_color(move || theme().muted_foreground),
                    )
                    .into_element()
            })
            .collect::<Vec<AnyElement>>()
    };
    pane_card()
        .child(pane_header("Home"))
        .child(
            scroll().w_full().flex_1().child(
                view()
                    .flex_col()
                    .gap(px(6.0))
                    .p(px(12.0))
                    .child(dynamic(rows)),
            ),
        )
        .child(pane_footer(
            "Press an app to open it in the current pane; Esc leaves",
        ))
}

/// The scratchpad: history, the entry line, the status strip.
fn scratchpad(calc: Signal<Calc>) -> AnyElement {
    pane_card()
        .child(
            // A scroll view, not a list capped at ten rows: the device's own history
            // scrolls, and a user who cannot reach an answer they just computed has
            // lost it.
            scroll().w_full().flex_1().child(
                view()
                    .flex_col()
                    .w_full()
                    .child(
                        when(
                            move || calc.get().history_all().is_empty(),
                            || {
                                view()
                                    .w_full()
                                    .py(px(48.0))
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        text("Type an expression or use the keypad, then press Enter")
                                            .text_size(px(13.0))
                                            .text_color(move || theme().muted_foreground),
                                    )
                            },
                        )
                        .otherwise(view),
                    )
                    .child(each(
                        move || calc.get().history_all().to_vec(),
                        |row: &Row| (row.input.clone(), row.output.clone()),
                        |row, index| history_row(row.get(), index.get()),
                    )),
            ),
        )
        .child(view().h(px(1.0)).bg(glass_hairline))
        .child(entry_line(calc))
        .child(view().h(px(1.0)).bg(glass_hairline))
        .child(status(calc))
        .into_element()
}

/// The variables screen: what `a`–`z` hold.
fn variables_pane(calc: Signal<Calc>) -> impl IntoElement + use<> {
    let rows = move || {
        let model = calc.get();
        let listing = model.variable_listing();
        if listing.is_empty() {
            return vec![view()
                .py(px(24.0))
                .items_center()
                .child(
                    text("No variables stored yet")
                        .text_size(px(13.5))
                        .text_color(move || theme().muted_foreground),
                )
                .into_element()];
        }
        listing
            .into_iter()
            .map(|row| {
                view()
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(6.0))
                    .border_b_1()
                    .border_color(move || theme().border)
                    .child(
                        text(row)
                            .text_size(px(14.5))
                            .text_color(move || theme().foreground),
                    )
                    .into_element()
            })
            .collect::<Vec<AnyElement>>()
    };
    pane_card()
        .child(pane_header("Variables"))
        .child(
            scroll().w_full().flex_1().child(
                view()
                    .flex_col()
                    .gap(px(4.0))
                    .p(px(10.0))
                    .child(dynamic(rows)),
            ),
        )
        .child(pane_footer("Press a letter to insert that variable; Esc leaves"))
}

/// The app tabs: Calculator, Graphs — styled as an iOS 26 Liquid Glass pill segmented control.
fn tabs(calc: Signal<Calc>) -> impl IntoElement + use<> {
    let tab = move |label: &'static str, pane: Pane| {
        let lit = move || calc.get().pane() == pane;
        view()
            .focusable(false)
            .cursor_pointer()
            .px(px(16.0))
            .py(px(6.0))
            .rounded_full()
            .bg(move || {
                if lit() {
                    glass_active_tab_bg()
                } else {
                    AdaptiveColor::TRANSPARENT
                }
            })
            .hover(move |style| style.bg(glass_pill_hover()))
            .active(|style| style.opacity(0.8))
            .on_press(move || {
                calc.update(|model| model.show(pane));
            })
            .child(
                text(label)
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || {
                        if lit() {
                            theme().foreground
                        } else {
                            theme().muted_foreground
                        }
                    }),
            )
    };
    view()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .child(
            view()
                .flex_row()
                .gap(px(4.0))
                .p(px(4.0))
                .rounded_full()
                .bg(glass_capsule_bg)
                .border_1()
                .border_color(glass_card_border)
                .backdrop_blur(px(14.0))
                .shadow_sm()
                .child(tab("Calculator", Pane::Scratchpad))
                .child(tab("Graphs", Pane::Graphs)),
        )
        .child(
            view()
                .px(px(10.0))
                .py(px(4.0))
                .rounded_full()
                .bg(glass_capsule_bg)
                .border_1()
                .border_color(glass_card_border)
                .child(
                    text("TI-Nspire CX II CAS")
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().muted_foreground),
                ),
        )
}

/// The function catalog: what the engine answers, filtered as you type.
fn catalog_pane(calc: Signal<Calc>) -> impl IntoElement + use<> {
    let rows = move || {
        let model = calc.get();
        let listing = model.catalog_rows();
        if listing.is_empty() {
            return vec![view()
                .py(px(24.0))
                .items_center()
                .child(
                    text("No matching functions")
                        .text_size(px(13.0))
                        .text_color(move || theme().muted_foreground),
                )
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
                    .items_center()
                    .justify_between()
                    .px(px(12.0))
                    .py(px(7.0))
                    .rounded(px(10.0))
                    .bg(move || {
                        if chosen {
                            rgb(LIT_FACE).into()
                        } else {
                            AdaptiveColor::TRANSPARENT
                        }
                    })
                    .child(
                        text(name)
                            .text_size(px(13.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || {
                                if chosen {
                                    theme().primary_foreground
                                } else {
                                    theme().foreground
                                }
                            }),
                    )
                    .child(
                        text(shape)
                            .text_size(px(11.0))
                            .text_color(move || {
                                if chosen {
                                    theme().primary_foreground
                                } else {
                                    theme().muted_foreground
                                }
                            }),
                    )
                    .into_element()
            })
            .collect::<Vec<AnyElement>>()
    };
    pane_card()
        .child(pane_header("Catalog"))
        .child(
            view()
                .px(px(12.0))
                .py(px(8.0))
                .border_b_1()
                .border_color(glass_hairline)
                .child(
                    view()
                        .px(px(14.0))
                        .py(px(7.0))
                        .rounded_full()
                        .bg(glass_pill_bg)
                        .border_1()
                        .border_color(glass_hairline)
                        .child(
                            text(move || {
                                let search = calc.get().catalog_search().to_string();
                                if search.is_empty() {
                                    "Type to filter...".to_string()
                                } else {
                                    search
                                }
                            })
                            .text_size(px(13.5))
                            .text_color(move || {
                                if calc.get().catalog_search().is_empty() {
                                    theme().muted_foreground
                                } else {
                                    theme().foreground
                                }
                            }),
                        ),
                ),
        )
        .child(
            scroll().w_full().flex_1().child(
                view()
                    .flex_col()
                    .gap(px(2.0))
                    .p(px(8.0))
                    // `dynamic`, not `children`: the filter changes long after this is
                    // built, and a plain `children` would freeze the first list.
                    .child(dynamic(rows)),
            ),
        )
        .child(pane_footer("Enter inserts top match; Esc leaves"))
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
                    .cursor_pointer()
                    .px(px(14.0))
                    .py(px(9.0))
                    .rounded(px(12.0))
                    .bg(move || {
                        if chosen {
                            rgb(LIT_FACE).into()
                        } else {
                            glass_pill_bg()
                        }
                    })
                    .hover(move |style| {
                        if chosen {
                            style
                        } else {
                            style.bg(glass_pill_hover())
                        }
                    })
                    .active(|style| style.opacity(0.75))
                    .on_press(move || {
                        // The pad's `enter` is what commits a choice, so a click
                        // goes through the same key the device would use.
                        calc.update(|model| {
                            model.set_prompt_pick(index);
                            model.press(Key::Enter);
                        });
                    })
                    .child(
                        text(*choice)
                            .text_size(px(14.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || {
                                if chosen {
                                    theme().primary_foreground
                                } else {
                                    theme().foreground
                                }
                            }),
                    )
                    .into_element()
            })
            .collect::<Vec<AnyElement>>()
    };
    pane_card()
        .child(pane_header(prompt.title()))
        .child(
            scroll().w_full().flex_1().child(
                view()
                    .flex_col()
                    .gap(px(6.0))
                    .p(px(12.0))
                    .child(dynamic(rows)),
            ),
        )
        .child(pane_footer("Enter inserts the highlight; Esc leaves"))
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
                    .cursor_pointer()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px(px(12.0))
                    .py(px(7.0))
                    .rounded(px(10.0))
                    .bg(move || rgba(0xffffff00))
                    .hover(move |style| style.bg(glass_pill_bg()))
                    .active(|style| style.opacity(0.75))
                    .on_press(move || {
                        calc.update(|model| model.pick(index));
                    })
                    .child(
                        text(insert)
                            .text_size(px(13.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || theme().foreground),
                    )
                    .child(
                        text(hint)
                            .text_size(px(11.5))
                            .text_color(move || theme().muted_foreground),
                    )
                    .into_element()
            })
            .collect::<Vec<AnyElement>>()
    };
    pane_card()
        .child(pane_header(move || {
            if calc.get().pane() == Pane::Menu {
                "Menu".to_string()
            } else {
                "Trig".to_string()
            }
        }))
        .child(
            scroll().w_full().flex_1().child(
                view()
                    .flex_col()
                    .gap(px(2.0))
                    .p(px(8.0))
                    // `dynamic`: the list is remade when the pane changes between menu
                    // and trig, which a plain `children` would freeze.
                    .child(dynamic(rows)),
            ),
        )
        .child(pane_footer("Click a row to insert; Esc leaves"))
}

/// The path prompt: a file path being typed, which is how open and save reach a
/// file without the platform dialog a Rust-only window cannot show.
fn path_pane(
    calc: Signal<Calc>,
    command: crate::calc::DocumentCommand,
) -> impl IntoElement + use<> {
    let title = match command {
        crate::calc::DocumentCommand::Open => "Open Document",
        _ => "Save Document As",
    };
    pane_card()
        .child(pane_header(title))
        .child(
            view().flex_1().p(px(16.0)).child(
                view()
                    .w_full()
                    .px(px(14.0))
                    .py(px(10.0))
                    .rounded(px(12.0))
                    .bg(glass_pill_bg)
                    .border_1()
                    .border_color(glass_hairline)
                    .child(
                        text(move || {
                            let typed = calc.get().path_entry().to_string();
                            if typed.is_empty() {
                                "Type a file path...".to_string()
                            } else {
                                typed
                            }
                        })
                        .text_size(px(14.0))
                        .text_color(move || {
                            if calc.get().path_entry().is_empty() {
                                theme().muted_foreground
                            } else {
                                theme().foreground
                            }
                        }),
                    ),
            ),
        )
        .child(pane_footer("Enter to confirm; Esc to cancel"))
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
                    .cursor_pointer()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px(px(14.0))
                    .py(px(10.0))
                    .rounded(px(12.0))
                    .bg(glass_pill_bg)
                    .border_1()
                    .border_color(glass_hairline)
                    .hover(move |style| style.bg(glass_pill_hover()))
                    .active(|style| style.opacity(0.75))
                    .on_press(move || {
                        calc.update(|model| model.cycle(index));
                    })
                    .child(
                        text(name)
                            .text_size(px(13.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || theme().foreground),
                    )
                    .child(
                        view()
                            .px(px(10.0))
                            .py(px(3.5))
                            .rounded_full()
                            .bg(glass_active_tab_bg)
                            .border_1()
                            .border_color(glass_hairline)
                            .child(
                                text(value)
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(move || rgb(LIT_FACE)),
                            ),
                    )
                    .into_element()
            })
            .collect::<Vec<AnyElement>>()
    };
    pane_card()
        .child(pane_header("Document Settings"))
        .child(
            scroll().w_full().flex_1().child(
                view()
                    .flex_col()
                    .gap(px(8.0))
                    .p(px(12.0))
                    .child(dynamic(rows)),
            ),
        )
        .child(pane_footer("Press a row to cycle its value; Esc leaves"))
}

/// Grid, axes and the sampled curve.
///
/// Nothing here decides anything: which function and which window come from
/// [`Calc::graph`](crate::Calc::graph), and the sampling is `study-calc-graph`'s.
fn plot(calc: Signal<Calc>, plot_w: f32, plot_h: f32) -> Painter {
    let model = calc.get();
    let window = model.graph().window;
    let points = model.graph().points(model.settings(), 700);
    // The second function and the trace cursor: both are part of the page's state,
    // so the plot only ever draws what the model says.
    let second = model.graph().second_points(model.settings(), 700);
    let trace = model.graph().trace;
    let crossings = model.graph().crossings(model.settings());
    let selected = model.graph().crossing;

    let across = |x: f64| ((x - window.x_min) / window.width() * f64::from(plot_w)) as f32;
    let down = |y: f64| ((window.y_max - y) / window.height() * f64::from(plot_h)) as f32;

    let grid = rgb(0xe2e8f0);
    let axis = rgb(0x64748b);
    let ink = rgb(0x2563eb);
    let cursor = rgb(0xea580c);

    let mut painter = Painter::new()
        .fill_color(rgb(0xffffff))
        .fill_rect(0.0, 0.0, plot_w, plot_h)
        .stroke_color(grid)
        .line_width(1.0)
        .begin_path();
    // Ten columns and six rows, as the device's default grid.
    for step in 0..=10 {
        let x = plot_w * step as f32 / 10.0;
        painter = painter.move_to(x, 0.0).line_to(x, plot_h);
    }
    for step in 0..=6 {
        let y = plot_h * step as f32 / 6.0;
        painter = painter.move_to(0.0, y).line_to(plot_w, y);
    }
    painter = painter
        .stroke()
        .stroke_color(axis)
        .line_width(1.5)
        .begin_path();
    if window.x_min < 0.0 && window.x_max > 0.0 {
        let x = across(0.0);
        painter = painter.move_to(x, 0.0).line_to(x, plot_h);
    }
    if window.y_min < 0.0 && window.y_max > 0.0 {
        let y = down(0.0);
        painter = painter.move_to(0.0, y).line_to(plot_w, y);
    }
    // Axis numbers, on the grid lines that are not the origin: without them the
    // plot has no scale. Canvas text, which is what `Painter::fill_text` is for.
    painter = painter.fill_color(axis).font("10px Segoe UI");
    for step in 1..10 {
        let x = window.x_min + window.width() * step as f64 / 10.0;
        painter = painter.fill_text(
            &axis_label(x),
            plot_w * step as f32 / 10.0 + 3.0,
            plot_h - 4.0,
        );
    }
    for step in 1..6 {
        let y = window.y_max - window.height() * step as f64 / 6.0;
        painter = painter.fill_text(&axis_label(y), 4.0, plot_h * step as f32 / 6.0 + 10.0);
    }
    painter = painter.stroke_color(ink).line_width(2.2).begin_path();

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
        .line_width(1.5)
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
    // The crossings, so "1 of 2" has two things to point at: a ring on each, and
    // the selected one filled.
    if !second.is_empty() {
        for (index, x) in crossings.iter().enumerate() {
            let Some(first_y) = model
                .graph()
                .curve_for(model.settings())
                .and_then(|curve| curve.at(*x))
            else {
                continue;
            };
            let (px, py) = (across(*x), down(first_y));
            painter = painter
                .fill_color(if Some(index) == selected {
                    cursor
                } else {
                    rgb(0xffffff)
                })
                .stroke_color(cursor)
                .line_width(1.5)
                .begin_path()
                .arc(px, py, 4.5, 0.0, std::f32::consts::TAU)
                .fill()
                .stroke()
                .begin_path();
        }
    }
    // The trace cursor: a vertical line where it stands.
    if let Some(x) = trace {
        let at = across(x);
        painter = painter.move_to(at, 0.0).line_to(at, plot_h);
    }
    painter.stroke()
}

/// The Graphs app.
fn graph_pane(calc: Signal<Calc>, plot_size: Signal<(f32, f32)>) -> impl IntoElement + use<> {
    pane_card()
        .child(
            view()
                .w_full()
                .flex_1()
                .overflow_hidden()
                .on_layout(move |bounds: &Bounds<Points>| {
                    let w = bounds.size.width.0;
                    let h = bounds.size.height.0;
                    let (cur_w, cur_h) = plot_size.get();
                    if w > 10.0 && h > 10.0 && ((w - cur_w).abs() > 0.5 || (h - cur_h).abs() > 0.5)
                    {
                        plot_size.set((w, h));
                    }
                })
                .child(
                    canvas(move || {
                        let (w, h) = plot_size.get();
                        plot(calc, w, h)
                    })
                    .w_full()
                    .h_full(),
                ),
        )
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .px(px(12.0))
                .py(px(8.0))
                .border_t_1()
                .border_color(glass_hairline)
                .bg(glass_chrome_bg)
                .child(
                    view().flex_row().gap(px(5.0)).children(
                        [
                            ("Trace", Analysis::Trace),
                            ("Zero", Analysis::Zero),
                            ("Min", Analysis::Minimum),
                            ("Max", Analysis::Maximum),
                            ("dy/dx", Analysis::Slope),
                            ("Intersect", Analysis::Intersect),
                        ]
                        .into_iter()
                        .map(|(label, what)| {
                            view()
                                .focusable(false)
                                .cursor_pointer()
                                .px(px(10.0))
                                .py(px(4.5))
                                .rounded_full()
                                .bg(glass_pill_bg)
                                .border_1()
                                .border_color(glass_hairline)
                                .hover(move |style| style.bg(glass_pill_hover()))
                                .active(|style| style.opacity(0.75))
                                .on_press(move || {
                                    calc.update(|model| model.analyse(what));
                                })
                                .child(
                                    text(label)
                                        .text_size(px(11.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(move || theme().foreground),
                                )
                                .into_element()
                        }),
                    ),
                )
                .child(
                    text(move || calc.get().analysis().unwrap_or("").to_string())
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().primary),
                ),
        )
        .child(view().h(px(1.0)).bg(move || theme().border))
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .justify_between()
                .pr(px(14.0))
                .child(view().flex_1().child(entry_line(calc)))
                .child(
                    text(move || {
                        let model = calc.get();
                        match model.graph().curve.as_ref() {
                            Some(expression) => expression.to_string(),
                            None => "f1(x) =".to_string(),
                        }
                    })
                    .text_size(px(12.0))
                    .font_weight(FontWeight::MEDIUM)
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

/// The touchpad: a recessed graphite block with four directional arrows and a
/// circular centre click button.
fn touchpad(calc: Signal<Calc>) -> impl IntoElement + use<> {
    let arrow = |key: Key| {
        view()
            .focusable(false)
            .cursor_pointer()
            .w(px(28.0))
            .h(px(24.0))
            .items_center()
            .justify_center()
            .rounded(px(8.0))
            .hover(|style| style.bg(rgba(0xffffff1a)))
            .active(|style| style.opacity(0.6))
            .on_press(move || {
                calc.update(|model| {
                    model.press(key);
                });
                dispatch(calc);
            })
            .child(
                text(key.legend())
                    .text_size(px(12.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(move || rgb(0xcbd5e1)),
            )
    };
    let centre = view()
        .focusable(false)
        .cursor_pointer()
        .w(px(36.0))
        .h(px(36.0))
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(move || rgba(0x2c3444e6))
        .border_1()
        .border_color(move || rgba(0xffffff29))
        .hover(|style| style.bg(rgb(0x3a4458)))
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
        .h(px((LEGEND_H + CAP_H) * 3.0 + GAP * 2.0))
        .items_center()
        .justify_center()
        .gap(px(4.0))
        .rounded(px(20.0))
        .bg(move || rgba(0x1e2431d9))
        .border_1()
        .border_color(move || rgba(0xffffff1f))
        .child(arrow(TOUCHPAD[0]))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(12.0))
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
        .w(px(PAD_OUTER_W))
        .p(px(PAD_PADDING))
        .rounded(px(26.0))
        .border_1()
        .border_color(move || rgba(PAD_BORDER))
        .bg(move || rgba(PAD_BG))
        .backdrop_blur(px(22.0))
        .shadow_xl()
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
        .child(view().h(px(4.0)))
        .child(view().flex_col().gap(px(LETTER_GAP)).children(letters))
}

/// Under this width the keypad goes under the screen.
const NARROW: f32 = 780.0;

/// The app.
#[component]
pub fn App() -> impl IntoElement {
    let calc = signal(Calc::new());
    // The window's own width. It has to be measured on a view that is the *window's*
    // size: a content-sized view reports its children's width, which is the screen
    // and keypad added up and therefore always "wide" — that is why the first attempt
    // never switched.
    let width = signal(1180.0_f32);
    let plot_size = signal((640.0_f32, 440.0_f32));
    bind_keyboard(calc);

    app_window().id("study-calc").content(move || {
        view()
            .w_full()
            .h_full()
            .p(px(16.0))
            .bg_linear_to_br()
            .gradient_from(move || glass(rgb(0xeaf1fc), rgb(0x0b101b)))
            .gradient_via(move || glass(rgb(0xdfeaf9), rgb(0x111827)))
            .gradient_to(move || glass(rgb(0xf1edfb), rgb(0x161224)))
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
                            .h_full()
                            .flex_row()
                            .items_center()
                            .gap(px(16.0))
                            .child(screen(calc, plot_size))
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
                            .items_center()
                            .gap(px(12.0))
                            .child(view().w_full().h(px(500.0)).child(screen(calc, plot_size)))
                            .child(keypad(calc)),
                    )
                }),
            )
    })
}

#[cfg(test)]
mod tests {
    use super::radical_height;

    #[test]
    fn the_radical_grows_as_the_device_does() {
        // Measured on the handheld at 200% zoom, where one cap is 10 device pixels:
        // `√2` is 20 tall, `√(x²+2x−5)` 27 and `√(1/2)` 45. Our 14 px font has the
        // same 10 px cap, so those are the heights this should answer.
        let one = radical_height(14.0, 1);
        let lifted = radical_height(14.0, 2);
        let stacked = radical_height(14.0, 3);
        assert!((one - 19.5).abs() < 0.5, "{one}");
        assert!((lifted - 26.5).abs() < 0.5, "{lifted}");
        assert!((stacked - 44.5).abs() < 2.5, "{stacked}");
        // A sign never gets shorter as the radicand grows.
        assert!(one < lifted && lifted < stacked);
    }
}
