//! A problem page: the `ProblemN.xml` entry a document carries.
//!
//! A page is kept in **one of two states**, and the distinction is the whole point
//! of this module:
//!
//! - **Authored** ([`Page::authored`], [`Page::with_rows`], [`Page::with_panes`]) — the
//!   wrapper the software's own file has (`prob`, `sym`, `card`, `isDummyCard`, `flag`,
//!   one `wdgt` per pane) plus the rows we write. A new document starts with one of
//!   these.
//! - **Preserved** ([`Page::preserved`]) — the page's **stored bytes**, exactly as
//!   they came out of the file. Saving re-deflates and re-encrypts those bytes
//!   untouched, so a document that was opened keeps every entry it had.
//!
//! **Writing rows works because the device trusts them (measured 2026-12-05).** Two
//! probes on the trial: a row whose entry text was rewritten (`8^(1/3)` →
//! `9^(1/3)`) still showed its stored `2`, and a row whose stored value was rewritten
//! (`2` → `3`) still showed its own entry — so the software renders `sp:entr` and
//! `sp:disp` as stored and never re-evaluates on open. A page we build with one row
//! (`1+2` → `3`) opened and showed it.
//!
//! What a row's text is stored as: [`crate::text`]. Measured 2026-12-05, the card
//! holds **no binary value payloads** — `sp:auth`, `sp:entr`, `sp:exct`, `sp:disp` and
//! `sp:full` all carry text in the `TIXC` token layer, which this crate now reads and
//! writes. So a row may carry a surd, a boolean, a matrix or an approximate float,
//! and [`Page::read_rows`] reads a saved page's rows back the same way.
//!
//! The **page layout** is the `card` element, not the tree (measured 2026-12-06 on all
//! eight of the device's layouts): `clay` names the arrangement and `h1 h2 w1 w2` give
//! the cell sizes, and every pane is one `<wdgt>` sibling — the Calculator is
//! `TI.Scratchpad`, an empty pane is `TI.Placeholder`, and the Graphs app is
//! `TI.GeoGrapher` with its own `gg:*` state, which this crate does not model. So a
//! page of one to four panes is built from text here (see [`LAYOUTS`]); the tree inside
//! `sp:auth` is the Calculator's own format record and is reproduced from the measured
//! sample.

use crate::graph::GraphPane;
use crate::tixc::BANNER;

/// The page up to the first widget: the measured `prob`/`card` head, with the layout
/// attributes filled in from [`LAYOUTS`].
const PAGE_HEAD: &str = "<prob xmlns=\"urn:TI.Problem\" ver=\"1.0\" pbname=\"\"><sym></sym>";

/// The Calculator widget's opening: the measured attributes and flags, then its own
/// format tree, which is a constant in the sample and is reproduced here.
const SCRATCHPAD: &str = "<wdgt xmlns:sp=\"urn:TI.Scratchpad\" type=\"TI.Scratchpad\" ver=\"1.0\"><sp:mFlags>1024</sp:mFlags><sp:value>0</sp:value><sp:auth>";

/// The Calculator's tree inside `sp:auth`, as text (it is XML once its entities are
/// undone). Measured: the same in every save of a one-pane Calculator page; the two
/// attributes a save moved are format state for the entry that had the focus, and this
/// crate writes the initial one.
const TREE: &str = "<r2dtotree version=\"1\"><formatManager tableSize=\"2\" capacity=\"10\"><formatEntry entryIndex=\"0\" entryID=\"0\" entryRefCnt=\"3\" tc=\"0\" fc=\"268435199\" fs=\"11\" fst=\"0\" cc=\"0\" fest=\"0\" feun=\"0\" fesub=\"0\" fesup=\"0\" fn0=\"TI-Nspire\"></formatEntry><formatEntry entryIndex=\"1\" entryID=\"1\" entryRefCnt=\"0\" tc=\"0\" fc=\"268435199\" fs=\"11\" fst=\"2\" cc=\"0\" fest=\"0\" feun=\"0\" fesub=\"0\" fesup=\"0\" fn0=\"TI-Nspire\"></formatEntry></formatManager><node name=\"0el\" id0=\"0\"><leaf name=\"0text\" np=\"1\" id0=\"0\" pp0=\"0\"><cursor index=\"0\"/></leaf></node></r2dtotree>";

/// The device's eight page layouts, measured on `layout{1..8}.tns` (2026-12-06).
///
/// Each row is `clay, h1, h2, w1, w2` for 1, 2, 2, 3, 3, 3, 3 and 4 panes — the sizes
/// are in ten-thousandths of the page, and the arrangement is what `clay` names. A
/// pane is one `<wdgt>` in the order the cells are numbered.
///
/// The four entries this crate writes are `clay` 0 (one), 1 (two across), 3 (one above
/// two below) and 7 (2×2). The device has no three-across layout, so a three-pane page
/// is written as `clay` 3 and says so in `docs/spec/tns-format.md`.
const LAYOUTS: [(&str, &str, &str, &str, &str); 4] = [
    ("0", "10000", "10000", "10000", "10000"),
    ("1", "10000", "10000", "5000", "5000"),
    ("3", "5000", "5000", "10000", "5000"),
    ("7", "5000", "5000", "5000", "5000"),
];

/// One entry row: what was typed, and what the device shows for it.
///
/// Both fields are the device's *printed* text, so they may hold any glyph a
/// result can print — `√2`, `π`, `−3.`, `[[2,4][3,4]]`, `true`. See
/// [`crate::text`] for how that text is stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryRow {
    /// The entry line's text, as typed.
    pub input: String,
    /// The answer as the device prints it, or the quoted error message.
    pub output: String,
    /// Whether the answer is an error.
    ///
    /// Measured 2026-12-05: the device marks an error row by **omitting `sp:full`** —
    /// its eight error rows in `session1.tns` are exactly the eight without one. So
    /// the field is not cosmetic: it is the device's own signal that `output` is a
    /// message rather than a value, and it is what a read-back can recover.
    pub failed: bool,
}

/// The app one pane shows.
///
/// The two apps the device has a measured widget for. Any other app's state is not
/// modelled, so a page cannot be written with it — see `docs/spec/tns-format.md`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneApp {
    /// The Calculator: the rows, inside a `TI.Scratchpad` widget.
    Calculator,
    /// Graphs: one window and one plotted function, inside a `TI.GeoGrapher` widget.
    Graphs,
}

/// What each pane shows on a page split to one, two, three and four cells — the same
/// starting pair our app's own `Layout` uses.
const DEFAULT_APPS: [PaneApp; 4] = [
    PaneApp::Calculator,
    PaneApp::Graphs,
    PaneApp::Calculator,
    PaneApp::Graphs,
];

/// A page we wrote: what each pane shows, the rows, and the graph.
///
/// One Calculator pane for a new document; [`Page::with_panes`] for a split page. The
/// page's shape is the measured `card` layout for the pane count, and each pane is one
/// `<wdgt>` in cell order.
#[derive(Clone, Debug, PartialEq)]
pub struct AuthoredPage {
    /// The app each pane shows, in cell order: one to four, clamped by
    /// [`Page::with_panes`].
    pub apps: Vec<PaneApp>,
    /// The Calculator pane's rows. Written into the **first** Calculator pane, so a
    /// read-back sees them once even on a page with two Calcululators.
    pub rows: Vec<EntryRow>,
    /// The Graphs pane's window and curve, for whichever pane shows Graphs.
    pub graph: GraphPane,
}

impl Default for AuthoredPage {
    fn default() -> Self {
        AuthoredPage {
            apps: vec![PaneApp::Calculator],
            rows: Vec::new(),
            graph: GraphPane::default(),
        }
    }
}

/// A problem page, authored or preserved.
///
/// `PartialEq` only: a page we authored carries a window, and `f64` is not `Eq`.
#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    /// A page we wrote: the software's wrapper, its panes and the rows we were given.
    Authored(AuthoredPage),
    /// A page read from a file, kept as the **stored** bytes it had.
    ///
    /// "Stored" means after `TIXC` abbreviation and before deflate: what
    /// [`crate::document::build_payload`] would have produced from the text. Writing
    /// it re-deflates these bytes rather than re-encoding text, because re-encoding
    /// the card's token bytes is not the device's own encoding.
    Preserved(Vec<u8>),
}

impl Default for Page {
    fn default() -> Self {
        Page::authored()
    }
}

impl Page {
    /// A page with no rows, for a new document.
    #[must_use]
    pub fn authored() -> Self {
        Page::Authored(AuthoredPage::default())
    }

    /// A one-pane page carrying these rows.
    #[must_use]
    pub fn with_rows(rows: Vec<EntryRow>) -> Self {
        Page::with_panes(1, rows)
    }

    /// A page of `panes` panes carrying these rows, with the starting app pair.
    ///
    /// The count is clamped to one to four, the layouts the device has a sample of.
    #[must_use]
    pub fn with_panes(panes: u8, rows: Vec<EntryRow>) -> Self {
        let panes = panes.clamp(1, 4) as usize;
        Page::with_page(DEFAULT_APPS[..panes].to_vec(), rows, GraphPane::default())
    }

    /// A page with an app per pane, these rows, and this graph.
    ///
    /// The app list is clamped to one to four entries; an empty one becomes a single
    /// Calculator.
    #[must_use]
    pub fn with_page(apps: Vec<PaneApp>, rows: Vec<EntryRow>, graph: GraphPane) -> Self {
        let mut apps = apps;
        if apps.is_empty() {
            apps.push(PaneApp::Calculator);
        }
        apps.truncate(4);
        Page::Authored(AuthoredPage { apps, rows, graph })
    }

    /// A page that keeps the stored bytes it was read with.
    #[must_use]
    pub fn preserved(stored: Vec<u8>) -> Self {
        Page::Preserved(stored)
    }

    /// The stored bytes to write for this page.
    ///
    /// An authored page is encoded here — the one place text becomes `TIXC`, and the
    /// row values were already put in the card's token layer by [`write_text`].
    #[must_use]
    pub fn stored(&self) -> Vec<u8> {
        match self {
            Page::Authored(page) => write_page(page),
            Page::Preserved(stored) => stored.clone(),
        }
    }

    /// Whether this is a page we wrote, rather than one read from a file.
    ///
    /// Deliberately *not* `is_empty`: a preserved page answers its rows through
    /// [`Page::read_rows`], but the answer is parsed rather than stored, and a page
    /// with rows that do not decode would look empty. This answers where the page came
    /// from, which is what decides how it is written.
    #[must_use]
    pub fn is_authored(&self) -> bool {
        matches!(self, Page::Authored(_))
    }

    /// The rows this page carries, decoded from the page itself.
    ///
    /// A page we authored carries its rows already; a page read from a file is
    /// **parsed** — its token payloads decoded to text and its XML entities undone —
    /// so opening a document can show the history it was saved with.
    ///
    /// The second half of the answer is how many rows the page **has**. The two differ
    /// when a row's payload does not decode: that row is left out of the first list
    /// rather than turned into a wrong one, and the count is what lets a caller notice
    /// that re-writing the page would drop it.
    #[must_use]
    pub fn read_rows(&self) -> (Vec<EntryRow>, usize) {
        match self {
            Page::Authored(page) => (page.rows.clone(), page.rows.len()),
            Page::Preserved(stored) => {
                let (text, _) = crate::tixc::expand(stored);
                rows_of(&text)
            }
        }
    }
}

/// Appends one `<sp:erow>`, the shape the device writes: the entry, its exact form,
/// the result element with the value it shows, and the context the row was entered
/// in.
///
/// The `ctxt` attributes are the sample's (`ang="1" cplx="1" comp="1"`), not the
/// document's live settings — measured, and enough for the software to render the
/// row. `exct` is written as the entry's text, which is what the sample does for
/// every row whose value is text.
fn write_row(out: &mut Vec<u8>, row: &EntryRow) {
    out.extend_from_slice(b"<sp:erow><sp:entr>");
    write_text(out, &row.input);
    out.extend_from_slice(b"</sp:entr><sp:exct>");
    write_text(out, &row.input);
    out.extend_from_slice(b"</sp:exct><sp:rslt><sp:warn2>{}</sp:warn2><sp:disp>");
    write_text(out, &row.output);
    out.extend_from_slice(b"</sp:disp>");
    // Measured: an error row has no `sp:full`, and that absence is how a read-back
    // knows the answer is a message. A value row carries one.
    if !row.failed {
        out.extend_from_slice(b"<sp:full>");
        write_text(out, &row.output);
        out.extend_from_slice(b"</sp:full>");
    }
    out.extend_from_slice(b"</sp:rslt><sp:ctxt ang=\"1\" cplx=\"1\" comp=\"1\"/></sp:erow>");
}

/// The page's text, built from the measured pieces: the `prob` head, the `card` layout,
/// one `<wdgt>` per pane, and the rows inside the Calculator's.
///
/// Every value is text this module wrote, so it goes through [`write_text`] — which is
/// what puts the `sp:auth` tree back into the device's token layer.
fn write_page(page: &AuthoredPage) -> Vec<u8> {
    let panes = page.apps.len().clamp(1, 4);
    let (clay, h1, h2, w1, w2) = LAYOUTS[panes - 1];
    let mut text = Vec::with_capacity(320 + page.rows.len() * 160 + panes * 96);
    text.extend_from_slice(BANNER);
    text.extend_from_slice(PAGE_HEAD.as_bytes());
    text.extend_from_slice(
        format!(
            "<card clay=\"{clay}\" h1=\"{h1}\" h2=\"{h2}\" w1=\"{w1}\" w2=\"{w2}\">\
             <isDummyCard>0</isDummyCard><flag>0</flag>"
        )
        .as_bytes(),
    );
    // One widget per pane, in cell order, which is what every measured page has.
    let mut rows_written = false;
    for app in &page.apps[..panes] {
        match app {
            PaneApp::Calculator => {
                text.extend_from_slice(SCRATCHPAD.as_bytes());
                write_text(&mut text, TREE);
                text.extend_from_slice(b"</sp:auth>");
                if !rows_written {
                    for row in &page.rows {
                        write_row(&mut text, row);
                    }
                    rows_written = true;
                }
                text.extend_from_slice(b"</wdgt>");
            }
            PaneApp::Graphs => text.extend_from_slice(&crate::graph::widget(&page.graph)),
        }
    }
    text.extend_from_slice(b"</card></prob>");
    crate::tixc::compress(&text)
}

/// The rows in an expanded page, in order, and how many the page has.
///
/// The element payloads are the device's token bytes, copied verbatim by
/// [`crate::tixc::expand`], so each one is decoded with [`crate::text`] and its XML
/// entities undone. A row missing its entry or its value is counted but not returned.
fn rows_of(text: &[u8]) -> (Vec<EntryRow>, usize) {
    let mut rows = Vec::new();
    let mut count = 0;
    let mut at = 0;
    while let Some(offset) = find(&text[at..], b"<sp:erow>") {
        let start = at + offset + b"<sp:erow>".len();
        let Some(length) = find(&text[start..], b"</sp:erow>") else {
            break;
        };
        let row = &text[start..start + length];
        count += 1;
        let input = field(row, "sp:entr");
        let output = field(row, "sp:disp");
        if let (Some(input), Some(output)) = (input, output) {
            rows.push(EntryRow {
                input,
                output,
                failed: find(row, b"<sp:full>").is_none(),
            });
        }
        at = start + length + b"</sp:erow>".len();
    }
    (rows, count)
}

/// The text of one payload element in a row, decoded and unescaped.
fn field(row: &[u8], name: &str) -> Option<String> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let start = find(row, open.as_bytes())? + open.len();
    let length = find(&row[start..], close.as_bytes())?;
    let text = crate::text::decode(&row[start..start + length]).ok()?;
    Some(unescape_xml(&String::from_utf8_lossy(&text)))
}

/// Where `needle` starts in `haystack`.
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Undoes the five XML entities and the numeric references [`escape_xml`] and
/// [`crate::text::encode`] write, in one left-to-right pass so `&amp;lt;` comes back
/// as `&lt;` and not as `<`.
///
/// An entity this crate never writes is left as written: guessing at it would put
/// text on screen the file does not contain.
fn unescape_xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(offset) = rest.find('&') {
        out.push_str(&rest[..offset]);
        rest = &rest[offset..];
        let entity = ["&amp;", "&lt;", "&gt;", "&quot;", "&apos;"]
            .iter()
            .find(|entity| rest.starts_with(**entity));
        if let Some(entity) = entity {
            out.push(match *entity {
                "&amp;" => '&',
                "&lt;" => '<',
                "&gt;" => '>',
                "&quot;" => '"',
                _ => '\'',
            });
            rest = &rest[entity.len()..];
            continue;
        }
        // `&#N;` — the numeric form a control character is written as.
        let digits = rest[1..].split_once(';').filter(|(digits, _)| {
            !digits.is_empty() && digits.chars().all(|digit| digit.is_ascii_digit())
        });
        if let Some((digits, after)) = digits {
            if let Some(glyph) = digits.parse::<u32>().ok().and_then(char::from_u32) {
                out.push(glyph);
                rest = after;
                continue;
            }
        }
        out.push('&');
        rest = &rest[1..];
    }
    out.push_str(rest);
    out
}

/// Writes a row's text as the device stores it: the characters XML owns as entities,
/// then the `TIXC` text-token escapes for everything the markup cannot hold.
///
/// Measured 2026-12-05: a card payload is **text**, not a binary value. The device
/// stores `true` as `a2 8e 1a` and `√2` as `80 22 1a 32`, and [`crate::text`] is
/// that layer in both directions — so a row may carry a boolean, a surd, a matrix or
/// an approximate float, and its bytes stay ASCII or the device's own escapes.
/// Writing raw UTF-8 instead (the earlier attempt) makes the software refuse the
/// whole document.
fn write_text(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(&crate::text::encode(&escape_xml(text)));
}

/// The characters XML cannot hold raw, as text — everything else, including every
/// glyph above ASCII, is left for the token encoder.
fn escape_xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for glyph in text.chars() {
        match glyph {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = include_bytes!("../../../fixtures/oracle/tns/session1.tns");

    /// The stored bytes of the reference page, and its expanded text.
    fn measured() -> (Vec<u8>, Vec<u8>) {
        let tns = crate::read(SAMPLE).expect("reads");
        let payload = tns.entries[1].bytes(SAMPLE);
        let header = crate::decrypt_header(payload).expect("header");
        let plain = crate::decrypt_body(payload, &header).expect("body");
        let stored = crate::document::inflate(&plain).expect("inflates");
        let text = crate::expand_tixc(&stored).0;
        (stored, text)
    }

    /// The page's text, expanded and with every attribute value decoded.
    fn page_text(bytes: &[u8]) -> Vec<u8> {
        let tns = crate::read(bytes).expect("reads");
        let payload = tns.entries[1].bytes(bytes);
        let header = crate::decrypt_header(payload).expect("header");
        let plain = crate::decrypt_body(payload, &header).expect("body");
        let stored = crate::document::inflate(&plain).expect("inflates");
        crate::expand_tixc(&stored).0
    }

    /// The `card` element's decoded attribute values, as `clay|h1|h2|w1|w2`, of a
    /// page's expanded text.
    fn card_of_text(text: &[u8]) -> String {
        let start = find(text, b"<card ").expect("a card") + b"<card ".len();
        let end = start + find(&text[start..], b">").expect("the card ends");
        let tag = &text[start..end];
        let mut values = Vec::new();
        let mut rest = tag;
        while let Some(open) = find(rest, b"\"") {
            let value = &rest[open + 1..];
            let Some(length) = find(value, b"\"") else {
                break;
            };
            values.push(crate::text::decode(&value[..length]).expect("decodes"));
            rest = &value[length + 1..];
        }
        let values: Vec<String> = values
            .into_iter()
            .map(|value| String::from_utf8_lossy(&value).to_string())
            .collect();
        values.join("|")
    }

    /// The same, for a whole `.tns` fixture.
    fn card_of(bytes: &[u8]) -> String {
        card_of_text(&page_text(bytes))
    }

    /// The layout table is the device's own, measured on eight saves: one fixture per
    /// layout, named for it. A typo in [`LAYOUTS`] fails here.
    #[test]
    fn the_measured_layouts_are_the_devices() {
        let one = card_of(SAMPLE);
        assert_eq!(one, "0|10000|10000|10000|10000");
        for (index, (clay, h1, h2, w1, w2)) in [
            ("1", "10000", "10000", "5000", "5000"),
            ("2", "5000", "5000", "10000", "10000"),
            ("3", "5000", "5000", "10000", "5000"),
            ("4", "5000", "5000", "5000", "10000"),
            ("5", "5000", "10000", "5000", "5000"),
            ("6", "10000", "5000", "5000", "5000"),
            ("7", "5000", "5000", "5000", "5000"),
        ]
        .iter()
        .enumerate()
        {
            let bytes = match index {
                0 => include_bytes!("../../../fixtures/oracle/tns/panes2.tns").as_slice(),
                1 => include_bytes!("../../../fixtures/oracle/tns/layout3.tns").as_slice(),
                2 => include_bytes!("../../../fixtures/oracle/tns/layout4.tns").as_slice(),
                3 => include_bytes!("../../../fixtures/oracle/tns/layout5.tns").as_slice(),
                4 => include_bytes!("../../../fixtures/oracle/tns/layout6.tns").as_slice(),
                5 => include_bytes!("../../../fixtures/oracle/tns/layout7.tns").as_slice(),
                _ => include_bytes!("../../../fixtures/oracle/tns/layout8.tns").as_slice(),
            };
            assert_eq!(
                card_of(bytes),
                format!("{clay}|{h1}|{h2}|{w1}|{w2}"),
                "layout {}",
                index + 1
            );
        }
    }

    /// And a page we write says the same thing: the `card` layout, one widget per pane,
    /// and the app each pane was given.
    #[test]
    fn a_written_page_carries_the_layout_it_was_given() {
        for panes in 1..=4u8 {
            let page = Page::with_panes(panes, Vec::new());
            let (text, expansion) = crate::expand_tixc(&page.stored());
            assert!(expansion.is_clean(), "{expansion:?}");
            let shown = String::from_utf8_lossy(&text).to_string();
            let apps = page_apps(&page);
            assert_eq!(apps.len(), panes as usize);
            assert_eq!(
                shown.matches("<wdgt ").count(),
                panes as usize,
                "{panes} panes, one widget each"
            );
            assert_eq!(
                shown.matches("type=\"TI.Scratchpad\"").count(),
                apps.iter()
                    .filter(|app| **app == PaneApp::Calculator)
                    .count()
            );
            assert_eq!(
                shown.matches("type=\"TI.GeoGrapher\"").count(),
                apps.iter().filter(|app| **app == PaneApp::Graphs).count()
            );
            let (clay, h1, h2, w1, w2) = LAYOUTS[panes as usize - 1];
            assert_eq!(
                card_of_text(&text),
                format!("{clay}|{h1}|{h2}|{w1}|{w2}"),
                "{panes} panes"
            );
        }
    }

    /// The apps of a page we authored.
    fn page_apps(page: &Page) -> Vec<PaneApp> {
        match page {
            Page::Authored(page) => page.apps.clone(),
            Page::Preserved(_) => Vec::new(),
        }
    }

    /// A page we author carries the rows we give it, in the shape the device writes:
    /// the entry, its exact form, and the value it shows.
    #[test]
    fn an_authored_page_keeps_its_rows() {
        let page = Page::with_rows(vec![
            EntryRow {
                input: "1+2".to_string(),
                output: "3".to_string(),
                failed: false,
            },
            EntryRow {
                input: "sqrt(2)".to_string(),
                output: "1.41421".to_string(),
                failed: false,
            },
        ]);
        assert_eq!(page.read_rows().0.len(), 2);
        let (text, expansion) = crate::expand_tixc(&page.stored());
        assert!(expansion.is_clean(), "{expansion:?}");
        let text = String::from_utf8_lossy(&text).to_string();
        assert!(
            text.contains("<sp:erow><sp:entr>1+2</sp:entr><sp:exct>1+2</sp:exct>"),
            "{text}"
        );
        assert!(
            text.contains("<sp:disp>3</sp:disp><sp:full>3</sp:full>"),
            "{text}"
        );
        assert!(text.contains("<sp:entr>sqrt(2)</sp:entr>"), "{text}");
        assert!(text.ends_with("</sp:erow></wdgt></card></prob>"), "{text}");
    }

    /// The measured evidence for [`Page::read_rows`]: a page the software wrote opens
    /// with the history it was saved with, error rows included.
    #[test]
    fn the_samples_page_reads_back_as_the_rows_it_holds() {
        let (stored, _) = measured();
        let (rows, in_page) = Page::preserved(stored).read_rows();
        assert_eq!(in_page, 48, "the sample has 48 rows");
        assert_eq!(rows.len(), 48, "and every one of them reads");
        // A boolean, a matrix, an approximate float and a surd in an exact form.
        let texts: Vec<(&str, &str)> = rows
            .iter()
            .map(|row| (row.input.as_str(), row.output.as_str()))
            .collect();
        for (input, output) in [
            ("isPrime(2)", "true"),
            ("isPrime(1)", "false"),
            ("mRow(2,[[1,2][3,4]],1)", "[[2,4][3,4]]"),
            ("round(\u{2212}2.5,0)", "\u{2212}3."),
            ("8^(1/3)", "2"),
            ("cumulativeSum({1,2,3})", "{1,3,6}"),
        ] {
            assert!(
                texts.contains(&(input, output)),
                "{input} -> {output} is missing"
            );
        }
        // Measured: an error row has no `sp:full`, and there are eight of them.
        let failed: Vec<&str> = rows
            .iter()
            .filter(|row| row.failed)
            .map(|row| row.output.as_str())
            .collect();
        assert_eq!(failed.len(), 8);
        assert!(failed
            .iter()
            .all(|output| *output == "\"Error: Domain error\""));
        assert!(rows
            .iter()
            .filter(|row| !row.failed)
            .all(|row| !row.output.is_empty()));
    }

    /// A row whose payload will not decode is **counted** and left out: the caller can
    /// then see that re-writing the page would drop it.
    #[test]
    fn a_row_that_will_not_decode_is_counted_not_returned() {
        let mut text = Vec::new();
        text.extend_from_slice(crate::BANNER);
        text.extend_from_slice(b"<prob><card><wdgt><sp:auth></sp:auth>");
        text.extend_from_slice(b"<sp:erow><sp:entr>1+2</sp:entr><sp:disp>3</sp:disp></sp:erow>");
        // `0x7F` is a control byte the card's text decoder has no meaning for.
        text.extend_from_slice(b"<sp:erow><sp:entr>2+2</sp:entr><sp:disp>\x7f</sp:disp></sp:erow>");
        text.extend_from_slice(b"</wdgt></card></prob>");
        let page = Page::preserved(crate::tixc::compress(&text));
        let (rows, in_page) = page.read_rows();
        assert_eq!(in_page, 2, "the page holds two rows");
        assert_eq!(rows.len(), 1, "one of them reads");
        assert_eq!(rows[0].output, "3");
    }

    /// A page we write is a page we can read: the rows survive the encoder, the token
    /// layer and the entity escapes, error rows and surds included.
    #[test]
    fn our_own_rows_round_trip_through_a_saved_page() {
        let rows = vec![
            EntryRow {
                input: "1+2".to_string(),
                output: "3".to_string(),
                failed: false,
            },
            EntryRow {
                input: "sqrt(2)".to_string(),
                output: "\u{221A}2".to_string(),
                failed: false,
            },
            EntryRow {
                input: "1<2&3".to_string(),
                output: "\"Error: Domain error\"".to_string(),
                failed: true,
            },
        ];
        let page = Page::with_rows(rows.clone());
        assert_eq!(page.read_rows(), (rows.clone(), rows.len()));
        assert_eq!(
            Page::preserved(page.stored()).read_rows(),
            (rows.clone(), rows.len()),
            "and so do the rows of the page we wrote"
        );
    }

    /// An entry is XML, so a character the markup owns is escaped.
    #[test]
    fn a_row_escapes_what_the_markup_owns() {
        let page = Page::with_rows(vec![EntryRow {
            input: "1<2&3".to_string(),
            output: "\"Error: nope\"".to_string(),
            failed: false,
        }]);
        let (text, _) = crate::expand_tixc(&page.stored());
        let text = String::from_utf8_lossy(&text).to_string();
        assert!(text.contains("<sp:entr>1&lt;2&amp;3</sp:entr>"), "{text}");
    }

    /// The values a row could not carry before: a surd, a boolean, a matrix and an
    /// approximate float. Measured 2026-12-05 — they are text in the `TIXC` token
    /// layer, so they are written the way the device writes them, and nothing is left
    /// out.
    #[test]
    fn a_row_may_carry_a_surd_a_boolean_a_matrix_and_a_float() {
        let rows = [
            ("sqrt(2)", "\u{221A}2"),
            ("isPrime(2)", "true"),
            ("mRow(2,[1,2;3,4],1)", "[[2,4][3,4]]"),
            ("round(-2.5,0)", "\u{2212}3."),
        ];
        let page = Page::with_rows(
            rows.iter()
                .map(|(input, output)| EntryRow {
                    input: input.to_string(),
                    output: output.to_string(),
                    failed: false,
                })
                .collect(),
        );
        let stored = page.stored();
        let (text, expansion) = crate::expand_tixc(&stored);
        assert!(expansion.is_clean(), "{expansion:?}");

        // Each value is exactly the text a device-written payload decodes to.
        let values: Vec<String> = payloads_of(&text, "sp:disp")
            .iter()
            .map(|payload| {
                String::from_utf8(crate::text::decode(payload).expect("decodes")).expect("utf-8")
            })
            .collect();
        let expected: Vec<&str> = rows.iter().map(|(_, output)| *output).collect();
        assert_eq!(values, expected);

        // And the glyphs are the device's escapes, never raw UTF-8, which the software
        // refuses.
        assert!(!stored.windows(3).any(|window| window == [0xE2, 0x88, 0x9A]));
        assert!(!stored.windows(3).any(|window| window == [0xE2, 0x88, 0x92]));

        // The page still round-trips through the stored layer, so a row's escapes are
        // never mistaken for markup.
        assert_eq!(crate::tixc::compress(&text), stored);
    }

    /// The content of every `name` element in an expanded page.
    fn payloads_of(text: &[u8], name: &str) -> Vec<Vec<u8>> {
        let open = format!("<{name}>");
        let close = format!("</{name}>");
        let mut found = Vec::new();
        let mut at = 0;
        while let Some(offset) = text[at..]
            .windows(open.len())
            .position(|window| window == open.as_bytes())
        {
            let start = at + offset + open.len();
            let end = start
                + text[start..]
                    .windows(close.len())
                    .position(|window| window == close.as_bytes())
                    .expect("the element closes");
            found.push(text[start..end].to_vec());
            at = end + close.len();
        }
        found
    }

    #[test]
    fn an_authored_page_has_the_software_wrapper() {
        let stored = Page::authored().stored();
        let (text, expansion) = crate::expand_tixc(&stored);
        let text = String::from_utf8_lossy(&text).to_string();
        assert!(expansion.is_clean(), "{expansion:?}");
        assert!(text.starts_with("TIXC0100-1.0?><prob"), "{text}");
        for part in [
            "<sym>",
            "<card ",
            "<isDummyCard>0</isDummyCard>",
            "<flag>0</flag>",
            "<wdgt ",
            "</wdgt></card></prob>",
        ] {
            assert!(text.contains(part), "{part} is missing");
        }
        assert!(
            !text.contains("<sp:erow>"),
            "an authored page has no entries"
        );
    }

    /// The property that makes a save safe: what a page was read with is what it is
    /// written with, byte for byte — including the token-encoded values this crate
    /// carries rather than models.
    #[test]
    fn a_preserved_page_is_written_back_byte_for_byte() {
        let (stored, _) = measured();
        let page = Page::preserved(stored.clone());
        assert_eq!(page.stored(), stored);
        assert!(!page.is_authored());
    }

    /// And the preserved bytes still expand to the same text, so a document we
    /// re-save is the document that was opened.
    #[test]
    fn a_preserved_page_expands_to_what_it_was_read_from() {
        let (stored, text) = measured();
        let again = crate::expand_tixc(&Page::preserved(stored).stored()).0;
        assert_eq!(again, text);
    }

    #[test]
    fn a_page_knows_where_it_came_from() {
        assert!(Page::authored().is_authored());
        assert!(!Page::preserved(vec![1, 2, 3]).is_authored());
    }
}
