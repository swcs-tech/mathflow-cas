//! The `TIXC` text form a `.tns` payload holds once the cipher is off.
//!
//! Every entry starts with `TIXC0100-1.0?>` and then an XML document in which a
//! tag's *name* may be replaced by two bytes once the name has been written out
//! in full somewhere earlier in the document:
//!
//! | Escape | Stands for | Id table |
//! | --- | --- | --- |
//! | `0x0C <id>` | `<name` — an **opening** tag; its `>` is implied unless an attribute follows | tag names |
//! | `0x0E <id>` | `</name>` — a closing tag | tag names |
//!
//! Ids are handed out in document order from zero, one table for tag names shared
//! by both escapes, and a name only ever takes an id the first time it appears
//! literally. This is **not** a stack: nothing is popped, and the same name keeps
//! its id for the whole document. That is why an ancestor can appear to "re-open"
//! while still open, which cost the earlier stack model 94 unclosed tags.
//!
//! Two things this module does *not* do, both measured:
//!
//! - A tag *name* is escaped, never an attribute name. `0x0F` never appears as a
//!   tag abbreviation, and `<sp:ctxt ang="1" cplx="1"/>` is written literally.
//! - A name that ends in a binary token (`mRow`, `8^(2/3)`, a device-internal
//!   string) is only escaped when the raw bytes have already been registered as a
//!   name, which is what the device does and what keeps the two directions
//!   symmetric. See `docs/spec/tns-format.md` for the residual byte diff.
//!
//! Derived from `FUN_1808e1e20` / `FUN_1808e2470` / `FUN_1808e2560` in
//! `phoenix.dll` (decompilation in `.oracle/tns-helper.c`) and checked against
//! `Document.xml` of `fixtures/oracle/tns/session1.tns`.

/// The eleven-byte banner every expanded payload begins with.
pub const BANNER: &[u8] = b"TIXC0100-1.0?>";

/// The escape byte that stands for an opening tag name (`<name`).
const OPEN: u8 = 0x0C;

/// The escape byte that stands for a closing tag (`</name>`, or `<name` when the
/// document ends the tag with `>` inside the same two bytes).
const CLOSE: u8 = 0x0E;

/// What ended an entry, as far as the escape can say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Expansion {
    /// How many opening tags were written from an escape.
    pub opened: usize,
    /// How many closing tags were written from an escape.
    pub closed: usize,
    /// Escapes naming a name that was never registered — a format this module
    /// misreads.
    pub unresolved: usize,
}

impl Expansion {
    /// Whether the escape decoded cleanly enough to trust the text.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.unresolved == 0
    }
}

/// Where the expander is: in text, or inside a tag.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Text,
    Tag,
}

/// Expands the abbreviated tag names in a `TIXC` payload.
///
/// The text is returned with every resolvable escape replaced by the tag it stands
/// for, so the result is ordinary XML. An escape naming a name that never appeared
/// literally is left as raw bytes rather than guessed at, which is why
/// [`Expansion`] reports it.
#[must_use]
pub fn expand(abbreviated: &[u8]) -> (Vec<u8>, Expansion) {
    let mut out = Vec::with_capacity(abbreviated.len() * 2);
    let mut names: Vec<Vec<u8>> = Vec::new();
    let mut expansion = Expansion {
        opened: 0,
        closed: 0,
        unresolved: 0,
    };
    let mut mode = Mode::Text;
    let mut quote = 0u8;
    let mut index = 0;
    while index < abbreviated.len() {
        let byte = abbreviated[index];
        if mode == Mode::Text {
            if abbreviated[index..].starts_with(b"<![CDATA[") {
                let end = match find(&abbreviated[index + 9..], b"]]>") {
                    Some(offset) => index + 9 + offset + 3,
                    None => abbreviated.len(),
                };
                out.extend_from_slice(&abbreviated[index..end]);
                index = end;
                continue;
            }
            if let Some(name) = escape_name(abbreviated, index, OPEN, &names) {
                out.push(b'<');
                out.extend_from_slice(name);
                index += 2;
                // A bare escaped open tag has its `>` implied; one followed by an
                // attribute or a self-closing `/` keeps the tag open.
                match abbreviated.get(index) {
                    Some(b' ' | b'/' | b'>') => {
                        mode = Mode::Tag;
                        quote = 0;
                    }
                    _ => out.push(b'>'),
                }
                expansion.opened += 1;
                continue;
            }
            if let Some(name) = escape_name(abbreviated, index, CLOSE, &names) {
                if abbreviated.get(index + 2) == Some(&b'>') {
                    // `<name>`: a name close and an open in one escape.
                    out.push(b'<');
                    out.extend_from_slice(name);
                    index += 3;
                    mode = Mode::Tag;
                    quote = 0;
                } else {
                    out.extend_from_slice(b"</");
                    out.extend_from_slice(name);
                    out.push(b'>');
                    index += 2;
                }
                expansion.closed += 1;
                continue;
            }
            if byte == OPEN || byte == CLOSE {
                // An escape whose id names nothing: copied through, and counted.
                expansion.unresolved += 1;
                out.push(byte);
                index += 1;
                continue;
            }
            if byte == b'<' {
                let name_end = name_end(abbreviated, index + 1);
                register(&mut names, &abbreviated[index + 1..name_end]);
                out.extend_from_slice(&abbreviated[index..name_end]);
                index = name_end;
                mode = Mode::Tag;
                quote = 0;
                continue;
            }
            out.push(byte);
            index += 1;
            continue;
        }
        // Inside a tag: copy through, honouring quotes, until `>` ends it.
        if quote != 0 {
            out.push(byte);
            if byte == quote {
                quote = 0;
            }
            index += 1;
            continue;
        }
        if byte == b'"' || byte == b'\'' {
            quote = byte;
        } else if byte == b'>' {
            mode = Mode::Text;
        }
        out.push(byte);
        index += 1;
    }
    (out, expansion)
}

/// The name an escape at `index` stands for, if it is one and the id is known.
fn escape_name<'a>(
    text: &[u8],
    index: usize,
    escape: u8,
    names: &'a [Vec<u8>],
) -> Option<&'a [u8]> {
    if text[index] != escape {
        return None;
    }
    let id = *text.get(index + 1)? as usize;
    names.get(id).map(Vec::as_slice)
}

/// Registers a name, in document order, ignoring a duplicate or the 256th.
fn register(names: &mut Vec<Vec<u8>>, name: &[u8]) {
    if !name.is_empty() && names.len() < 256 && !names.iter().any(|known| known == name) {
        names.push(name.to_vec());
    }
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

/// The first occurrence of `needle` in `haystack`.
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Abbreviates the tag names in `xml`, the inverse of [`expand`].
///
/// The rules are `expand`'s, read backwards: a name takes an id the first time it
/// is written in full, and every later occurrence of that name — opening or
/// closing — becomes `0x0C <id>` or `0x0E <id>`. A bare escaped opening tag drops
/// its `>`, because `expand` puts it back.
///
/// `Document.xml` of the measured sample round-trips through this byte for byte
/// (1140 bytes of text back to the 687 stored), which is the test that pins it.
#[must_use]
pub fn compress(xml: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(xml.len() / 2);
    let mut names: Vec<Vec<u8>> = Vec::new();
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
        if xml[index] != b'<' {
            out.push(xml[index]);
            index += 1;
            continue;
        }
        if xml.get(index + 1) == Some(&b'/') {
            let end = tag_end(xml, index);
            let name = &xml[index + 2..name_end(xml, index + 2)];
            match names.iter().position(|known| known == name) {
                Some(id) => out.extend_from_slice(&[CLOSE, id as u8]),
                None => out.extend_from_slice(&xml[index..end]),
            }
            index = end;
            continue;
        }
        let end = tag_end(xml, index);
        let name = &xml[index + 1..name_end(xml, index + 1)];
        let self_closing = xml.get(end.wrapping_sub(2)) == Some(&b'/');
        match names.iter().position(|known| known == name) {
            Some(id) => {
                out.extend_from_slice(&[OPEN, id as u8]);
                // The `>` is implied only when nothing else follows the name.
                let attributes = &xml[name_end(xml, index + 1)..end];
                let bare = attributes.len() == 1 && attributes[0] == b'>';
                if !bare {
                    out.extend_from_slice(attributes);
                }
            }
            None => {
                register(&mut names, name);
                out.extend_from_slice(&xml[index..end]);
            }
        }
        index = end;
        let _ = self_closing;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = include_bytes!("../../../fixtures/oracle/tns/session1.tns");

    /// The reference document's stored bytes, inflated.
    fn stored(entry: usize) -> Vec<u8> {
        let tns = crate::read(SAMPLE).expect("reads");
        let payload = tns.entries[entry].bytes(SAMPLE);
        let header = crate::decrypt_header(payload).expect("header");
        let plain = crate::decrypt_body(payload, &header).expect("body");
        let mut out = Vec::new();
        std::io::Read::read_to_end(&mut flate2::read::DeflateDecoder::new(&plain[..]), &mut out)
            .expect("inflates");
        out
    }

    #[test]
    fn the_reference_document_expands_cleanly() {
        // `Document.xml` of the measured sample: 687 abbreviated bytes that expand
        // to 1140, every escape resolved.
        let abbreviated = stored(0);
        assert_eq!(abbreviated.len(), 687);
        let (expanded, expansion) = expand(&abbreviated);
        assert!(expansion.is_clean(), "{expansion:?}");
        assert_eq!(expanded.len(), 1140);
        assert!(expanded.starts_with(BANNER));
        assert!(expanded.ends_with(b"</doc>"));
    }

    /// A tag name is escaped on every occurrence after its first, opening or
    /// closing, and the same name keeps one id for the whole document.
    #[test]
    fn a_repeated_name_is_escaped_in_both_directions() {
        let xml = b"<a><b>x</b><b>y</b></a>";
        let abbreviated = compress(xml);
        assert_eq!(abbreviated, b"<a><b>x\x0e\x01\x0c\x01y\x0e\x01\x0e\x00");
        let (again, expansion) = expand(&abbreviated);
        assert_eq!(again, xml, "{expansion:?}");
        assert!(expansion.is_clean());
    }

    /// A bare escaped opening tag carries its `>` implicitly; one with an
    /// attribute does not, because the attribute bytes have to follow.
    #[test]
    fn an_escaped_open_tag_keeps_its_attributes() {
        let xml = b"<a x=\"1\"><b>v</b><a x=\"1\"><b>w</b></a></a>";
        let abbreviated = compress(xml);
        let (again, expansion) = expand(&abbreviated);
        assert_eq!(again, xml, "{expansion:?}");
        assert!(expansion.is_clean());
    }

    #[test]
    fn cdata_is_verbatim_and_opens_nothing() {
        let xml = b"<a><![CDATA[<not> a tag]]></a>";
        let abbreviated = compress(xml);
        assert_eq!(abbreviated, b"<a><![CDATA[<not> a tag]]>\x0e\x00");
        let (again, expansion) = expand(&abbreviated);
        assert_eq!(again, xml);
        assert!(expansion.is_clean());
    }

    #[test]
    fn an_attribute_may_hold_the_tag_ends_character() {
        // A `>` inside a quoted value must not end the opening tag.
        let xml = b"<a t=\"x>y\">v</a>";
        let abbreviated = compress(xml);
        let (expanded, expansion) = expand(&abbreviated);
        assert_eq!(expanded, xml);
        assert!(expansion.is_clean());
    }

    #[test]
    fn an_escape_that_names_nothing_is_reported_not_guessed() {
        let (expanded, expansion) = expand(b"<a>\x0e\x07");
        assert_eq!(expanded, b"<a>\x0e\x07");
        assert_eq!(expansion.unresolved, 1);
        assert!(!expansion.is_clean());
    }
}

#[cfg(test)]
mod compress_tests {
    use super::*;

    const SAMPLE: &[u8] = include_bytes!("../../../fixtures/oracle/tns/session1.tns");

    fn stored(entry: usize) -> Vec<u8> {
        let tns = crate::read(SAMPLE).expect("reads");
        let payload = tns.entries[entry].bytes(SAMPLE);
        let header = crate::decrypt_header(payload).expect("header");
        let plain = crate::decrypt_body(payload, &header).expect("body");
        let mut out = Vec::new();
        std::io::Read::read_to_end(&mut flate2::read::DeflateDecoder::new(&plain[..]), &mut out)
            .expect("inflates");
        out
    }

    /// The round trip on a real document: 687 stored bytes expand to 1140 and go
    /// back to the same 687. This is what makes a writer possible at all.
    #[test]
    fn the_reference_document_round_trips_byte_for_byte() {
        let stored = stored(0);
        let (xml, expansion) = expand(&stored);
        assert!(expansion.is_clean());
        assert_eq!(
            compress(&xml),
            stored,
            "the encoder does not reproduce the stored form"
        );
    }

    /// `Problem1.xml` expands cleanly, and it does **not** yet compress back to the
    /// stored bytes. The tag names are not the reason: every ordinary name resolves
    /// and is escaped identically. What differs is the device's delimiter for a tag
    /// name — `FUN_1808e1e20` stops a name only at space, `/` or `>` — so a literal
    /// `<` that follows an escaped open tag inside card content is read as starting
    /// a tag, and the bytes after it are registered as a name the device never
    /// registered. Authoring from scratch is therefore not safe yet; reading is.
    #[test]
    fn the_card_body_expands_cleanly_but_does_not_yet_compress_back() {
        let abbreviated = stored(1);
        assert_eq!(abbreviated.len(), 6489);
        let (xml, expansion) = expand(&abbreviated);
        assert!(expansion.is_clean(), "{expansion:?}");
        // The known limit, pinned so a fix is visible as a change here.
        assert_ne!(
            compress(&xml).len(),
            abbreviated.len(),
            "the card body now round-trips: delete this test and the note in tns-format.md"
        );
    }
}
