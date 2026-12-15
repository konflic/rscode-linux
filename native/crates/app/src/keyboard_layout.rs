//! Translate the Linux keyboard layout into key events and DOM codes.

use serde_json::{Value, json};

mod linux;
pub use linux::{current_key_event, current_layout_info, current_raw_mapping, xkb_key_code};

/// A native key down: its DOM `code` and modifiers, as `StandardKeyboardEvent` reads them.
#[derive(Clone, Copy, Debug)]
pub struct KeyEvent {
    pub code: &'static str,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

/// `std::iscntrl` of macOS's libc (`iswcntrl` of Windows') on a UTF-16 unit: C0, DEL and C1.
#[cfg(test)]
fn is_control(character: char) -> bool {
    matches!(character, '\0'..='\x1f' | '\x7f'..='\u{9f}')
}

/// keybindingService.ts `_dumpDebugInfoJSON`, the text of Developer: Inspect Key Mappings (JSON).
pub fn dump_debug_info_json() -> String {
    stringify(&json!({ "layout": current_layout_info(), "rawMapping": current_raw_mapping() }))
}

/// keybindingService.ts `_dumpDebugInfo`, the text of Developer: Inspect Key Mappings: the layout, the keybindings
/// as the layout resolves them, the keyboard mapper's tables and the raw key map.
pub fn dump_debug_info(mapper_info: Option<String>, resolved_keybindings: &str) -> String {
    let mapper_info = mapper_info.unwrap_or_else(|| "FallbackKeyboardMapper dispatching on keyCode".into());
    let (layout, raw) = (stringify(&current_layout_info()), stringify(&current_raw_mapping()));
    format!("Layout info:\n{layout}\n\n{resolved_keybindings}\n\n{mapper_info}\n\nRaw mapping:\n{raw}")
}

/// `JSON.stringify(value, null, '\t')`.
fn stringify(value: &Value) -> String {
    let mut text = Vec::new();
    let mut serializer = serde_json::Serializer::with_formatter(&mut text, serde_json::ser::PrettyFormatter::with_indent(b"\t"));
    serde::Serialize::serialize(value, &mut serializer).expect("JSON values serialize");
    String::from_utf8(text).expect("serde_json writes UTF-8")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without an X display native-keymap gives no layout and an empty map; Xvfb starts with the `evdev` rules and
    /// the `us` layout.
    #[test]
    fn layout_and_raw_mapping_come_from_the_x_server() {
        if std::env::var_os("DISPLAY").is_none() {
            assert_eq!((current_layout_info(), current_raw_mapping()), (Value::Null, json!({})));
            return;
        }
        let layout = current_layout_info();
        assert_eq!((&layout["rules"], &layout["layout"], &layout["group"]), (&json!("evdev"), &json!("us"), &json!(0)));
        let mapping = current_raw_mapping();
        assert_eq!(mapping["KeyA"], json!({ "value": "a", "withShift": "A", "withAltGr": "a", "withShiftAltGr": "A", "withLevel5": "a", "withLevel3Level5": "a" }));
        assert_eq!(mapping["Digit1"]["withShift"], "!");
        assert_eq!(mapping["ShiftLeft"]["value"], "");
    }

    #[test]
    fn inspect_key_mappings_shows_the_scan_code_mapper_tables() {
        let mapper = crate::keyboard_mapper::KeyboardMapper::new(false, &crate::keyboard_mapper::tests::raw_mapping("mac_de_ch"), false);
        let text = dump_debug_info(Some(mapper.dump_debug_info()), "resolved");
        assert!(text.contains(&format!("\n\nresolved\n\n{}\n\nRaw mapping:\n", mapper.dump_debug_info())), "{text}");
        assert!(dump_debug_info(None, "resolved").contains("\n\nFallbackKeyboardMapper dispatching on keyCode\n\n"));
    }

    #[test]
    fn control_characters_are_left_out_as_iscntrl() {
        assert!(is_control('\r') && is_control('\x7f') && is_control('\u{85}'));
        assert!(!is_control(' ') && !is_control('a') && !is_control('\u{a0}'));
    }
}
