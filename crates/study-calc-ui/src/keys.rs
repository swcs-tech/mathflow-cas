//! The host keyboard, mapped to the device's keys.
//!
//! A table rather than a match so it can be checked without a window: NSH's
//! keystroke parser is pure, so a test proves that every spelling here is one NSH
//! can bind — which is the failure that would otherwise panic at startup.
//!
//! The spellings are the **US layout**'s, because that is how NSH names keys: NSH
//! matches a binding against the key's *virtual key* plus the modifiers held, so a
//! character typed with Shift is written `shift+8` (the `8` key with Shift), not as
//! the character itself.
//!
//! **The numpad's operators work, by way of a vendored `nsh-core`.** NSH 0.8 cannot
//! express them: `Key` has no keypad-operator variant, `Key::from_virtual_key` maps the
//! keypad's digits (`0x60..=0x69`) and stops, and `parse_key` has no spelling that could
//! reach them — so no binding can match `VK_ADD`.
//!
//! `vendor/nsh-core` is upstream 0.8.0 plus exactly that: five `Key` variants
//! (`NumpadAdd`/`Subtract`/`Multiply`/`Divide`/`Decimal`), their virtual-key, HID and
//! Android codes, and the `numpadadd`-style spellings. The workspace patches it in with
//! one `[patch.crates-io]` line. `LICENSE-NOTICE.md` beside it states what changed and
//! how to remove it; the patch is offered upstream as described in
//! `docs/nsh-issue-numpad.md`.
//!
//! Worth keeping separate in the table: `numpadmultiply` and `shift+8` are **different
//! keys**, and so are `numpaddecimal` and `.` — a comma-decimal layout types a different
//! character on each. Both spellings map to the same device key here, which is what a
//! calculator wants, but the binding layer keeps them distinct.

use study_calc_keypad::Key;

/// The device's store sign, which `shift+enter` types.
pub const ARROW: &str = "\u{2192}";

/// What a host keystroke does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HostKey {
    /// A key the handheld has, which the keypad crate already understands.
    Device(Key),
    /// Backspace: a PC keyboard key the handheld does not have, and the device's
    /// `del` deletes forward, so it needs its own action.
    Backspace,
    /// Text a key types rather than a key press: `:` and `=` make `:=x 3`
    /// reachable, a space separates a store from its value, and `shift+enter`
    /// types the device's arrow.
    Text(&'static str),
    /// A document action, which the shell runs because it owns the file dialogs.
    Command(crate::calc::DocumentCommand),
}

/// Every binding, in the order a keyboard has them.
pub const KEYBOARD: &[(&str, HostKey)] = &[
    // Digits, the point, and the operations.
    ("0", HostKey::Device(Key::Num0)),
    ("1", HostKey::Device(Key::Num1)),
    ("2", HostKey::Device(Key::Num2)),
    ("3", HostKey::Device(Key::Num3)),
    ("4", HostKey::Device(Key::Num4)),
    ("5", HostKey::Device(Key::Num5)),
    ("6", HostKey::Device(Key::Num6)),
    ("7", HostKey::Device(Key::Num7)),
    ("8", HostKey::Device(Key::Num8)),
    ("9", HostKey::Device(Key::Num9)),
    (".", HostKey::Device(Key::Decimal)),
    ("numpaddecimal", HostKey::Device(Key::Decimal)),
    // `+` is Shift with the `=` key on a US layout, and NSH matches bindings
    // by *virtual key*: `"plus"` would name the unshifted key, so it is `shift+=`.
    ("shift+=", HostKey::Device(Key::Plus)),
    ("-", HostKey::Device(Key::MinusOperator)),
    ("shift+8", HostKey::Device(Key::Multiply)),
    ("/", HostKey::Device(Key::Divide)),
    // The keypad's operators, which type no character and so need their own names.
    // These spellings come from the vendored `nsh-core` — see `vendor/nsh-core/LICENSE-NOTICE.md`.
    ("numpadadd", HostKey::Device(Key::Plus)),
    ("numpadsubtract", HostKey::Device(Key::MinusOperator)),
    ("numpadmultiply", HostKey::Device(Key::Multiply)),
    ("numpaddivide", HostKey::Device(Key::Divide)),
    ("shift+6", HostKey::Device(Key::Power)),
    ("shift+9", HostKey::Device(Key::LeftParen)),
    ("shift+0", HostKey::Device(Key::RightParen)),
    (",", HostKey::Device(Key::Comma)),
    // Running and editing the line.
    ("enter", HostKey::Device(Key::Enter)),
    ("escape", HostKey::Device(Key::Escape)),
    ("tab", HostKey::Device(Key::Tab)),
    ("up", HostKey::Device(Key::Up)),
    ("down", HostKey::Device(Key::Down)),
    ("left", HostKey::Device(Key::Left)),
    ("right", HostKey::Device(Key::Right)),
    ("delete", HostKey::Device(Key::Delete)),
    ("backspace", HostKey::Backspace),
    // The app switcher. The CX II reaches it from `doc`; a desktop keyboard has a
    // `home` key, so binding it costs nothing and the screen is reachable without
    // four presses on a menu.
    ("home", HostKey::Device(Key::Home)),
    // The document. `ctrl+s` is what every desktop app uses, and `ctrl+shift+s`
    // saves under a new name — the device's own `save` key maps to the first.
    (
        "ctrl+n",
        HostKey::Command(crate::calc::DocumentCommand::New),
    ),
    (
        "ctrl+o",
        HostKey::Command(crate::calc::DocumentCommand::Open),
    ),
    (
        "ctrl+s",
        HostKey::Command(crate::calc::DocumentCommand::Save),
    ),
    (
        "shift+ctrl+s",
        HostKey::Command(crate::calc::DocumentCommand::SaveAs),
    ),
    // A store, typed: `:=x 3` is the keyboard form the grammar reads, and
    // `shift+enter` types the device's own sign so both spellings work.
    ("space", HostKey::Text(" ")),
    ("shift+;", HostKey::Text(":")),
    ("=", HostKey::Text("=")),
    // A Windows path needs its separator, and the path prompt is a text field: the
    // drive letter's `:` is `shift+;` above, this is the `\`.
    ("\\", HostKey::Text("\\")),
    ("shift+enter", HostKey::Text(ARROW)),
    // The variables.
    ("a", HostKey::Device(Key::Letter('a'))),
    ("b", HostKey::Device(Key::Letter('b'))),
    ("c", HostKey::Device(Key::Letter('c'))),
    ("d", HostKey::Device(Key::Letter('d'))),
    ("e", HostKey::Device(Key::Letter('e'))),
    ("f", HostKey::Device(Key::Letter('f'))),
    ("g", HostKey::Device(Key::Letter('g'))),
    ("h", HostKey::Device(Key::Letter('h'))),
    ("i", HostKey::Device(Key::Letter('i'))),
    ("j", HostKey::Device(Key::Letter('j'))),
    ("k", HostKey::Device(Key::Letter('k'))),
    ("l", HostKey::Device(Key::Letter('l'))),
    ("m", HostKey::Device(Key::Letter('m'))),
    ("n", HostKey::Device(Key::Letter('n'))),
    ("o", HostKey::Device(Key::Letter('o'))),
    ("p", HostKey::Device(Key::Letter('p'))),
    ("q", HostKey::Device(Key::Letter('q'))),
    ("r", HostKey::Device(Key::Letter('r'))),
    ("s", HostKey::Device(Key::Letter('s'))),
    ("t", HostKey::Device(Key::Letter('t'))),
    ("u", HostKey::Device(Key::Letter('u'))),
    ("v", HostKey::Device(Key::Letter('v'))),
    ("w", HostKey::Device(Key::Letter('w'))),
    ("x", HostKey::Device(Key::Letter('x'))),
    ("y", HostKey::Device(Key::Letter('y'))),
    ("z", HostKey::Device(Key::Letter('z'))),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_binding_is_a_keystroke_nsh_can_name() {
        // The check that matters: an unparsable spelling panics at startup, so a
        // typo here would take the whole app down before it drew a pixel.
        for (keystroke, _) in KEYBOARD {
            assert!(
                nsh_core::keymap::Keystroke::parse_with(keystroke, false).is_ok(),
                "{keystroke:?} is not a keystroke NSH can bind"
            );
        }
    }

    #[test]
    fn no_keystroke_is_bound_twice() {
        let mut seen = HashSet::new();
        for (keystroke, _) in KEYBOARD {
            assert!(seen.insert(*keystroke), "{keystroke:?} is bound twice");
        }
    }

    #[test]
    fn no_two_spellings_mean_the_same_key() {
        // The check that caught the `plus` bug: two spellings can parse to the
        // *same* keystroke (`plus` and `=` both name the `=` key), and then one
        // press runs two handlers while the key the user meant never matches.
        let mut seen = HashSet::new();
        for (keystroke, _) in KEYBOARD {
            let parsed = nsh_core::keymap::Keystroke::parse_with(keystroke, false)
                .expect("every binding parses, checked above");
            assert!(
                // The whole keystroke, modifiers included: `8` and `shift+8` are
                // different keys, which is the point of the check.
                seen.insert(format!("{parsed:?}")),
                "{keystroke:?} names the same key as an earlier binding"
            );
        }
    }

    #[test]
    fn the_shifted_operations_are_reachable() {
        // `+`, `*`, `(` and `)` all need Shift on a US layout, and the platform
        // matches the key *underneath* plus the modifier — so each must be spelled
        // `shift+…` or it never fires.
        for wanted in ["shift+=", "shift+8", "shift+9", "shift+0", "shift+6"] {
            assert!(
                KEYBOARD.iter().any(|(keystroke, _)| *keystroke == wanted),
                "{wanted} is not bound, so that operation cannot be typed"
            );
        }
    }

    #[test]
    fn every_digit_is_on_the_keyboard() {
        for digit in '0'..='9' {
            let wanted = digit.to_string();
            assert!(
                KEYBOARD.iter().any(|(k, target)| *k == wanted
                    && matches!(
                        target,
                        HostKey::Device(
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
                        )
                    )),
                "digit {digit} is not bound"
            );
        }
    }

    #[test]
    fn every_variable_letter_is_on_the_keyboard() {
        // 26 single-letter variables; a missing letter is a store the user cannot
        // type.
        let mut letters = 0;
        for (keystroke, target) in KEYBOARD {
            if let HostKey::Device(Key::Letter(letter)) = target {
                assert_eq!(keystroke.len(), 1, "{keystroke:?} should be one character");
                assert_eq!(Some(*letter), keystroke.chars().next());
                letters += 1;
            }
        }
        assert_eq!(letters, 26);
    }

    #[test]
    fn the_store_sign_and_the_separator_are_typeable() {
        // Without these two a keyboard could type a value but never store it.
        assert!(KEYBOARD
            .iter()
            .any(|(_, target)| *target == HostKey::Text(" ")));
        assert!(KEYBOARD
            .iter()
            .any(|(_, target)| *target == HostKey::Text(ARROW)));
        assert!(KEYBOARD
            .iter()
            .any(|(_, target)| *target == HostKey::Text(":")));
        assert_eq!(ARROW, "→");
    }
}

#[cfg(test)]
mod hit_testing {
    //! A pad key must not swallow the keyboard.
    //!
    //! Measured bug, 2026-12-04: after the blue second legends were added, each cap
    //! became a column of two children (the legend, then the cap) and the wrapper
    //! around them took the pointer press. Clicking any pad key then left the
    //! *wrapper* holding the mouse, the window's keyboard focus went with it, and
    //! every later keystroke — arrows, Backspace, digits — was dropped. Painting
    //! must never change what is clickable, so the wrapper is
    //! `PointerEvents::BoxNone` and this test pins the shape of that repair.

    /// The shell's source, so a shape regression fails a test instead of a user.
    const SHELL: &str = include_str!("shell.rs");

    #[test]
    fn a_key_wrapper_does_not_take_the_press() {
        // The wrapper draws the legend and nothing else, so it must be transparent
        // to the pointer — otherwise the click lands on it and the keyboard focus
        // goes with it, which is the bug this test exists for.
        assert!(
            SHELL.contains("PointerEvents::BoxNone"),
            "the cap wrapper must be transparent to the pointer, or clicking a pad \
             key kills the keyboard"
        );
    }

    #[test]
    fn every_pad_key_is_a_press_target_somewhere() {
        // The other half: the cap itself must still be pressable, or the pad would
        // be a picture.
        assert!(SHELL.contains(".on_press(move || {"));
        assert!(SHELL.contains("model.press(key)"));
    }
}

#[cfg(test)]
mod numpad {
    //! The vendored patch, proved from the app side.
    //!
    //! The vendored crate is patched in rather than a workspace member (upstream's
    //! own tests need fixtures and dev-dependencies this workspace has no business
    //! carrying), so its behaviour is asserted *here*, through the same public API
    //! the app uses. If the `[patch.crates-io]` line were dropped or upstream
    //! reversed, these fail.

    use super::*;

    /// The five keypad keys, by the spelling the table uses and the virtual key
    /// Windows reports for them.
    const PAD: &[(&str, u16, nsh_core::keymap::Key)] = &[
        ("numpadadd", 0x6B, nsh_core::keymap::Key::NumpadAdd),
        (
            "numpadsubtract",
            0x6D,
            nsh_core::keymap::Key::NumpadSubtract,
        ),
        (
            "numpadmultiply",
            0x6A,
            nsh_core::keymap::Key::NumpadMultiply,
        ),
        ("numpaddivide", 0x6F, nsh_core::keymap::Key::NumpadDivide),
        ("numpaddecimal", 0x6E, nsh_core::keymap::Key::NumpadDecimal),
    ];

    #[test]
    fn the_vendored_crate_reaches_the_keypads_operators() {
        // What NSH 0.8 cannot do: name these keys at all.
        for (name, vk, key) in PAD {
            assert_eq!(
                nsh_core::keymap::Key::from_virtual_key(*vk),
                Some(*key),
                "{vk:#x} is not mapped — the vendoring is not in effect"
            );
            assert_eq!(
                key.virtual_key(),
                Some(*vk),
                "{key:?} does not answer its own virtual key"
            );
            let parsed = nsh_core::keymap::Keystroke::parse_with(name, false)
                .unwrap_or_else(|error| panic!("{name:?} does not parse: {error}"));
            assert_eq!(parsed.key, *key, "{name:?} names the wrong key");
        }
    }

    #[test]
    fn every_numpad_binding_is_spelt_and_reaches_the_device() {
        // The table half: each keypad key the app binds is a spelling NSH parses,
        // and it lands on the device key the number pad's own button has.
        for (name, target) in [
            ("numpadadd", Key::Plus),
            ("numpadsubtract", Key::MinusOperator),
            ("numpadmultiply", Key::Multiply),
            ("numpaddivide", Key::Divide),
            ("numpaddecimal", Key::Decimal),
        ] {
            let bound = KEYBOARD
                .iter()
                .find(|(keystroke, _)| *keystroke == name)
                .unwrap_or_else(|| panic!("{name} is not bound"));
            assert_eq!(bound.1, HostKey::Device(target), "{name}");
            nsh_core::keymap::Keystroke::parse_with(name, false)
                .unwrap_or_else(|error| panic!("{name:?} does not parse: {error}"));
        }
    }

    #[test]
    fn a_numpad_key_is_not_the_main_keyboards_key() {
        // The distinction the patch exists to preserve: `*` and numpad `*` are two
        // physical keys. They map to the same *device* key here, which is what a
        // calculator wants, but they must not be the same keystroke — if they were,
        // the binding table would be rejecting one of them as a duplicate.
        let star = nsh_core::keymap::Keystroke::parse_with("shift+8", false).expect("parses");
        let pad = nsh_core::keymap::Keystroke::parse_with("numpadmultiply", false).expect("parses");
        assert_ne!(star, pad);
        assert_ne!(star.key, pad.key);
        // `shift+8` is the `8` key *with Shift* — NSH matches the key underneath
        // plus the modifier, not the character it types. That is the same trap the
        // `plus`/`=` collision came from, so it is worth pinning.
        assert_eq!(star.key, nsh_core::keymap::Key::Char('8'));
        assert!(star.modifiers.shift);
        assert!(!pad.modifiers.shift);
    }
}
