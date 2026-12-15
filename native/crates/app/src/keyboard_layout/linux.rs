//! Read the Wayland seat's keymap without opening a second display connection.

use serde_json::{json, Value};
use xkbcommon::xkb as xkbc;

use super::KeyEvent;

pub fn current_key_event() -> Option<KeyEvent> {
    None
}

pub fn current_layout_info() -> Value {
    let Some((keymap, group)) = gpui_platform_linux::wayland_keymap() else {
        return Value::Null;
    };
    let layouts = keymap.layouts().map(|name| if name == "English (US)" { "us" } else { name }).collect::<Vec<_>>();
    json!({ "layout": layouts.join(","), "group": group })
}

pub fn current_raw_mapping() -> Value {
    let Some((keymap, group)) = gpui_platform_linux::wayland_keymap() else {
        return json!({});
    };
    raw_mapping(&keymap, group)
}

fn raw_mapping(keymap: &xkbc::Keymap, group: u32) -> Value {
    let mut result = serde_json::Map::new();
    let mut state = xkbc::State::new(keymap);
    let (level3, level5) = level_modifiers(keymap);
    let shift = 1 << 0;
    for (code, keycode) in XKB_KEY_CODES {
        let mut character = |mods: u32| {
            state.update_mask(mods, 0, 0, 0, 0, group);
            let utf32 = xkbc::keysym_to_utf32(state.key_get_one_sym(keycode.into()));
            // Chromium's `GetUnicodeCharacterFromXKeySym` returns one UTF-16 unit.
            char::from_u32(utf32).filter(|_| utf32 != 0 && utf32 <= 0xFFFF).map(String::from).unwrap_or_default()
        };
        result.insert(
            code.to_string(),
            json!({
                "value": character(0),
                "withShift": character(shift),
                "withAltGr": character(level3),
                "withShiftAltGr": character(shift | level3),
                "withLevel5": character(level5),
                "withLevel3Level5": character(level3 | level5),
            }),
        );
    }
    Value::Object(result)
}

/// Resolve the modifier masks from the actual layout, including remapped AltGr keys.
fn level_modifiers(keymap: &xkbc::Keymap) -> (u32, u32) {
    let (mut level3, mut level5) = (0, 0);
    keymap.key_for_each(|map, key| {
        let mask = match map.key_get_syms_by_level(key, 0, 0).first().map(|sym| sym.raw()) {
            Some(xkbc::keysyms::KEY_ISO_Level3_Shift) => &mut level3,
            Some(xkbc::keysyms::KEY_ISO_Level5_Shift) => &mut level5,
            _ => return,
        };
        let mut state = xkbc::State::new(map);
        state.update_key(key, xkbc::KeyDirection::Down);
        *mask = state.serialize_mods(xkbc::STATE_MODS_DEPRESSED);
    });
    (level3, level5)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wayland_mapping_follows_the_active_group_and_altgr() {
        let context = xkbc::Context::new(xkbc::CONTEXT_NO_FLAGS);
        let map = xkbc::Keymap::new_from_names(&context, "evdev", "pc105", "us,de", "", None, xkbc::KEYMAP_COMPILE_NO_FLAGS).unwrap();
        let us = raw_mapping(&map, 0);
        let de = raw_mapping(&map, 1);
        assert_eq!(us["KeyY"]["value"], "y");
        assert_eq!(de["KeyY"]["value"], "z");
        assert_eq!(us["Digit1"]["withShift"], "!");
        assert_eq!(de["KeyQ"]["withAltGr"], "@");
    }
}

/// Chromium's `dom_code_data.inc` DOM codes with their XKB keycodes, native-keymap's `usb_keycode_map` on Linux.
const XKB_KEY_CODES: [(&str, u32); 183] = [
    ("PrivacyScreenToggle", 641), ("MicrophoneMuteToggle", 256), ("KeyboardBacklightToggle", 236), ("Sleep", 150), ("WakeUp", 151), ("DisplayToggleIntExt", 235), ("KeyA", 38),
    ("KeyB", 56), ("KeyC", 54), ("KeyD", 40), ("KeyE", 26), ("KeyF", 41), ("KeyG", 42), ("KeyH", 43),
    ("KeyI", 31), ("KeyJ", 44), ("KeyK", 45), ("KeyL", 46), ("KeyM", 58), ("KeyN", 57), ("KeyO", 32),
    ("KeyP", 33), ("KeyQ", 24), ("KeyR", 27), ("KeyS", 39), ("KeyT", 28), ("KeyU", 30), ("KeyV", 55),
    ("KeyW", 25), ("KeyX", 53), ("KeyY", 29), ("KeyZ", 52), ("Digit1", 10), ("Digit2", 11), ("Digit3", 12),
    ("Digit4", 13), ("Digit5", 14), ("Digit6", 15), ("Digit7", 16), ("Digit8", 17), ("Digit9", 18), ("Digit0", 19),
    ("Enter", 36), ("Escape", 9), ("Backspace", 22), ("Tab", 23), ("Space", 65), ("Minus", 20), ("Equal", 21),
    ("BracketLeft", 34), ("BracketRight", 35), ("Backslash", 51), ("Semicolon", 47), ("Quote", 48), ("Backquote", 49), ("Comma", 59),
    ("Period", 60), ("Slash", 61), ("CapsLock", 66), ("F1", 67), ("F2", 68), ("F3", 69), ("F4", 70),
    ("F5", 71), ("F6", 72), ("F7", 73), ("F8", 74), ("F9", 75), ("F10", 76), ("F11", 95),
    ("F12", 96), ("PrintScreen", 107), ("ScrollLock", 78), ("Pause", 127), ("Insert", 118), ("Home", 110), ("PageUp", 112),
    ("Delete", 119), ("End", 115), ("PageDown", 117), ("ArrowRight", 114), ("ArrowLeft", 113), ("ArrowDown", 116), ("ArrowUp", 111),
    ("NumLock", 77), ("NumpadDivide", 106), ("NumpadMultiply", 63), ("NumpadSubtract", 82), ("NumpadAdd", 86), ("NumpadEnter", 104), ("Numpad1", 87),
    ("Numpad2", 88), ("Numpad3", 89), ("Numpad4", 83), ("Numpad5", 84), ("Numpad6", 85), ("Numpad7", 79), ("Numpad8", 80),
    ("Numpad9", 81), ("Numpad0", 90), ("NumpadDecimal", 91), ("IntlBackslash", 94), ("ContextMenu", 135), ("Power", 124), ("NumpadEqual", 125),
    ("F13", 191), ("F14", 192), ("F15", 193), ("F16", 194), ("F17", 195), ("F18", 196), ("F19", 197),
    ("F20", 198), ("F21", 199), ("F22", 200), ("F23", 201), ("F24", 202), ("Open", 142), ("Help", 146),
    ("Select", 140), ("Again", 137), ("Undo", 139), ("Cut", 145), ("Copy", 141), ("Paste", 143), ("Find", 144),
    ("AudioVolumeMute", 121), ("AudioVolumeUp", 123), ("AudioVolumeDown", 122), ("NumpadComma", 129), ("IntlRo", 97), ("KanaMode", 101), ("IntlYen", 132),
    ("Convert", 100), ("NonConvert", 102), ("Lang1", 130), ("Lang2", 131), ("Lang3", 98), ("Lang4", 99), ("Lang5", 93),
    ("NumpadParenLeft", 187), ("NumpadParenRight", 188), ("ControlLeft", 37), ("ShiftLeft", 50), ("AltLeft", 64), ("MetaLeft", 133), ("ControlRight", 105),
    ("ShiftRight", 62), ("AltRight", 108), ("MetaRight", 134), ("BrightnessUp", 233), ("BrightnessDown", 232), ("MediaPlay", 215), ("MediaPause", 209),
    ("MediaRecord", 175), ("MediaFastForward", 216), ("MediaRewind", 176), ("MediaTrackNext", 171), ("MediaTrackPrevious", 173), ("MediaStop", 174), ("Eject", 169),
    ("MediaPlayPause", 172), ("MediaSelect", 179), ("LaunchMail", 163), ("LaunchApp2", 148), ("LaunchApp1", 152), ("LaunchControlPanel", 587), ("SelectTask", 588),
    ("LaunchScreenSaver", 589), ("LaunchAssistant", 591), ("BrowserSearch", 225), ("BrowserHome", 180), ("BrowserBack", 166), ("BrowserForward", 167), ("BrowserStop", 136),
    ("BrowserRefresh", 181), ("BrowserFavorites", 164), ("ZoomToggle", 380), ("MailReply", 240), ("MailForward", 241), ("MailSend", 239), ("KeyboardLayoutSelect", 592),
    ("ShowAllWindows", 128),
];
