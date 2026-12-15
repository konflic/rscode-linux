//! Popups shown beyond a window (`gpui::Deferred::beyond_window`) on Linux:
//! an `xdg_popup` per popup on Wayland ([`wayland`]).

#[cfg(feature = "wayland")]
pub(crate) mod wayland;
