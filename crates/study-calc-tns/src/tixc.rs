//! The `TIXC` text form a `.tns` payload holds once the cipher is off.
//!
//! Every entry starts with `TIXC0100-1.0?>` and then an XML document in which a
//! *closing* tag may be replaced by two bytes: `0x0E` and the id the tag was
//! given when it opened. Ids are handed out in document order from zero, and a
//! self-closing tag takes none — so `<a><b/></a>` is ids `a=0`, `0x0E 0x00`.
//! `<![CDATA[…]]>` is copied verbatim and the `<` characters inside it open
//! nothing.
//!
//! Measured on `Document.xml` of `fixtures/oracle/tns/session1.tns`, which
//! expands from 687 to 1140 bytes with no escape left unresolved and no tag left
//! open. What is **not** modelled: a `Problem1.xml` card body carries a second,
//! unrelated escape (`0x0C`) that this module passes through untouched — see
//! `docs/spec/tns-format.md`.

/// The eleven-byte banner every expanded payload begins with.
pub const BANNER: &[u8] = b"TIXC0100-1.0?>";

/// What ended an entry, as far as the escape can say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Expansion {
    /// How many closing tags were written.
    pub closed: usize,
    /// Escapes naming a tag that was not open — a format this module misreads.
    pub unresolved: usize,
    /// Tags still open at the end of the document.
    pub unclosed: usize,
}

impl Expansion {
    /// Whether the escape decoded cleanly enough to trust the text.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.unresolved == 0 && self.unclosed == 0
    }
}

/// Expands the abbreviated tags in a `TIXC` payload.
///
/// The text is returned with every resolvable escape replaced by the closing tag
/// it stands for, so the result is ordinary XML. An escape that names no open tag
/// is left as a literal `0x0E <id>` rather than guessed at, which is why
/// [`Expansion`] reports it.
#[must_use]
pub fn expand(abbreviated: &[u8]) -> (Vec<u8>, Expansion) {
    let mut out = Vec::with_capacity(abbreviated.len() * 2);
    let mut open: Vec<(u8, Vec<u8>)> = Vec::new();
    let mut next_id: u16 = 0;
    let mut expansion = Expansion {
        closed: 0,
        unresolved: 0,
        unclosed: 0,
    };
    let mut index = 0;
    while index < abbreviated.len() {
        if abbreviated[index..].starts_with(b"<![CDATA[") {
            let end = match find(&abbreviated[index + 9..], b"]]>") {
                Some(offset) => index + 9 + offset + 3,
                None => abbreviated.len(),
            };
            out.extend_from_slice(&abbreviated[index..end]);
            index = end;
            continue;
        }
        let byte = abbreviated[index];
        if byte == ESCAPE && index + 1 < abbreviated.len() {
            let id = abbreviated[index + 1];
            match open.iter().rposition(|(known, _)| *known == id) {
                Some(position) => {
                    out.extend_from_slice(b"</");
                    out.extend_from_slice(&open[position].1);
                    out.push(b'>');
                    open.truncate(position);
                    expansion.closed += 1;
                }
                None => {
                    out.extend_from_slice(&[ESCAPE, id]);
                    expansion.unresolved += 1;
                }
            }
            index += 2;
            continue;
        }
        if byte == b'<' && abbreviated.get(index + 1) == Some(&b'/') {
            // A literal closing tag pops one frame, exactly as an escape does.
            let name_end = name_end(abbreviated, index + 2);
            let name = &abbreviated[index + 2..name_end];
            if let Some(position) = open.iter().rposition(|(_, open_name)| open_name == name) {
                open.truncate(position);
            }
            out.push(byte);
            index += 1;
            continue;
        }
        if byte == b'<' {
            let end = tag_end(abbreviated, index);
            if abbreviated.get(end.wrapping_sub(2)) != Some(&b'/') {
                let name_end = name_end(abbreviated, index + 1);
                open.push((encoded(next_id), abbreviated[index + 1..name_end].to_vec()));
                next_id = next_id.wrapping_add(1);
            }
        }
        out.push(byte);
        index += 1;
    }
    expansion.unclosed = open.len();
    (out, expansion)
}

/// The escape byte that stands for a closing tag.
const ESCAPE: u8 = 0x0E;

/// The id stored in one byte; a document with more than 255 open tags wraps, which
/// no document measured does.
fn encoded(id: u16) -> u8 {
    id.to_le_bytes()[0]
}

/// Where the tag starting at `start` ends, skipping `>` inside a quoted attribute.
fn tag_end(text: &[u8], start: usize) -> usize {
    let mut quote = 0u8;
    let mut index = start;
    while index < text.len() {
        let byte = text[index];
        if quote != 0 {
            if byte == quote {
                quote = 0;
            }
        } else if byte == b'"' || byte == b'\'' {
            quote = byte;
        } else if byte == b'>' {
            return index + 1;
        }
        index += 1;
    }
    text.len()
}

/// Where a tag's name ends: the first blank, `>`, `/` or `<`.
fn name_end(text: &[u8], start: usize) -> usize {
    let mut index = start;
    while index < text.len()
        && !matches!(
            text[index],
            b' ' | b'>' | b'/' | b'<' | b'\t' | b'\r' | b'\n'
        )
    {
        index += 1;
    }
    index
}

/// The first occurrence of `needle` in `haystack`.
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = include_bytes!("../../../fixtures/oracle/tns/session1.tns");

    #[test]
    fn the_reference_document_expands_cleanly() {
        // `Document.xml` of the measured sample: 687 abbreviated bytes that expand
        // to 1140, every escape resolved and no tag left open.
        let tns = crate::read(SAMPLE).expect("reads");
        let payload = tns.entries[0].bytes(SAMPLE);
        let header = crate::decrypt_header(payload).expect("header");
        let plain = crate::decrypt_body(payload, &header).expect("body");
        let mut abbreviated = Vec::new();
        std::io::Read::read_to_end(
            &mut flate2::read::DeflateDecoder::new(&plain[..]),
            &mut abbreviated,
        )
        .expect("inflates");
        assert_eq!(abbreviated.len(), 687);
        let (expanded, expansion) = expand(&abbreviated);
        assert!(expansion.is_clean(), "{expansion:?}");
        assert_eq!(expanded.len(), 1140);
        assert!(expanded.starts_with(BANNER));
        assert!(expanded.ends_with(b"</doc>"));
        // The card body of `Problem1.xml` carries a second escape this module does
        // not model, so that entry is deliberately not asserted clean here.
    }

    #[test]
    fn a_nested_document_expands_to_balanced_xml() {
        // `<a><b>x</b></a>`: `a` is 0, `b` is 1, and the literal `</b>` pops `b`
        // so the escape `0x00` still names `a`.
        let abbreviated = b"<a><b>x</b>\x0e\x00";
        let (expanded, expansion) = expand(abbreviated);
        assert_eq!(expanded, b"<a><b>x</b></a>");
        assert_eq!(
            expansion,
            Expansion {
                closed: 1,
                unresolved: 0,
                unclosed: 0
            }
        );
        assert!(expansion.is_clean());
    }

    #[test]
    fn a_self_closing_tag_does_not_take_an_id() {
        // `<a><b/><c></a>`: if the empty `b` took an id, `c` would be 2 and both
        // escapes below would name nothing.
        let abbreviated = b"<a><b/><c>\x0e\x01\x0e\x00";
        let (expanded, expansion) = expand(abbreviated);
        assert_eq!(expanded, b"<a><b/><c></c></a>");
        assert_eq!(expansion.unresolved, 0);
        assert!(expansion.is_clean());
    }

    #[test]
    fn cdata_is_verbatim_and_opens_nothing() {
        let abbreviated = b"<a><![CDATA[<not> a tag]]>\x0e\x00";
        let (expanded, expansion) = expand(abbreviated);
        assert_eq!(expanded, b"<a><![CDATA[<not> a tag]]></a>");
        assert_eq!(expansion.closed, 1);
        assert_eq!(expansion.unresolved, 0);
        assert_eq!(expansion.unclosed, 0);
    }

    #[test]
    fn an_attribute_may_hold_the_tag_ends_character() {
        // A `>` inside a quoted value must not end the opening tag.
        let abbreviated = b"<a t=\"x>y\">v\x0e\x00";
        let (expanded, expansion) = expand(abbreviated);
        assert_eq!(expanded, b"<a t=\"x>y\">v</a>");
        assert_eq!(expansion.unresolved, 0);
        assert_eq!(expansion.unclosed, 0);
    }

    #[test]
    fn an_escape_that_names_nothing_is_reported_not_guessed() {
        let (expanded, expansion) = expand(b"<a>\x0e\x07");
        assert_eq!(expanded, b"<a>\x0e\x07");
        assert_eq!(expansion.unresolved, 1);
        assert!(!expansion.is_clean());
    }
}

/// Abbreviates the closing tags in `xml`, the inverse of [`expand`].
///
/// The rules are `expand`'s, read backwards: ids are handed out in document order
/// from zero to whatever an opening tag has, a self-closing tag takes none, and a
/// closing tag becomes `0x0E <id>` when its opening tag has an id. Past 255 open
/// tags the id no longer fits one byte, so the closing tag is written in full —
/// which is exactly why Luna's writer has the same `index < 256` test.
///
/// `Document.xml` of the measured sample round-trips through this byte for byte
/// (1140 bytes of text back to the 687 stored), which is the test that pins it.
#[must_use]
pub fn compress(xml: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(xml.len() / 2);
    let mut open: Vec<(Option<u8>, Vec<u8>)> = Vec::new();
    let mut next_id: u16 = 0;
    let mut index = 0;
    while index < xml.len() {
        if xml[index..].starts_with(b"<![CDATA[") {
            let end = match find(&xml[index + 9..], b"]]>") {
                Some(offset) => index + 9 + offset + 3,
                None => xml.len(),
            };
            out.extend_from_slice(&xml[index..end]);
            index = end;
            continue;
        }
        if xml[index] == b'<' {
            let end = tag_end(xml, index);
            if xml.get(index + 1) == Some(&b'/') {
                let name_end = xml[index + 2..end]
                    .iter()
                    .position(|byte| *byte == b'>')
                    .map_or(end - 1, |offset| index + 2 + offset);
                let name = &xml[index + 2..name_end];
                match open.last() {
                    Some((Some(id), open_name)) if open_name.as_slice() == name => {
                        let id = *id;
                        out.extend_from_slice(&[ESCAPE, id]);
                        open.pop();
                    }
                    // No id, or a name that does not match: write it out in full.
                    _ => out.extend_from_slice(&xml[index..end]),
                }
            } else if xml.get(end.wrapping_sub(2)) == Some(&b'/') {
                // Self-closing: no id is taken and nothing is pushed.
                out.extend_from_slice(&xml[index..end]);
            } else {
                let name_end = name_end(xml, index + 1);
                let id = (next_id < 256).then(|| encoded(next_id));
                if id.is_some() {
                    next_id += 1;
                }
                out.extend_from_slice(&xml[index..end]);
                open.push((id, xml[index + 1..name_end].to_vec()));
            }
            index = end;
            continue;
        }
        out.push(xml[index]);
        index += 1;
    }
    out
}

#[cfg(test)]
mod compress_tests {
    use super::*;

    const SAMPLE: &[u8] = include_bytes!("../../../fixtures/oracle/tns/session1.tns");

    /// The round trip on a real document: 687 stored bytes expand to 1140 and go
    /// back to the same 687. This is what makes a writer possible at all.
    #[test]
    fn the_reference_document_round_trips_byte_for_byte() {
        let tns = crate::read(SAMPLE).expect("reads");
        let payload = tns.entries[0].bytes(SAMPLE);
        let header = crate::decrypt_header(payload).expect("header");
        let plain = crate::decrypt_body(payload, &header).expect("body");
        let mut stored = Vec::new();
        std::io::Read::read_to_end(
            &mut flate2::read::DeflateDecoder::new(&plain[..]),
            &mut stored,
        )
        .expect("inflates");
        let (xml, expansion) = expand(&stored);
        assert!(expansion.is_clean());
        assert_eq!(
            compress(&xml),
            stored,
            "the encoder does not reproduce the stored form"
        );
    }

    #[test]
    fn a_self_closing_tag_takes_no_id_when_compressing() {
        // `<a><b/><c></c></a>`: only `a` and `c` get ids, so the two escapes name 0
        // and 1 — if `b` took one, the output would be `0x0E 0x02`.
        let xml = b"<a><b/><c></c></a>";
        assert_eq!(compress(xml), b"<a><b/><c>\x0e\x01\x0e\x00");
        // And expanding it gives the original back.
        let (again, _) = expand(&compress(xml));
        assert_eq!(again, xml);
    }

    #[test]
    fn a_tag_past_the_id_range_still_round_trips() {
        // Past 256 open tags the id no longer fits one byte, so the writer cannot
        // escape those closings. The property that must hold is the round trip:
        // an escape must never name a different tag.
        let mut xml = Vec::new();
        for index in 0..300 {
            xml.extend_from_slice(format!("<t{index}>").as_bytes());
        }
        for index in (0..300).rev() {
            xml.extend_from_slice(format!("</t{index}>").as_bytes());
        }
        let stored = compress(&xml);
        // Whatever it produces has to expand back to the input, which is the
        // property that matters: an escaped tag must never name the wrong one.
        let (again, expansion) = expand(&stored);
        assert_eq!(again, xml, "{expansion:?}");
    }
}
