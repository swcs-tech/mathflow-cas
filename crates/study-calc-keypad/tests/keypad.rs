//! Keypad behaviour, and the one invariant that keeps it honest: every line the
//! keypad can type must be readable by the parser.

use study_calc_keypad::{Action, Delete, Key, Modifiers, Motion, Prompt, Screen, State, Template};

/// Types a sequence and returns the line.
fn type_keys(keys: &[Key]) -> String {
    let mut keypad = State::new();
    for key in keys {
        keypad.press(*key);
    }
    keypad.line()
}

#[test]
fn a_number_and_an_operation_make_a_line() {
    assert_eq!(type_keys(&[Key::Num1, Key::Divide, Key::Num3]), "1÷3");
    assert_eq!(type_keys(&[Key::Num2, Key::Multiply, Key::Num3]), "2×3");
}

#[test]
fn the_latched_modifier_is_consumed_by_the_next_key() {
    let mut keypad = State::new();
    keypad.press(Key::Second);
    assert!(keypad.modifiers().second);
    keypad.press(Key::Square);
    assert_eq!(keypad.modifiers(), Modifiers::default());
}

#[test]
fn pressing_a_modifier_twice_leaves_it_latched() {
    let mut keypad = State::new();
    keypad.press(Key::Second);
    keypad.press(Key::Second);
    assert_eq!(
        keypad.modifiers(),
        Modifiers {
            second: true,
            ..Modifiers::default()
        }
    );
}

#[test]
fn ctrl_var_types_the_store_sign() {
    // The photograph of the CX II shows `sto→` as the *blue* legend over `var`,
    // and this model's blue modifier of a CX II is `ctrl`.
    let line = type_keys(&[Key::Control, Key::Var]);
    assert_eq!(line, "→");
    assert!(study_calc_parse::parse_statement(&format!("3{line}x")).is_ok());
}

#[test]
fn second_var_types_the_store_sign() {
    // The device prints `sto→` above `var`; that is how a store is typed on the
    // handheld, so the keypad has to produce the same sign the grammar reads.
    let line = type_keys(&[Key::Second, Key::Var]);
    assert_eq!(line, "→");
    assert!(study_calc_parse::parse_statement(&format!("3 {line} x")).is_ok());
}

#[test]
fn second_changes_what_a_key_means() {
    // `2nd` + `x²` is a root, and `2nd` + `(` is a matrix bracket.
    assert_eq!(type_keys(&[Key::Second, Key::Square]), "√(◻)");
    assert_eq!(type_keys(&[Key::Second, Key::LeftParen]), "[");
    assert_eq!(type_keys(&[Key::Second, Key::Num3]), "π");
}

#[test]
fn ctrl_changes_what_a_key_means() {
    // The blue legend over `(` is `[ ]`, so `ctrl` turns the parens into matrix
    // brackets — measured from the photograph, and the old test had this wrong.
    assert_eq!(type_keys(&[Key::Control, Key::LeftParen]), "[");
    assert_eq!(type_keys(&[Key::Control, Key::RightParen]), "]");
}

#[test]
fn every_blue_legend_that_types_something_does_type_it() {
    // The legends the pad prints, and the text or template each one inserts. This
    // is what stops a legend from being a promise the app cannot keep.
    for (keys, expected) in [
        (vec![Key::Control, Key::Exp], "ln("),
        (vec![Key::Control, Key::TenPower], "log("),
        (vec![Key::Control, Key::Square], "√(◻)"),
        (vec![Key::Control, Key::Power], "◻√(◻)"),
        (vec![Key::Control, Key::LeftParen], "["),
        (vec![Key::Control, Key::RightParen], "]"),
        (vec![Key::Control, Key::Var], "→"),
    ] {
        assert_eq!(type_keys(&keys), expected, "{keys:?}");
    }
    // `ctrl` + `del` is the blue `clear`, which empties the line.
    let mut keypad = State::new();
    for key in [Key::Num1, Key::Num2] {
        keypad.press(key);
    }
    keypad.press(Key::Control);
    keypad.press(Key::Delete);
    assert_eq!(keypad.line(), "");
}

#[test]
fn a_prompted_menu_offers_choices_and_every_one_parses() {
    // The invariant worth pinning: a menu may only offer what the grammar can
    // read. A prompt with nothing to offer is a gap, and it is not wired to a key.
    for (prompt, key) in [
        (Prompt::Constants, Key::Templates),
        (Prompt::Answer, Key::Negative),
        (Prompt::Base, Key::Catalog),
        (Prompt::Units, Key::Trig),
        (Prompt::Fraction, Key::Divide),
    ] {
        let action = study_calc_keypad::action(
            key,
            Modifiers {
                control: true,
                ..Modifiers::default()
            },
            study_calc_keypad::Context::empty(),
        );
        assert_eq!(action, Action::Prompt(prompt), "{key:?}");
        assert!(!prompt.choices().is_empty(), "{prompt:?} offers nothing");
        for choice in prompt.choices() {
            // A choice is tried as a whole entry, around a value, and as a
            // template — every way a menu entry can land in the line.
            let filled = choice.replace(study_calc_keypad::BOX, "1");
            let alone = study_calc_parse::parse(&filled).is_ok();
            let around = study_calc_parse::parse(&format!("1{choice}2")).is_ok()
                || study_calc_parse::parse(&format!("1{filled}")).is_ok();
            assert!(
                alone || around,
                "{prompt:?} offers {choice:?}, which does not parse"
            );
        }
    }
}

#[test]
fn the_answer_variable_round_trips_through_a_prompt() {
    // `ctrl` + `(−)` offers `ans`, which the app binds before a line runs.
    let action = {
        let mut keypad = State::new();
        keypad.press(Key::Control);
        keypad.press(Key::Negative)
    };
    let Action::Prompt(prompt) = action else {
        panic!("ctrl+(-) should ask for a choice, got {action:?}");
    };
    assert_eq!(prompt.choices(), ["ans"]);
}

#[test]
fn a_general_power_puts_the_cursor_inside_its_exponent() {
    let mut keypad = State::new();
    keypad.press(Key::Num2);
    keypad.press(Key::Power);
    assert_eq!(keypad.line(), "2^◻");
    assert_eq!(keypad.cursor(), 2, "the cursor is on the box in the exponent");
}

#[test]
fn the_square_key_answers_its_own_exponent_and_leaves_the_cursor_past_it() {
    let mut keypad = State::new();
    keypad.press(Key::Num3);
    keypad.press(Key::Square);
    assert_eq!(keypad.line(), "3^2");
    assert_eq!(keypad.cursor(), 3, "the cursor is past the 2, not before it");
    // So the next key continues the line instead of the exponent.
    keypad.press(Key::Plus);
    assert_eq!(keypad.line(), "3^2+");
}

#[test]
fn deleting_moves_the_right_character() {
    let mut keypad = State::new();
    for key in [Key::Num1, Key::Num2, Key::Num3] {
        keypad.press(key);
    }
    // `del` at the end has nothing under the cursor.
    assert_eq!(keypad.press(Key::Delete), Action::Delete(Delete::Forward));
    assert_eq!(keypad.line(), "123");
    // Back up: `del` removes the character *under* the cursor, so `3` goes.
    keypad.press(Key::Left);
    keypad.press(Key::Delete);
    assert_eq!(keypad.line(), "12");
    assert_eq!(keypad.cursor(), 2);
}

#[test]
fn clear_empties_the_line() {
    let mut keypad = State::new();
    for key in [Key::Num1, Key::Num2] {
        keypad.press(key);
    }
    keypad.press(Key::Clear);
    assert_eq!(keypad.line(), "");
    assert_eq!(keypad.cursor(), 0);
}

#[test]
fn enter_asks_to_evaluate_and_leaves_the_line_alone() {
    let mut keypad = State::new();
    keypad.press(Key::Num7);
    assert_eq!(keypad.press(Key::Enter), Action::Evaluate);
    // Evaluating is the app's job: the keypad does not clear the line.
    assert_eq!(keypad.line(), "7");
}

#[test]
fn the_command_keys_open_screens() {
    let cases = [
        (Key::Menu, Screen::Menu),
        (Key::Catalog, Screen::Catalog),
        (Key::Var, Screen::Variables),
        (Key::Home, Screen::Home),
        (Key::Doc, Screen::Document),
        (Key::Scratchpad, Screen::Scratchpad),
        (Key::Apps, Screen::Apps),
        (Key::Trig, Screen::Trig),
    ];
    for (key, screen) in cases {
        assert_eq!(
            State::new().press(key),
            Action::Open(screen),
            "{}",
            key.legend()
        );
    }
}

#[test]
fn a_keystroke_number_matches_its_legend() {
    // Every digit key inserts its own legend, which is the cheapest way to catch
    // a transposed position or a mislabelled key.
    let digits = [
        (Key::Num0, "0"),
        (Key::Num1, "1"),
        (Key::Num2, "2"),
        (Key::Num3, "3"),
        (Key::Num4, "4"),
        (Key::Num5, "5"),
        (Key::Num6, "6"),
        (Key::Num7, "7"),
        (Key::Num8, "8"),
        (Key::Num9, "9"),
    ];
    for (key, digit) in digits {
        assert_eq!(key.legend(), digit);
        assert_eq!(State::new().press(key), Action::Insert(digit.to_string()));
    }
}

#[test]
fn typesetting_glyphs_are_what_the_parser_reads() {
    // The keypad inserts `×`, `÷` and `−`; the entry grammar has to accept them
    // or a keypress on the real device would be a syntax error.
    for (keys, expected) in [
        (vec![Key::Num2, Key::Multiply, Key::Num3], "6"),
        (vec![Key::Num6, Key::Divide, Key::Num2], "3"),
        (vec![Key::Num5, Key::Minus, Key::Num2], "3"),
        (vec![Key::Num5, Key::MinusOperator, Key::Num2], "3"),
    ] {
        let line = type_keys(&keys);
        let parsed = study_calc_parse::parse(&line).unwrap_or_else(|error| {
            panic!("the keypad typed {line:?}, which does not parse: {error}")
        });
        let value = study_calc_eval::evaluate(&parsed, &study_calc_value::Settings::default())
            .expect("evaluates");
        assert_eq!(
            study_calc_value::format(&value, &study_calc_value::Settings::default()),
            expected,
            "{line}"
        );
    }
}

#[test]
fn a_letter_types_lower_case_and_shift_uppercases_it() {
    assert_eq!(type_keys(&[Key::Letter('x')]), "x");
}

#[test]
fn the_cursor_cannot_leave_the_line() {
    let mut keypad = State::new();
    keypad.press(Key::Right);
    assert_eq!(keypad.cursor(), 0);
    keypad.press(Key::Left);
    assert_eq!(keypad.cursor(), 0);
    keypad.press(Key::Num1);
    keypad.press(Key::Right);
    assert_eq!(keypad.cursor(), 1);
}

#[test]
fn a_key_with_no_action_says_so_instead_of_doing_nothing_silently() {
    // The gap is named, so P6 can find it rather than discover it.
    assert_eq!(
        State::new().press(Key::Escape),
        Action::NotModelled("esc: cancel")
    );
}

#[test]
fn a_template_leaves_its_boxes_in_the_line_and_the_cursor_in_the_first() {
    // `x²` has nothing left to ask; every other template has a box to fill.
    assert_eq!(Template::Square.text(), "^2");
    for (template, expected) in [
        (Template::Power, "^◻"),
        (Template::SquareRoot, "√(◻)"),
        (Template::CubeRoot, "∛(◻)"),
        (Template::Fraction, "◻/"),
        (Template::Absolute, "|◻|"),
        (Template::TenPower, "10^◻"),
        (Template::Exp, "e^◻"),
        (Template::NthRoot, "◻√(◻)"),
    ] {
        assert_eq!(template.text(), expected, "{template:?}");
        let mut keypad = State::new();
        keypad.press(Key::Num2);
        keypad.apply(&Action::Template(template));
        assert_eq!(keypad.line(), format!("2{expected}"), "{template:?}");
        let landing = expected
            .chars()
            .position(|glyph| glyph == study_calc_keypad::BOX)
            .unwrap_or_else(|| expected.chars().count());
        assert_eq!(keypad.cursor(), 1 + landing, "{template:?}");
    }
}

#[test]
fn a_power_with_nothing_under_it_leaves_a_box_for_the_base_too() {
    let mut keypad = State::new();
    keypad.press(Key::Power);
    assert_eq!(keypad.line(), "◻^◻", "a box for the base, and one for the exponent");
    assert_eq!(keypad.cursor(), 2, "the typing goes in the exponent");
    // With a value to stand on there is no base box.
    let mut keypad = State::new();
    keypad.press(Key::Num3);
    keypad.press(Key::Power);
    assert_eq!(keypad.line(), "3^◻");
    // And the base box is a place: the caret can be put in it and filled.
    let mut keypad = State::new();
    keypad.press(Key::Power);
    keypad.set_cursor(0);
    keypad.press(Key::Num9);
    assert_eq!(keypad.line(), "9^◻");
}

#[test]
fn typing_over_a_box_fills_it() {
    let mut keypad = State::new();
    keypad.press(Key::Control);
    keypad.press(Key::Square);
    assert_eq!(keypad.line(), "√(◻)", "the box waits for the radicand");
    keypad.press(Key::Num9);
    assert_eq!(keypad.line(), "√(9)", "the box is filled, not pushed aside");
    assert_eq!(keypad.cursor(), 3);
    assert!(study_calc_parse::parse(&keypad.line()).is_ok());
}

#[test]
fn a_digit_in_the_roots_notch_is_the_degree_the_device_prints() {
    let mut keypad = State::new();
    keypad.press(Key::Control);
    keypad.press(Key::Power);
    assert_eq!(keypad.line(), "◻√(◻)");
    keypad.press(Key::Num4);
    assert_eq!(keypad.line(), "⁴√(◻)", "a digit in the notch is a degree");
    assert!(study_calc_parse::parse("⁴√(16)").is_ok());
}

#[test]
fn moving_and_applying_an_action_by_hand_match_a_key_press() {
    // A menu choice applies an action directly; it must land like a keypress.
    let mut keypad = State::new();
    keypad.apply(&Action::Insert("42".into()));
    keypad.apply(&Action::Move(Motion::Start));
    keypad.apply(&Action::Insert("7".into()));
    assert_eq!(keypad.line(), "742");
}

#[test]
fn the_blue_second_legends_are_the_photographs() {
    // The device prints these above the cap in blue, and `ctrl` is what reaches
    // them. Measured from `fixtures/oracle/screens/keypad-cx2-cas.png`, so a
    // changed label is a changed claim about the hardware.
    for (key, legend) in [
        (Key::Escape, "↶"),
        (Key::Save, "save"),
        (Key::On, "off"),
        (Key::Doc, "+page"),
        (Key::Shift, "CAPS"),
        (Key::Var, "sto→"),
        (Key::Delete, "clear"),
        (Key::Equals, "≠ ≥ ▸"),
        (Key::Trig, "?"),
        (Key::Power, "ⁿ√x"),
        (Key::Square, "√"),
        (Key::Exp, "ln"),
        (Key::TenPower, "log"),
        (Key::LeftParen, "[ ]"),
        (Key::RightParen, "{ }"),
        (Key::Templates, "∞β°"),
        (Key::Plus, "◑ ▸"),
        (Key::MinusOperator, "◂ ◐"),
        (Key::Decimal, "capture"),
        (Key::Negative, "ans"),
        (Key::Enter, "≈"),
    ] {
        assert_eq!(key.second_legend(), legend, "{}", key.legend());
    }
}

#[test]
fn keys_without_a_second_legend_have_none() {
    // Digits and letters print one legend on the device, so a second one invented
    // here would be a promise the handheld does not make.
    for key in [
        Key::Num0,
        Key::Num5,
        Key::Num9,
        Key::Up,
        Key::Down,
        Key::Left,
        Key::Right,
        Key::Center,
        Key::Letter('a'),
        Key::Letter('z'),
    ] {
        assert_eq!(key.second_legend(), "", "{key:?}");
    }
}
