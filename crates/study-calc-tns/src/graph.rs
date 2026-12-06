//! The Graphs app's pane: the `TI.GeoGrapher` widget a page carries.
//!
//! Measured 2026-12-06 on `graphs1.tns` (an empty graph) and `graph-curve.tns`
//! (`f1(x)=x^2`) and `graph-window.tns` (the same, panned):
//!
//! - The widget is a serialised **scene**: an `axes_system` holding the window, two
//!   `axis` objects with their labels, a `grid`, and the axis-end labels as `number`
//!   + `text` pairs, plus a tail of editor widgets.
//! - A plotted function adds **three** objects at the end: an `expression` (the text,
//!   its parameter and its colour), a `graph` (the plot, `par` = the axes system and
//!   the expression), and a `label` (the `f1(x)=…` caption drawn on the graph).
//! - The window lives in `axes_system`'s `umin/umax/vmin/vmax`; each axis samples
//!   `1.6×` as far (`sm1`/`sm2`, confirmed by the panned save), and the four axis-end
//!   labels carry the window's edges as numbers and as printed text.
//!
//! The scene is copied from the measured widget and **patched**, not rebuilt: it is
//! two hundred derived values (tick metrics, grid style, camera) that only the
//! device's own layout code knows how to produce. [`SCENE`] is that measured text
//! with `{expr}` where the plotted function goes.

use crate::text;

/// The measured empty graph's widget text, verbatim from `graphs1.tns`.
///
/// It is 13 507 bytes of serialised scene; every value in it is the device's own.
const SCENE: &str = include_str!("../../../fixtures/oracle/tns/graph-widget.txt");

/// Where the device draws one curve's `fN(x)=…` caption, and the colour it gives the
/// curve. Copied from `graph-two.tns`, which has both curves.
struct Style {
    /// The `f1`/`f2` colour, as `acol`/`alco`/`atco` carry it.
    colour: &'static str,
    /// The caption's `t` and `dy`: the position along the curve it is anchored at.
    t: &'static str,
    dy: &'static str,
    /// The caption's box, as the device laid it out.
    x: &'static str,
    y: &'static str,
    w: &'static str,
    h: &'static str,
}

/// The two curves the device's own scene has a colour and a caption placement for.
const STYLES: [Style; 2] = [
    Style {
        colour: "65791",
        t: "2",
        dy: "\u{2212}0.5",
        x: "53.125",
        y: "55.2089622641509",
        w: "5.8364779874214",
        h: "2.9182389937107",
    },
    Style {
        colour: "16646144",
        t: "1.5707963267949",
        dy: "2.1132075471698",
        x: "52.4382741228718",
        y: "53.0221698113208",
        w: "7.6477987421384",
        h: "2.2138364779874",
    },
];

/// A Graphs pane: the window it was showing and the function it plotted.
#[derive(Clone, Debug, PartialEq)]
pub struct GraphPane {
    /// The visible rectangle: left, right, bottom, top, in graph units.
    pub window: [f64; 4],
    /// The plotted functions as typed (`x^2`), `f1` first.
    ///
    /// Two at most: the device's colour and caption placement are measured for `f1`
    /// and `f2`, and a third curve would need its own sample. See
    /// `docs/spec/tns-format.md`.
    pub curves: Vec<String>,
}

impl Default for GraphPane {
    /// The device's own starting window: `x` ±10, `y` ±20/3 — the aspect of a full
    /// pane. Our app rounds the height to 6.7; the difference is written, not hidden.
    fn default() -> Self {
        GraphPane {
            window: [-10.0, 10.0, -20.0 / 3.0, 20.0 / 3.0],
            curves: Vec::new(),
        }
    }
}

impl GraphPane {
    /// A pane showing `window` with `curves` plotted, `f1` first.
    ///
    /// More than two are refused rather than written without a colour or a caption
    /// placement: the device's are measured for two.
    #[must_use]
    pub fn new(window: [f64; 4], curves: Vec<String>) -> Self {
        GraphPane {
            window,
            curves: curves.into_iter().take(STYLES.len()).collect(),
        }
    }

    /// The same pane with `curve` as its only plotted function.
    #[must_use]
    pub fn with_curve(window: [f64; 4], curve: Option<String>) -> Self {
        GraphPane::new(window, curve.into_iter().collect())
    }
}

/// The `<wdgt>` text for a Graphs pane, ready to go into a page.
///
/// The measured scene, with the window written into it and the function's three
/// objects appended when there is one.
#[must_use]
pub(crate) fn widget(pane: &GraphPane) -> Vec<u8> {
    let [x_min, x_max, y_min, y_max] = pane.window;
    let mut text = SCENE.as_bytes().to_vec();
    // The scene's own defaults, rewritten. Each target is the exact measured element,
    // so a template that drifts fails the test below instead of silently not patching.
    for (target, tag, value) in [
        ("<gg:umin>\u{2212}10</gg:umin>", "umin", number(x_min)),
        ("<gg:umax>10</gg:umax>", "umax", number(x_max)),
        (
            "<gg:vmin>\u{2212}6.6666666666667</gg:vmin>",
            "vmin",
            number(y_min),
        ),
        ("<gg:vmax>6.6666666666667</gg:vmax>", "vmax", number(y_max)),
        // Each axis samples 1.6× its window: measured, not assumed (graph-window.tns).
        ("<gg:sm1>\u{2212}16</gg:sm1>", "sm1", number(x_min * 1.6)),
        ("<gg:sm2>16</gg:sm2>", "sm2", number(x_max * 1.6)),
        (
            "<gg:sm1>\u{2212}10.6666666666667</gg:sm1>",
            "sm1",
            number(y_min * 1.6),
        ),
        (
            "<gg:sm2>10.6666666666667</gg:sm2>",
            "sm2",
            number(y_max * 1.6),
        ),
        // The axis-end labels: the value behind the label, then the text it prints.
        ("<gg:num>10</gg:num>", "num", number(x_max)),
        ("<gg:num>\u{2212}10</gg:num>", "num", number(x_min)),
        ("<gg:num>6.6666666666667</gg:num>", "num", number(y_max)),
        (
            "<gg:num>\u{2212}6.6666666666667</gg:num>",
            "num",
            number(y_min),
        ),
        (
            "<gg:chrs>1 1 1 0 0 1 10\n</gg:chrs>",
            "chrs",
            characters(x_max),
        ),
        (
            "<gg:chrs>1 1 1 0 0 1 \u{2212}10\n</gg:chrs>",
            "chrs",
            characters(x_min),
        ),
        (
            "<gg:chrs>1 1 1 0 0 1 6.67\n</gg:chrs>",
            "chrs",
            characters(y_max),
        ),
        (
            "<gg:chrs>1 1 1 0 0 1 \u{2212}6.67\n</gg:chrs>",
            "chrs",
            characters(y_min),
        ),
    ] {
        let element = format!("<gg:{tag}>{value}</gg:{tag}>");
        text = replace_once(&text, target.as_bytes(), element.as_bytes());
    }
    // A custom window is not the device's `Zoom Standard`, which is what `aazm` 4 says.
    if pane.window != GraphPane::default().window {
        text = replace_once(&text, b"<gg:aazm>4</gg:aazm>", b"<gg:aazm>0</gg:aazm>");
    }
    if !pane.curves.is_empty() {
        let objects = plotted(&pane.curves);
        let at = find(&text, b"</gg:objs>").expect("the scene has an object list");
        text.splice(at..at, objects);
    }
    // Every text run goes into the card's token layer, which is how the device stores
    // them: `<gg:umin>\u{2212}10` is `80 22 12 31 30` on disk. Raw UTF-8 in a page makes
    // the software refuse the whole document — measured, twice.
    encode_runs(&text)
}

/// Encodes the text of every element, leaving the markup alone.
///
/// A `>` opens a run and the next `<` closes it: true for this scene, whose attributes
/// hold no `>` and whose text holds no `<` (it is XML-escaped where it would).
fn encode_runs(markup: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(markup.len());
    let mut at = 0;
    while at < markup.len() {
        out.push(markup[at]);
        if markup[at] == b'>' {
            let start = at + 1;
            let end = find(&markup[start..], b"<").map_or(markup.len(), |offset| start + offset);
            let run = String::from_utf8_lossy(&markup[start..end]);
            out.extend_from_slice(&text::encode(&run));
            at = end;
        } else {
            at += 1;
        }
    }
    out
}

/// The three objects each plotted function adds, in the device's order: the
/// definition, the plot, and the caption. Ids continue from the scene's last (`22`)
/// three at a time, as the device numbers them.
///
/// The expressions go in **as text**: [`encode_runs`] puts every text run through the
/// token encoder afterwards, once.
fn plotted(curves: &[String]) -> Vec<u8> {
    let mut out = Vec::with_capacity(1024 * curves.len());
    for (index, curve) in curves.iter().take(STYLES.len()).enumerate() {
        let style = &STYLES[index];
        let id = 22 + 3 * index;
        let name = format!("f{}", index + 1);
        let colour = style.colour;
        out.extend_from_slice(
            format!(
                "<gg:expression><gg:id>{id}</gg:id><gg:r_expr></gg:r_expr><gg:expr>{curve}</gg:expr><gg:prms>x</gg:prms><gg:xtpe>1</gg:xtpe><gg:acol>{colour}</gg:acol><gg:relv>{curve}</gg:relv><gg:lbl>{name}</gg:lbl><gg:stat>8208</gg:stat><gg:gpid>0</gg:gpid><gg:pin>0</gg:pin><gg:lhf></gg:lhf><gg:dlc></gg:dlc><gg:dfc></gg:dfc><gg:dbc></gg:dbc></gg:expression>"
            )
            .as_bytes(),
        );
        out.extend_from_slice(
            format!(
                "<gg:graph><gg:id>{}</gg:id><gg:par>1 {id} </gg:par><gg:graph_e><gg:step>0.7692307692308</gg:step><gg:nmpt>25</gg:nmpt></gg:graph_e><gg:expr>{curve}</gg:expr><gg:pref>{name}(x)</gg:pref><gg:type>0</gg:type><gg:alco>{colour}</gg:alco><gg:afco>0</gg:afco><gg:apst>0</gg:apst><gg:apth>0</gg:apth><gg:asho>1</gg:asho><gg:alas>2</gg:alas><gg:adsc>0</gg:adsc><gg:alps>0</gg:alps><gg:lbl></gg:lbl><gg:stat>0</gg:stat><gg:gpid>0</gg:gpid><gg:pin>0</gg:pin><gg:lhf></gg:lhf><gg:dlc></gg:dlc><gg:dfc></gg:dfc><gg:dbc></gg:dbc></gg:graph>",
                id + 1
            )
            .as_bytes(),
        );
        out.extend_from_slice(
            format!(
                "<gg:label><gg:id>{}</gg:id><gg:par>{} </gg:par><gg:lbl_g><gg:t>{}</gg:t><gg:dx>0</gg:dx><gg:dy>{}</gg:dy><gg:pset>0</gg:pset><gg:eqnm>0</gg:eqnm></gg:lbl_g><gg:chrs>1 1 3 0 0 0 {name}(x)={curve}\n</gg:chrs><gg:deta>1</gg:deta><gg:atta>1</gg:atta><gg:x>{}</gg:x><gg:y>{}</gg:y><gg:w>{}</gg:w><gg:h>{}</gg:h><gg:atco>{colour}</gg:atco><gg:afon>0</gg:afon><gg:asho>1</gg:asho><gg:ldis>0</gg:ldis><gg:tgtr>0</gg:tgtr><gg:tgtb>0</gg:tgtb><gg:tgfr>0</gg:tgfr><gg:tgfb>0</gg:tgfb><gg:lbl></gg:lbl><gg:stat>0</gg:stat><gg:gpid>0</gg:gpid><gg:pin>0</gg:pin><gg:lhf></gg:lhf><gg:dlc></gg:dlc><gg:dfc></gg:dfc><gg:dbc></gg:dbc></gg:label>",
                id + 2,
                id + 1,
                style.t,
                style.dy,
                style.x,
                style.y,
                style.w,
                style.h
            )
            .as_bytes(),
        );
    }
    out
}

/// A number as the device writes it: thirteen decimals with trailing zeros dropped,
/// and its own minus. Measured on `graph-window.tns`, where every value it wrote —
/// `6.6666666666667`, `\u{2212}13.7106918238994`, `4.5283018867925`, `10` — is that form.
fn number(value: f64) -> String {
    let text = format!("{value:.13}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    let trimmed = if trimmed.is_empty() || trimmed == "-" {
        "0"
    } else {
        trimmed
    };
    trimmed.replace('-', "\u{2212}")
}

/// A number as an axis-end label prints it: two decimals, trailing zeros dropped.
fn printed(value: f64) -> String {
    let rounded = format!("{value:.2}");
    let trimmed = rounded.trim_end_matches('0').trim_end_matches('.');
    trimmed.replace('-', "\u{2212}")
}

/// The axis-end label's full `chrs` content: its character run, then the text.
fn characters(value: f64) -> String {
    format!("1 1 1 0 0 1 {}\n", printed(value))
}

/// Where `needle` starts in `haystack`.
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Replaces the first `from` with `to`, panicking when it is not there: a patch that
/// no longer matches the template would leave a default in the file, which is worse
/// than a test failure.
fn replace_once(bytes: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let at = find(bytes, from)
        .unwrap_or_else(|| panic!("the scene has no {:?}", String::from_utf8_lossy(from)));
    let mut out = Vec::with_capacity(bytes.len() + to.len());
    out.extend_from_slice(&bytes[..at]);
    out.extend_from_slice(to);
    out.extend_from_slice(&bytes[at + from.len()..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The widget with its text runs decoded, for assertions about what it says.
    fn plain(markup: &[u8]) -> String {
        let mut out = Vec::with_capacity(markup.len());
        let mut at = 0;
        while at < markup.len() {
            out.push(markup[at]);
            if markup[at] == b'>' {
                let start = at + 1;
                let end =
                    find(&markup[start..], b"<").map_or(markup.len(), |offset| start + offset);
                out.extend_from_slice(&text::decode(&markup[start..end]).expect("decodes"));
                at = end;
            } else {
                at += 1;
            }
        }
        String::from_utf8(out).expect("text")
    }

    /// The template is the measured widget: pinned so a regenerated sample cannot
    /// silently change what a page writes.
    #[test]
    fn the_scene_is_the_measured_widget() {
        assert_eq!(SCENE.len(), 13_549, "bytes");
        assert!(SCENE.starts_with("<wdgt xmlns:gg=\"urn:TI.GeoGrapher\""));
        assert!(SCENE.ends_with("</wdgt>"));
        // Every patch target is in the template, so `widget` cannot leave a default
        // behind — the panic in `replace_once` is the check, and this is its reason.
        for target in [
            "<gg:umin>\u{2212}10</gg:umin>",
            "<gg:umax>10</gg:umax>",
            "<gg:vmax>6.6666666666667</gg:vmax>",
            "<gg:sm1>\u{2212}10.6666666666667</gg:sm1>",
            "<gg:aazm>4</gg:aazm>",
            "</gg:objs>",
        ] {
            assert_eq!(
                SCENE.matches(target).count(),
                1,
                "{target} is not unique in the scene"
            );
        }
    }

    /// The window goes in where the device keeps it, and each axis samples 1.6× as far.
    #[test]
    fn the_window_is_written_where_the_device_keeps_it() {
        let window = [
            -13.7106918238994,
            6.2893081761006,
            -8.8050314465409,
            4.5283018867925,
        ];
        let shown = plain(&widget(&GraphPane::with_curve(window, None)));
        let [x_min, x_max, y_min, y_max] = window;
        for (tag, value) in [
            ("umin", number(x_min)),
            ("umax", number(x_max)),
            ("vmin", number(y_min)),
            ("vmax", number(y_max)),
            ("sm1", number(x_min * 1.6)),
            ("sm2", number(x_max * 1.6)),
        ] {
            assert!(
                shown.contains(&format!("<gg:{tag}>{value}</gg:{tag}>")),
                "{tag} is not {value}: {shown}"
            );
        }
        assert!(
            shown.contains(&format!("<gg:sm1>{}</gg:sm1>", number(y_min * 1.6))),
            "the y axis samples 1.6x too"
        );
        assert!(
            shown.contains("<gg:aazm>0</gg:aazm>"),
            "a custom window is not Zoom Standard"
        );
        // The axis-end labels print the window's edges, as the device prints them.
        for (value, printed) in [(x_max, "6.29"), (x_min, "\u{2212}13.71")] {
            let _ = value;
            assert!(
                shown.contains(&format!("<gg:chrs>1 1 1 0 0 1 {printed}\n</gg:chrs>")),
                "{printed} is not printed: {shown}"
            );
        }
    }

    /// A pane at the device's own window is the measured scene, but for its text runs,
    /// which are stored in the card's token layer as the device stores them
    /// (`\u{2212}10` is `80 22 12 31 30` on disk).
    #[test]
    fn the_default_window_is_the_measured_scene() {
        let drawn = widget(&GraphPane::default());
        assert_eq!(
            &drawn[..100],
            &SCENE.as_bytes()[..100],
            "the markup is verbatim"
        );
        assert_eq!(plain(&drawn), SCENE, "and decoding the runs gives it back");
        // The minus sign is the device's own escape, never raw UTF-8.
        assert!(drawn.windows(3).any(|window| window == [0x80, 0x22, 0x12]));
        assert!(!drawn.windows(2).any(|window| window == [0xE2, 0x88]));
    }

    /// A plotted function adds its three objects, in the device's order and with the
    /// expression in the same token layer.
    #[test]
    fn a_curve_adds_the_devices_three_objects() {
        let drawn = widget(&GraphPane::with_curve(
            GraphPane::default().window,
            Some("x^2".to_string()),
        ));
        let shown = plain(&drawn);
        let objects = shown.find("<gg:expression>").expect("an expression");
        let plot = objects + shown[objects..].find("<gg:graph>").expect("a graph");
        let caption = plot + shown[plot..].find("<gg:label>").expect("a caption");
        assert!(
            objects < plot && plot < caption,
            "{objects} {plot} {caption}"
        );
        assert!(shown.contains("<gg:expr>x^2</gg:expr>"));
        assert!(shown.contains("<gg:relv>x^2</gg:relv>"));
        assert!(shown.contains("<gg:par>1 22 </gg:par>"));
        assert!(shown.contains("<gg:chrs>1 1 3 0 0 0 f1(x)=x^2\n</gg:chrs>"));
        // The objects are inside the object list, before its close.
        assert!(caption < shown.find("</gg:objs>").unwrap());
        // A glyph in the expression goes through the encoder like any other value.
        let surd = widget(&GraphPane::with_curve(
            GraphPane::default().window,
            Some("\u{221A}2".to_string()),
        ));
        assert!(surd.windows(3).any(|window| window == [0x80, 0x22, 0x1A]));
        assert_eq!(plain(&surd).matches("f1(x)=\u{221A}2").count(), 1);
    }

    /// Two curves are two trios, with the device's own ids, colours and captions —
    /// measured on `graph-two.tns`.
    #[test]
    fn two_curves_are_two_trios() {
        let drawn = widget(&GraphPane::new(
            GraphPane::default().window,
            vec!["x^2".to_string(), "sin(x)".to_string()],
        ));
        let shown = plain(&drawn);
        for (id, name, expr, colour) in [
            (22u32, "f1", "x^2", "65791"),
            (25, "f2", "sin(x)", "16646144"),
        ] {
            assert!(
                shown.contains(&format!(
                    "<gg:id>{id}</gg:id><gg:r_expr></gg:r_expr><gg:expr>{expr}</gg:expr>"
                )),
                "{name}: {shown}"
            );
            assert!(shown.contains(&format!("<gg:acol>{colour}</gg:acol>")));
            assert!(shown.contains(&format!("<gg:lbl>{name}</gg:lbl>")));
            assert!(shown.contains(&format!("<gg:par>1 {id} </gg:par>")));
            assert!(shown.contains(&format!("<gg:pref>{name}(x)</gg:pref>")));
            assert!(shown.contains(&format!(
                "<gg:chrs>1 1 3 0 0 0 {name}(x)={expr}\n</gg:chrs>"
            )));
        }
        // A third curve is refused rather than written without a colour or a caption.
        let three = GraphPane::new(
            GraphPane::default().window,
            vec!["x".to_string(), "x^2".to_string(), "x^3".to_string()],
        );
        assert_eq!(three.curves.len(), 2);
        assert_eq!(plain(&widget(&three)).matches("<gg:expression>").count(), 2);
    }

    /// The axis-label formatter is the device's: two decimals, no trailing zeros.
    #[test]
    fn an_axis_label_prints_the_way_the_device_does() {
        for (value, printed) in [
            (10.0, "10"),
            (-10.0, "\u{2212}10"),
            (20.0 / 3.0, "6.67"),
            (-20.0 / 3.0, "\u{2212}6.67"),
            (6.2893081761006, "6.29"),
            (-13.7106918238994, "\u{2212}13.71"),
            (4.5283018867925, "4.53"),
            (-8.8050314465409, "\u{2212}8.81"),
            (0.0, "0"),
        ] {
            assert_eq!(printed_of(value), printed, "{value}");
        }
    }

    /// `printed` is the axis label's number; spelled out here so the name in the test
    /// reads as the device's output rather than the module's function.
    fn printed_of(value: f64) -> String {
        super::printed(value)
    }
}
