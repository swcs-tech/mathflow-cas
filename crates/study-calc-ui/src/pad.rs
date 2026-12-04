//! The keypad as the device lays it out.
//!
//! Read from `fixtures/oracle/screens/keypad-cx2-cas.png` — a photograph of the
//! CX II CAS — so the order and grouping here are the handheld's, not a designer's.
//! It is a table rather than hand-written rows in the shell for one reason: a test
//! can then prove that **every** key the device has is on the pad
//! ([`study_calc_keypad::Key::ALL`]), which is the property that matters.

use study_calc_keypad::Key;

/// The keys, in the device's bands.
///
/// Legends reachable only with `2nd`/`ctrl` are not rows of their own: the modifier
/// changes what a key does, and the key is one key.
pub const ROWS: &[&[Key]] = &[
    // The top band: the left column, then the right one, with the touchpad
    // between them. The pad's five keys are a row here so the completeness check
    // sees them; the shell draws them as a cross.
    &[
        Key::Escape,
        Key::Save,
        Key::Tab,
        Key::On,
        Key::Doc,
        Key::Menu,
    ],
    &[Key::Up, Key::Left, Key::Center, Key::Right, Key::Down],
    // The modifier row.
    &[Key::Control, Key::Shift, Key::Var, Key::Delete],
    // The number block: the function column, the digits, the right column.
    &[
        Key::Equals,
        Key::Trig,
        Key::Num7,
        Key::Num8,
        Key::Num9,
        Key::Catalog,
    ],
    &[
        Key::Power,
        Key::Square,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Templates,
    ],
    &[
        Key::Exp,
        Key::TenPower,
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Divide,
    ],
    &[
        Key::LeftParen,
        Key::RightParen,
        Key::Num0,
        Key::Decimal,
        Key::Negative,
        Key::Multiply,
    ],
    // The bottom of the block: `enter` sits at the right, the operations above it.
    &[
        Key::Comma,
        Key::Space,
        Key::Plus,
        Key::MinusOperator,
        Key::Enter,
    ],
    // The letter block's own keys; the letters themselves are [`LETTERS`].
    &[Key::Ee, Key::Pi, Key::Question, Key::Units],
];

/// The letters, which the device keeps in a block of their own.
pub const LETTERS: &[char] = &[
    'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i', 'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's',
    't', 'u', 'v', 'w', 'x', 'y', 'z',
];

/// Every key the pad shows, the letters included.
#[must_use]
pub fn all_keys() -> Vec<Key> {
    let mut keys: Vec<Key> = ROWS.iter().flat_map(|row| row.iter().copied()).collect();
    keys.extend(LETTERS.iter().map(|letter| Key::Letter(*letter)));
    keys
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_key_the_device_has_is_on_the_pad() {
        // The property the pad exists for: a key in the handheld's matrix that the
        // app does not draw would be behaviour the user cannot reach.
        let shown: HashSet<Key> = all_keys().into_iter().collect();
        let missing: Vec<Key> = Key::ALL
            .iter()
            .copied()
            .filter(|key| !shown.contains(key))
            .collect();
        assert!(missing.is_empty(), "these keys have no button: {missing:?}");
    }

    #[test]
    fn no_key_is_drawn_twice() {
        // A duplicate would be a second button for one key, which is how a layout
        // and the matrix drift apart.
        let mut seen = HashSet::new();
        for key in all_keys() {
            assert!(seen.insert(key), "{key:?} is drawn twice");
        }
    }

    #[test]
    fn the_pad_draws_nothing_the_device_does_not_have() {
        // The other direction: a button for a key outside the matrix would be a
        // key the handheld does not have.
        let known: HashSet<Key> = Key::ALL.iter().copied().collect();
        for key in all_keys() {
            if matches!(key, Key::Letter(_)) {
                continue;
            }
            assert!(known.contains(&key), "{key:?} is not a device key");
        }
    }

    #[test]
    fn every_letter_is_present_and_lower_case() {
        assert_eq!(LETTERS.len(), 26);
        for letter in LETTERS {
            assert!(letter.is_ascii_lowercase());
        }
    }
}
