//! Keep the English labels supplied by the workbench and extension manifests.

use std::borrow::Cow;

pub fn localize_key<'a>(_key: Option<&str>, english: &'a str) -> Cow<'a, str> {
    Cow::Borrowed(english)
}

pub use localize_key as localize_formatted;

pub fn localize_in<'a>(_scope: &str, english: &'a str) -> Cow<'a, str> {
    Cow::Borrowed(english)
}
