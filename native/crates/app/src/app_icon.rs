//! Linux uses the desktop entry for its window icon.

pub fn image(_look: &str, _dark: bool, _bundled: bool) -> Option<&'static [u8]> {
    None
}

/// The desktop file's icon, as package-linux installs it.
pub fn logo(_look: &str, _dark: bool) -> &'static [u8] {
    include_bytes!("../../../../port/AppIcon.png")
}

pub fn set(_image: Option<&[u8]>) {}
