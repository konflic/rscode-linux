#![cfg(any(target_os = "linux", target_os = "freebsd"))]
mod fast;
mod linux;

pub use linux::{current_platform, linux_platform};

#[cfg(feature = "wayland")]
thread_local! {
    // The compositor supplies a keymap per seat. Keep the active map on the UI thread.
    static KEYMAP: std::cell::RefCell<Option<(xkbcommon::xkb::Keymap, u32)>> = const { std::cell::RefCell::new(None) };
}

/// Return the compositor's keymap and active layout group, if a keyboard has been attached.
#[cfg(feature = "wayland")]
pub fn wayland_keymap() -> Option<(xkbcommon::xkb::Keymap, u32)> {
    KEYMAP.with_borrow(Clone::clone)
}
