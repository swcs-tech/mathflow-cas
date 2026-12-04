# Numpad operator keys produce no key event, and cannot be bound

**nsh 0.8.0** · Windows backend · Rust-only app (`AppSource::Rust`, `app_window()`)

## Summary

`VK_ADD` (0x6B), `VK_SUBTRACT` (0x6D), `VK_MULTIPLY` (0x6A) and `VK_DIVIDE` (0x6F) — the
numpad's `+ - * /` — do nothing in an NSH app. The numpad's *digits* work fine.

Two separate problems, both on the same keys:

1. **A binding can never name them.** `Key` has no keypad-operator variant;
   `Key::from_virtual_key` covers `0x60..=0x69` and stops.
2. **Even a raw `on_key_down` listener never hears them**, so there is no way to
   work around (1) in app code.

I may well be holding (2) wrong — that is the main thing I am asking about. Details and
measurements below.

## Version / setup

- `nsh-core`, `nsh-base`, `nsh-platform-windows` all `0.8.0`, pinned, `Cargo.lock` committed.
- Windows 11, `x86_64-pc-windows-msvc`, Rust 1.99.1.
- App is pure Rust: `platform::AppSource::Rust(platform::Root::of::<App>())`, and the UI
  is `app_window().id("study-calc").content(|| view()...)`.
- Keyboard bindings are registered with the ambient `on_key(keystroke, handler)` helper,
  using US-layout spellings (`"shift+="`, `"shift+8"`, `"3"`, ...).

## (1) The binding layer

`nsh_core::keymap::Key::from_virtual_key` maps the numpad digits but not the operators:

```rust
// nsh-core-0.8.0/src/keymap.rs:118-121
0x30..=0x39 => Key::Char(char::from(vk as u8)),
0x41..=0x5A => Key::Char(char::from(vk as u8).to_ascii_lowercase()),
// The keypad's digits.
0x60..=0x69 => Key::Char(char::from(b'0' + (vk - 0x60) as u8)),
0x70..=0x87 => Key::F((vk - 0x6F) as u8),
```

`0x6A`–`0x6F` fall through to the `OEM_KEYS` lookup and get `None`.

And even if they did map, `Keystroke::parse_key` has no spelling that could reach them —
it accepts `NAMED`, `f1..f24` and single US-layout characters only, and
`NumpadAdd`/`NumpadMultiply` etc. are not in `NAMED`.

That is understandable if the intended answer is "use the main keyboard's keys", but it
means an app **cannot** bind the numpad operators at all, on any layout — they are
physical keys on every full-size keyboard and they are not characters.

## (2) The raw listener — this is what I would like checked

`KeyEvent::code` *does* carry the right value; the Windows backend builds it from the
scan-code table:

```rust
// nsh-platform-windows-0.8.0/src/keyboard.rs:777, 796, 800, 805, 848
0x0037 => "NumpadMultiply",
0x004A => "NumpadSubtract",
0x004E => "NumpadAdd",
0x0053 => "NumpadDecimal",
0xE035 => "NumpadDivide",
```

So the data exists at the event level. What I cannot make work is *receiving* it.

`press` in the Windows backend (nsh-platform-windows-0.8.0/src/keyboard.rs:911) routes a
key to:

- the focused custom view (`key_target` → `focused_in`, line 276), otherwise
- the window's root view.

My app has no focusable view holding the keyboard most of the time, so keys should reach
the root. My window's content root is:

```rust
app_window().id("study-calc").content(move || {
    view()
        .on_key_down(|event: &KeyEvent| { /* I want event.code here */ })
        .w_full()
        .h_full()
        // ... children
})
```

**Measured: that listener receives nothing.** Typing digits into the app keeps working the
whole time (the ambient `on_key` bindings fire), so the keys are reaching the app — the
listener just is not on the path.

I assume the reason is `Keymap::key_path` (nsh-core-0.8.0/src/core/components.rs:6251) and
`sync_key_contents` (nsh-core-0.8.0/src/core/overlay.rs:568): the walk starts from the
node the window is mounted at, and `key_content` is only published when the *declarative*
start node differs from the mount key and has listener interest
(`logical_key_interest`). The view returned by an `app_window()` content closure is not
the mount key, so the listener is off-path and, because `listens()` (which only walks
*upward* from the target) is false, the backend does not even build a key event for it.

**Trying to force it makes things worse.** Adding `capture_keys(KeyCapture::All)` to that
same root makes the root the key target — and then **every** keystroke is captured and
consumed, so the app's ordinary typing stops entirely. The listener still received nothing
in my test, which suggests I also misread how the capture decision and the notification
interact, but the "typing stops" half was unambiguous.

## What I would like to know

1. **Is `on_key_down` on the view returned by an `app_window()` content closure supposed
   to fire** when nothing is focused? If yes, what am I missing to get it on the path? If
   no, what is the intended place to observe raw keys in a Rust-only app?
2. **Is `capture_keys(...)` the only way to become the key target?** It captures — which
   is the opposite of "observe and let normal handling continue". Is there a supported
   "observe, do not consume" position?
3. **Is a focusable leaf that owns the keyboard and forwards `event.code` the right
   shape** for this, or is that fighting the design? (The app is a calculator with a
   custom-drawn keypad, so it has no text input wanting the keyboard; a focusable
   full-window surface that reads raw codes and dispatches would be acceptable if that is
   the supported pattern — I just want to know before building it.)
4. Related: **would a `Key` variant for the keypad's operators** (`NumpadAdd`/`Subtract`/
   `Multiply`/`Divide`/`Decimal`) plus a `NAMED` spelling (`"numpadadd"`?) be a welcome
   PR? The four `code` strings already exist in the Windows backend, so the mapping table
   is easy; the question is whether adding variants to the public `Key` enum is something
   you would consider now or after 1.0.

## Minimal reproduction

Any Rust-only NSH 0.8 app: put `on_key_down` on the window content root, log `event.code`,
and press numpad `+` with the pointer over the window and no view focused. Main-keyboard
`+` (Shift+`=`) fires the ambient bindings; numpad `+` produces nothing at all.

If it helps, I can put a ~40-line repo together that shows all of the above — say the word
and I will.

## Why it matters (context, not an argument)

I am writing a TI-Nspire-alike calculator. Its own keyboard has one `+` key; a desktop user
reaching for the numpad's `+` is the obvious thing to support, and today that keystroke is
silently dropped. Not a blocker — the main keyboard works — but it is the sort of gap that
is invisible until someone tries it.

Thanks for NSH; the Rust-only path has been a pleasure to build against.
