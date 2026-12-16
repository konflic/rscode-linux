//! Block quote colors from baseColors.ts.

use super::ColorValue::{self, *};

pub(super) fn quote_default(key: &str) -> Option<[ColorValue; 4]> {
    Some(match key {
        "textBlockQuote.background" => [Hex("#222222"), Hex("#f2f2f2"), None, Hex("#F2F2F2")],
        "textBlockQuote.border" => [Hex("#007acc80"), Hex("#007acc80"), Hex("#ffffff"), Hex("#292929")],
        _ => return Option::None,
    })
}
