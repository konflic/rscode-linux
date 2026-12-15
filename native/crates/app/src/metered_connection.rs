//! platform/meteredConnection on macOS, Linux and Windows: whether the OS reports the network path as metered, the native side of
//! meteredConnection.ts `getIsBrowserConnectionMetered`, and the `network.meteredConnection` setting over it.

use futures::channel::mpsc::UnboundedSender;

/// Chromium's `navigator.connection` on Linux reports no metered state either; as on macOS the OS decides:
/// NetworkManager's `Metered` (NMMetered) is `YES` or `GUESS_YES`. Sent first, then on every change.
pub fn watch(updates: UnboundedSender<bool>) {
    use futures::StreamExt;
    std::thread::spawn(move || {
        zbus::block_on(async {
            let Ok(system) = zbus::Connection::system().await else { return };
            let Ok(manager) = zbus::Proxy::new(&system, "org.freedesktop.NetworkManager", "/org/freedesktop/NetworkManager", "org.freedesktop.NetworkManager").await else { return };
            let is_metered = |metered: u32| matches!(metered, 1 | 3);
            if let Ok(metered) = manager.get_property::<u32>("Metered").await {
                drop(updates.unbounded_send(is_metered(metered)));
            }
            let mut changes = manager.receive_property_changed::<u32>("Metered").await;
            while let Some(change) = changes.next().await {
                let Ok(metered) = change.get().await else { continue };
                if updates.unbounded_send(is_metered(metered)).is_err() {
                    return;
                }
            }
        });
    });
}

/// `AbstractMeteredConnectionService`: `on` always, `off` never, `auto` (or any other value) the OS state.
pub fn is_metered(setting: Option<&str>, os_metered: bool) -> bool {
    setting == Some("on") || (setting != Some("off") && os_metered)
}

#[cfg(test)]
mod tests {
    use super::is_metered;

    #[test]
    fn the_setting_overrides_the_os() {
        assert!(is_metered(Some("on"), false));
        assert!(!is_metered(Some("off"), true));
        assert!(is_metered(Some("auto"), true));
        assert!(!is_metered(Some("auto"), false));
        assert!(is_metered(None, true));
    }
}
