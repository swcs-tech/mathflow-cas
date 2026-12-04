//! The keypad as the device lays it out.
//!
//! Measured from `fixtures/oracle/screens/keypad-cx2-cas.png` by finding the light
//! key rectangles inside the black body (`.oracle/keys_measure.py`), so the
//! geometry here is the handheld's, not a designer's. Three things the photo
//! settles and the previous table had wrong:
//!
//! - **The top band is three columns**, not one row: `esc`/`save`/`tab` stacked on
//!   the left, the touchpad in the middle, `on`/`doc`/`menu` on the right.
//! - **The number block is a 3 × 4 grid of digits** with the function column on the
//!   left and the operation column on the right: `0` is the leftmost digit's bottom
//!   key, `.` sits under the `2` and `(−)` under the `3`.
//! - **Two keys share one cap** — `catalog|templates`, `×|÷`, `+|−` (and `=|trig`,
//!   `^|x²`, `eˣ|10ˣ` on the function column) are one wide cap split down the middle.
//!   A row list of single keys cannot express that.
//!
//! A band is a sequence of [`Cell`]s: a whole cap, a half of a split one, or a gap
//! that pushes the row into the device's columns.
//!
//! The completeness test is the point of the table: **every** key the device has
//! ([`study_calc_keypad::Key::ALL`]) must be reachable.

use study_calc_keypad::Key;

/// One place on a band: a key, or an empty gap the layout needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    /// What sits here, if anything.
    pub key: Option<Key>,
    /// How many whole cap widths it spans; half a width is `0.5`.
    pub width: f32,
}

impl Cell {
    /// A key one cap wide.
    #[must_use]
    pub const fn key(key: Key) -> Self {
        Self {
            key: Some(key),
            width: 1.0,
        }
    }

    /// Half of a split cap — a key drawn against its partner with no gap between.
    #[must_use]
    pub const fn half(key: Key) -> Self {
        Self {
            key: Some(key),
            width: 0.5,
        }
    }

    /// A key spanning several cap widths, which the device uses for the space bar.
    #[must_use]
    pub const fn wide(key: Key, width: f32) -> Self {
        Self {
            key: Some(key),
            width,
        }
    }

    /// An empty span, so a band can push its keys into the device's columns.
    #[must_use]
    pub const fn gap(width: f32) -> Self {
        Self { key: None, width }
    }
}

/// A band of the number block or the modifier row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    /// The band's cells, left to right.
    pub cells: &'static [Cell],
    /// Whether the band's whole caps are the dark digit caps.
    pub digits: bool,
}

/// A band of white keys.
const fn row(cells: &'static [Cell]) -> Row {
    Row {
        cells,
        digits: false,
    }
}

/// A band that contains dark digit caps.
const fn digit_row(cells: &'static [Cell]) -> Row {
    Row {
        cells,
        digits: true,
    }
}

/// The left column of the top band, top to bottom.
pub const TOP_LEFT: &[Key] = &[Key::Escape, Key::Save, Key::Tab];

/// The right column of the top band, top to bottom.
pub const TOP_RIGHT: &[Key] = &[Key::On, Key::Doc, Key::Menu];

/// The touchpad's five keys: the cross, and the click in its centre.
pub const TOUCHPAD: &[Key] = &[Key::Up, Key::Left, Key::Center, Key::Right, Key::Down];

/// The bands under the top band, in the device's order.
pub const ROWS: &[Row] = &[
    // ---- The modifiers, over the blocks' own columns ---------------------
    row(&[
        Cell::key(Key::Control),
        Cell::key(Key::Shift),
        Cell::gap(1.0),
        Cell::key(Key::Var),
        Cell::key(Key::Delete),
    ]),
    // ---- The number block: function column, digits, operation column ----
    digit_row(&[
        Cell::half(Key::Equals),
        Cell::half(Key::Trig),
        Cell::key(Key::Num7),
        Cell::key(Key::Num8),
        Cell::key(Key::Num9),
        Cell::half(Key::Catalog),
        Cell::half(Key::Templates),
    ]),
    row(&[
        Cell::half(Key::Power),
        Cell::half(Key::Square),
        Cell::key(Key::Num4),
        Cell::key(Key::Num5),
        Cell::key(Key::Num6),
        Cell::half(Key::Multiply),
        Cell::half(Key::Divide),
    ]),
    row(&[
        Cell::half(Key::Exp),
        Cell::half(Key::TenPower),
        Cell::key(Key::Num1),
        Cell::key(Key::Num2),
        Cell::key(Key::Num3),
        Cell::half(Key::Plus),
        Cell::half(Key::MinusOperator),
    ]),
    row(&[
        Cell::half(Key::LeftParen),
        Cell::half(Key::RightParen),
        Cell::key(Key::Num0),
        Cell::key(Key::Decimal),
        Cell::key(Key::Negative),
        // `enter` is the operation column's wide white key, not a digit cap.
        Cell::wide(Key::Enter, 1.0),
    ]),
];

/// The letter block: four rows of nine columns, with a hole where the device's
/// stagger leaves one and the space bar spanning the last row's tail.
///
/// The device prints `↩` in the third row's last column as well as `enter` in the
/// number block. That is two physical keys for one function, so [`Key::Enter`] is
/// the one key the pad draws twice — [`study_calc_keypad::Key::ALL`] has a single
/// variant for it, and a user reaching either key reaches the same action.
pub const LETTERS: &[&[Letter]] = &[
    &[
        Letter::Key(Key::Ee),
        Letter::Char('a'),
        Letter::Char('b'),
        Letter::Char('c'),
        Letter::Char('d'),
        Letter::Char('e'),
        Letter::Char('f'),
        Letter::Char('g'),
        Letter::Key(Key::Question),
    ],
    &[
        Letter::Key(Key::Pi),
        Letter::Char('h'),
        Letter::Char('i'),
        Letter::Char('j'),
        Letter::Char('k'),
        Letter::Char('l'),
        Letter::Char('m'),
        Letter::Char('n'),
        Letter::Key(Key::Units),
    ],
    &[
        Letter::Key(Key::Comma),
        Letter::Char('o'),
        Letter::Char('p'),
        Letter::Char('q'),
        Letter::Char('r'),
        Letter::Char('s'),
        Letter::Char('t'),
        Letter::Char('u'),
        Letter::Key(Key::Enter),
    ],
    &[
        // The stagger: `v` starts under the second column, which is what leaves
        // room for the space bar to run to the right edge.
        Letter::Empty,
        Letter::Char('v'),
        Letter::Char('w'),
        Letter::Char('x'),
        Letter::Char('y'),
        Letter::Char('z'),
        // The space bar runs from `z` to the right edge, as the photograph shows.
        Letter::Space(3.0),
    ],
];

/// One place on the letter block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Letter {
    /// A letter key.
    Char(char),
    /// One of the block's own keys.
    Key(Key),
    /// The space bar, spanning this many letter columns.
    Space(f32),
    /// A hole, where the device's stagger leaves one.
    Empty,
}

/// Every key the pad shows, the letters included.
#[must_use]
pub fn all_keys() -> Vec<Key> {
    let mut keys: Vec<Key> = TOP_LEFT.to_vec();
    keys.extend_from_slice(TOP_RIGHT);
    keys.extend_from_slice(TOUCHPAD);
    keys.extend(
        ROWS.iter()
            .flat_map(|row| row.cells.iter().filter_map(|cell| cell.key)),
    );
    keys.extend(
        LETTERS
            .iter()
            .flat_map(|row| row.iter())
            .filter_map(|cell| match cell {
                Letter::Char(letter) => Some(Key::Letter(*letter)),
                Letter::Key(key) => Some(*key),
                Letter::Space(_) => Some(Key::Space),
                Letter::Empty => None,
            }),
    );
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
    fn the_only_key_drawn_twice_is_enter() {
        // The device prints `↩` in the letter block as well as `enter` in the
        // number block: two physical keys, one function. Every other key must have
        // exactly one button, or the layout and the matrix have drifted apart.
        let mut seen: HashSet<Key> = HashSet::new();
        for key in all_keys() {
            if !seen.insert(key) {
                assert_eq!(
                    key,
                    Key::Enter,
                    "{key:?} is drawn twice, and only enter may be"
                );
            }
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
        let letters: Vec<char> = LETTERS
            .iter()
            .flat_map(|row| row.iter())
            .filter_map(|cell| match cell {
                Letter::Char(letter) => Some(*letter),
                _ => None,
            })
            .collect();
        assert_eq!(letters.len(), 26);
        for letter in letters {
            assert!(letter.is_ascii_lowercase(), "{letter}");
        }
        // The stagger: `v` does not start in the first column, which is what makes
        // the space bar's tail possible.
        assert_eq!(LETTERS[3][0], Letter::Empty);
    }

    #[test]
    fn the_split_caps_pair_up() {
        // A half with no partner would be a stray key drawn against nothing.
        for row in ROWS {
            let halves = row
                .cells
                .iter()
                .filter(|cell| cell.key.is_some() && cell.width == 0.5)
                .count();
            assert!(halves % 2 == 0, "{:?} has an unpaired half cap", row.cells);
        }
    }

    #[test]
    fn the_number_block_is_three_by_four() {
        // The digits' own grid, which is what the measured columns say: three
        // across, four down, with `0`, `.` and `(−)` on the bottom row.
        let digits: Vec<Key> = ROWS
            .iter()
            .flat_map(|row| row.cells.iter().filter_map(|cell| cell.key))
            .filter(|key| {
                matches!(
                    key,
                    Key::Num0
                        | Key::Num1
                        | Key::Num2
                        | Key::Num3
                        | Key::Num4
                        | Key::Num5
                        | Key::Num6
                        | Key::Num7
                        | Key::Num8
                        | Key::Num9
                        | Key::Decimal
                        | Key::Negative
                )
            })
            .collect();
        assert_eq!(digits.len(), 12);
    }
}
