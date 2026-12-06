//! The `TIXC` **text-token** layer: how a text run inside the XML is stored.
//!
//! The card's `sp:entr`, `sp:exct`, `sp:disp` and `sp:full` do not hold plain text.
//! They hold text with two 4-bit shorthand tables and a UTF-8 escape, and that is
//! why a byte scan called them binary: `mRow(2,[1,2;3,4],1)` is stored as
//! `6d 52 6f 77 fa 32 ca …`, and `true` as `a2 8e 1a`.
//!
//! | Byte | Meaning |
//! | --- | --- |
//! | `0x20`–`0x7E`, `\t`, `\n`, `\r` | the character itself |
//! | `0xA0 \| n` | table 1, index `n` — then two indexes per byte, terminated by a nibble |
//! | `0xF0 \| n` | table 2, index `n` — same packing |
//! | `0xB0`–`0xEF` | the second nibble of a packed pair |
//! | `0x80`, then two bytes | a three-byte UTF-8 character, lead bits stripped — `√` is `80 22 1A` |
//! | `0x01`–`0x07`, then one byte | a two-byte UTF-8 character |
//! | `0x08`, then three bytes | a four-byte UTF-8 character |
//! | `0x0B`, then two bytes | the rarer three-byte form |
//!
//! Measured 2026-12-05 against `Problem1.xml` of `fixtures/oracle/tns/session1.tns`:
//! every row decodes to the text the device printed (`true`, `[[2,4][3,4]]`,
//! `round(−2.5,0)`, `{1,9,25}`, …), and the whole entry decodes to exactly the
//! `uncompressed_size` its ZIP header records, with a matching CRC32. So the
//! "binary value payloads" of the earlier reading do not exist: a surd, a boolean,
//! a matrix and an approximate float are all text, stored compactly.
//!
//! [`encode`] writes only the literal and UTF-8 forms — the device's own encoder
//! also packs common runs into the tables, which a decoder accepts either way. That
//! is the one difference, and it is why [`encode`]'s output is not compared byte
//! for byte with a device-written payload.

/// The first shorthand table: the letters and punctuation that earn a nibble.
const ETA: &[u8; 32] = b" etaionsrhAlcduFmfpgybwvkxqjz,.'";

/// The second shorthand table: digits and the entry line's operators. `A`, `F`,
/// `N`, `P` and `B` are control nibbles, not characters.
const DIGIT: &[u8; 32] = b"0123456789AN,.EFx; (){}[]^+-/*PB";

/// Which control bytes need a UTF-8 escape rather than passing through: the device's
/// own `((-9729) >> byte) & 1` test, as one 32-bit mask.
const NEEDS_UTF: u32 = (-9729i32) as u32;

/// Why a text payload could not be decoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextError {
    /// A byte the device's decoder has no meaning for in this position.
    UnsupportedByte(u8),
    /// The decoder reached a state this module does not model.
    UnsupportedState(u8),
}

impl std::fmt::Display for TextError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TextError::UnsupportedByte(byte) => {
                write!(f, "unsupported TIXC text byte 0x{byte:02x}")
            }
            TextError::UnsupportedState(state) => {
                write!(f, "unsupported TIXC text state {state}")
            }
        }
    }
}

impl std::error::Error for TextError {}

/// Where the token decoder is: a [`Tokens`] value is either at a symbol boundary or
/// part-way through a packed pair or a UTF-8 escape.
#[derive(Clone, Copy, Debug, Default)]
struct Tokens {
    state: u8,
    count: u8,
    tmp: u8,
}

impl Tokens {
    /// The symbol a shorthand table nibble stands for, expanding the five control
    /// nibbles the device gives a meaning of their own.
    fn special(ch: u8, out: &mut Vec<u8>) {
        match ch {
            b'N' => out.extend_from_slice("\u{2212}".as_bytes()),
            // A private-use glyph; kept as the device's own bytes rather than guessed.
            b'E' => out.extend_from_slice(&[0xEF, 0x80, 0x80]),
            b'P' => out.extend_from_slice(b"))"),
            b'B' => out.extend_from_slice(b"]["),
            _ => out.push(ch),
        }
    }

    /// Decodes one byte, appending whatever it completes to `out`.
    fn push(&mut self, byte: u8, out: &mut Vec<u8>) -> Result<(), TextError> {
        match self.state {
            0 => {
                if byte < 0xA0 {
                    let needs_utf = (byte <= 0x1F && (NEEDS_UTF >> byte) & 1 == 1) || byte >= 0x7F;
                    if !needs_utf {
                        out.push(byte);
                        return Ok(());
                    }
                    if byte & 0xF0 == 0x80 {
                        self.count = (byte & 0x0F) + 1;
                        self.state = 28;
                        return Ok(());
                    }
                    if byte >= 8 {
                        if byte == 8 {
                            self.state = 30;
                            return Ok(());
                        }
                        if byte == 11 {
                            self.state = 33;
                            return Ok(());
                        }
                        return Err(TextError::UnsupportedByte(byte));
                    }
                    self.tmp = ((byte & 7) | 0xF0) << 2;
                    self.count = 1;
                    self.state = 27;
                    return Ok(());
                }
                if byte & 0xF0 == 0xA0 {
                    let ch = ETA[(byte & 0x0F) as usize];
                    if ch == b'F' {
                        self.state = 24;
                        return Ok(());
                    }
                    if ch == b'A' {
                        self.state = 0;
                        return Ok(());
                    }
                    self.state = 23;
                    out.push(ch);
                    return Ok(());
                }
                if byte & 0xF0 == 0xF0 {
                    let ch = DIGIT[(byte & 0x0F) as usize];
                    if ch == b'A' {
                        self.state = 26;
                        return Ok(());
                    }
                    if ch == b'F' {
                        self.state = 0;
                        return Ok(());
                    }
                    self.state = 25;
                    Self::special(ch, out);
                    return Ok(());
                }
                // A continuation nibble with no lead: the device drops it, and so do we.
                Ok(())
            }
            23 => {
                let ch1 = ETA[(byte >> 4) as usize];
                if ch1 == b'F' {
                    out.push(ETA[((byte & 0x0F) + 16) as usize]);
                    return Ok(());
                }
                if ch1 == b'A' {
                    self.state = 0;
                    return Ok(());
                }
                out.push(ch1);
                let ch2 = ETA[(byte & 0x0F) as usize];
                if ch2 == b'F' {
                    self.state = 24;
                    return Ok(());
                }
                if ch2 == b'A' {
                    self.state = 0;
                    return Ok(());
                }
                out.push(ch2);
                Ok(())
            }
            24 => {
                out.push(ETA[((byte >> 4) + 16) as usize]);
                let ch2 = ETA[(byte & 0x0F) as usize];
                if ch2 == b'F' {
                    return Ok(());
                }
                if ch2 == b'A' {
                    self.state = 0;
                    return Ok(());
                }
                out.push(ch2);
                self.state = 23;
                Ok(())
            }
            25 => {
                let ch1 = DIGIT[(byte >> 4) as usize];
                if ch1 == b'A' {
                    let ch2 = DIGIT[((byte & 0x0F) + 16) as usize];
                    Self::special(ch2, out);
                    return Ok(());
                }
                if ch1 == b'F' {
                    self.state = 0;
                    return Ok(());
                }
                Self::special(ch1, out);
                let ch2 = DIGIT[(byte & 0x0F) as usize];
                if ch2 == b'A' {
                    self.state = 26;
                    return Ok(());
                }
                if ch2 == b'F' {
                    self.state = 0;
                    return Ok(());
                }
                Self::special(ch2, out);
                Ok(())
            }
            26 => {
                Self::special(DIGIT[((byte >> 4) + 16) as usize], out);
                let ch2 = DIGIT[(byte & 0x0F) as usize];
                if ch2 == b'A' {
                    return Ok(());
                }
                if ch2 == b'F' {
                    self.state = 0;
                    return Ok(());
                }
                self.state = 25;
                Self::special(ch2, out);
                Ok(())
            }
            27 => {
                self.state = 0;
                self.count = 0;
                out.push(self.tmp | (byte >> 6));
                out.push((byte & 0x3F) | 0x80);
                Ok(())
            }
            28 => {
                self.state = 29;
                self.tmp = byte;
                out.push((byte >> 4) | 0xE0);
                Ok(())
            }
            29 => {
                self.count = self.count.saturating_sub(1);
                self.state = if self.count == 0 { 0 } else { 28 };
                out.push((byte >> 6) | ((self.tmp & 0x0F) | 0xE0) << 2);
                out.push((byte & 0x3F) | 0x80);
                Ok(())
            }
            30 => {
                self.tmp = byte;
                self.state = 31;
                if byte >= 0x20 {
                    self.count = 2;
                    out.push(0xF8);
                    out.push((byte >> 2) | 0x80);
                } else {
                    self.count = 1;
                    out.push(((byte >> 2) & 7) | 0xF0);
                }
                Ok(())
            }
            31 | 35 => {
                self.count = 1;
                self.state = 32;
                out.push((byte >> 4) | ((self.tmp & 3) | 0xF8) << 4);
                self.tmp = byte;
                Ok(())
            }
            32 | 36 => {
                self.state = 0;
                self.count = 0;
                out.push((byte >> 6) | ((self.tmp & 0x0F) | 0xE0) << 2);
                out.push((byte & 0x3F) | 0x80);
                Ok(())
            }
            33 => {
                self.state = 34;
                if byte >= 4 {
                    out.push(((byte & 0x40 != 0) as u8) | 0xFC);
                    out.push((byte & 0x3F) | 0x80);
                } else {
                    out.push((byte & 3) | 0xF8);
                }
                Ok(())
            }
            34 => {
                self.state = 35;
                self.tmp = byte;
                self.count = 1;
                out.push((byte >> 2) | 0x80);
                Ok(())
            }
            state => Err(TextError::UnsupportedState(state)),
        }
    }
}

/// Decodes a stored text payload to the UTF-8 bytes the device displays.
///
/// The result is the *content*'s text, before the XML entity escapes the document
/// applies around it: `&lt;` in the stored form decodes to `&lt;`, not to `<`.
///
/// # Errors
///
/// Returns [`TextError`] on a byte or state the device's decoder does not model,
/// rather than guessing — a wrong glyph is harder to notice than a refusal.
pub fn decode(tokens: &[u8]) -> Result<Vec<u8>, TextError> {
    let mut decoder = Tokens::default();
    let mut out = Vec::with_capacity(tokens.len() * 2);
    for byte in tokens {
        decoder.push(*byte, &mut out)?;
    }
    Ok(out)
}

/// Encodes text for storage, the inverse of [`decode`].
///
/// ASCII in `0x20`–`0x7E` (plus tab, newline and carriage return) is written as
/// itself; every other character takes the device's own UTF-8 escape, so a surd or
/// `π` is carried natively instead of as a numeric character reference. A control
/// character the decoder has no literal for is written as an XML numeric reference,
/// which keeps the bytes ASCII and leaves the glyph to the XML parser.
#[must_use]
pub fn encode(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() + text.len() / 4);
    for glyph in text.chars() {
        if glyph.is_ascii() {
            let byte = glyph as u8;
            if matches!(byte, b'\t' | b'\n' | b'\r') || (0x20..0x7F).contains(&byte) {
                out.push(byte);
            } else {
                out.extend_from_slice(format!("&#{};", byte as u32).as_bytes());
            }
            continue;
        }
        let mut utf8 = [0u8; 4];
        let bytes = glyph.encode_utf8(&mut utf8).as_bytes();
        match bytes.len() {
            2 => {
                out.push((bytes[0] & 0x1C) >> 2);
                out.push(((bytes[0] & 0x03) << 6) | (bytes[1] & 0x3F));
            }
            3 => {
                out.push(0x80);
                out.push(((bytes[0] & 0x0F) << 4) | ((bytes[1] & 0x3C) >> 2));
                out.push(((bytes[1] & 0x03) << 6) | (bytes[2] & 0x3F));
            }
            _ => {
                out.push(0x08);
                out.push(((bytes[0] & 0x07) << 2) | ((bytes[1] & 0x30) >> 4));
                out.push(((bytes[1] & 0x0F) << 4) | ((bytes[2] & 0x3C) >> 2));
                out.push(((bytes[2] & 0x03) << 6) | (bytes[3] & 0x3F));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &[u8] = include_bytes!("../../../fixtures/oracle/tns/session1.tns");

    /// The stored bytes of the reference page, inflated.
    fn stored_page() -> Vec<u8> {
        let tns = crate::read(SAMPLE).expect("reads");
        let payload = tns.entries[1].bytes(SAMPLE);
        let header = crate::decrypt_header(payload).expect("header");
        let plain = crate::decrypt_body(payload, &header).expect("body");
        crate::document::inflate(&plain).expect("inflates")
    }

    /// The content of every payload-carrying element, in the order the page opens
    /// them. The stored-layer expander copies those bytes verbatim, so they are the
    /// device's own token bytes.
    fn payloads() -> Vec<(String, Vec<u8>)> {
        let (text, expansion) = crate::tixc::expand(&stored_page());
        assert!(expansion.is_clean(), "{expansion:?}");
        let mut found = Vec::new();
        for name in ["sp:auth", "sp:entr", "sp:exct", "sp:disp", "sp:full"] {
            let open = format!("<{name}>");
            let close = format!("</{name}>");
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
                found.push((name.to_string(), text[start..end].to_vec()));
                at = end + close.len();
            }
        }
        found
    }

    /// The measured evidence: the device-written payloads are text, and it is the
    /// text the device printed. Every one of these is a row of `session1.tns`.
    #[test]
    fn the_samples_payloads_decode_to_the_devices_own_text() {
        let decoded: Vec<String> = payloads()
            .into_iter()
            .map(|(_, bytes)| String::from_utf8(decode(&bytes).expect("decodes")).expect("utf-8"))
            .collect();
        assert!(decoded.len() > 80, "{} payloads", decoded.len());
        for expected in [
            // a boolean, and a matrix: both look binary in the stored form
            "true",
            "false",
            "[[2,4][3,4]]",
            "[[5,6][8,9]]",
            // an approximate float, with the device's own minus sign
            "round(\u{2212}2.5,0)",
            "\u{2212}3.",
            // the pretty-printed entry, and a list
            "mRow(2,[[1,2][3,4]],1)",
            "seq(k^2,k,1,5,2)",
            "{1,9,25}",
            "8^(((1)/(3)))",
            "cumulativeSum({1,2,3})",
            "{1,3,6}",
        ] {
            assert!(
                decoded.iter().any(|text| text == expected),
                "{expected} is not decoded"
            );
        }
    }

    /// The text layer is not a card peculiarity: `Document.xml`'s software version is
    /// five token bytes that decode to the build string, and the container records the
    /// *decoded* document's size and CRC — which is what closed the "unexplained
    /// CRC" question.
    #[test]
    fn the_documents_own_version_is_the_same_text_layer() {
        let stored = {
            let tns = crate::read(SAMPLE).expect("reads");
            let payload = tns.entries[0].bytes(SAMPLE);
            let header = crate::decrypt_header(payload).expect("header");
            let plain = crate::decrypt_body(payload, &header).expect("body");
            crate::document::inflate(&plain).expect("inflates")
        };
        let text = crate::tixc::expand(&stored).0;
        let start = text
            .windows(b"<swver>".len())
            .position(|window| window == b"<swver>")
            .expect("swver")
            + b"<swver>".len();
        let end = start
            + text[start..]
                .windows(b"</swver>".len())
                .position(|window| window == b"</swver>")
                .expect("swver closes");
        assert_eq!(
            decode(&text[start..end]).expect("decodes"),
            b"5.4.0.259 SE CAS Win ",
            "the version bytes are text tokens"
        );
        // The numbers the container records are the decoded document's.
        let tns = crate::read(SAMPLE).expect("reads");
        assert_eq!(tns.entries[0].uncompressed_size, 1174);
        assert_eq!(tns.entries[1].uncompressed_size, 12_339);
        assert_eq!(tns.entries[0].crc32, 0x42E6_7477);
        assert_eq!(tns.entries[1].crc32, 0x390C_E09C);
    }

    /// Encoding and decoding agree, for every kind of value a row has to carry.
    #[test]
    fn every_kind_of_value_a_row_can_hold_round_trips() {
        for text in [
            "3",
            "true",
            "1.41421",
            "\u{2212}3.",
            "\u{221A}2",
            "\u{221A}2/2",
            "\u{03C0}/2",
            "[[2,4][3,4]]",
            "{1,9,25}",
            "8^(((1)/(3)))",
            "1<2&3",
            "\u{1D49C}", // an astral character: the four-byte escape
        ] {
            let encoded = encode(text);
            assert_eq!(
                String::from_utf8(decode(&encoded).expect("decodes")).expect("utf-8"),
                text,
                "{text} did not survive the codec"
            );
        }
    }

    /// A surd takes the device's own escape bytes, not a character reference.
    #[test]
    fn a_surd_takes_the_devices_own_escape() {
        // `√` is U+221A, which the device stores as `80 22 1A`.
        assert_eq!(encode("\u{221A}2"), vec![0x80, 0x22, 0x1A, b'2']);
        // The sample's own minus sign, for the same shape.
        assert_eq!(
            decode(&[0x80, 0x22, 0x12]).expect("decodes"),
            "\u{2212}".as_bytes()
        );
    }

    /// ASCII the markup cares about stays ASCII, so the row is still XML.
    #[test]
    fn ascii_is_written_as_itself() {
        assert_eq!(encode("1+2"), b"1+2".to_vec());
        let encoded = encode("x\u{2212}y");
        assert!(encoded.starts_with(b"x"));
        assert!(encoded.ends_with(b"y"));
    }
}
