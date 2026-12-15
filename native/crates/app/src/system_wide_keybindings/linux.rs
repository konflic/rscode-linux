//! Wayland global shortcuts are managed by the desktop portal.

use std::collections::HashMap;

use ashpd::desktop::Session;
use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
use futures::StreamExt as _;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender};

use super::{Candidate, ShortcutRegistry};

pub struct HotKeys {
    accelerators: HashMap<String, u32>,
    changes: UnboundedSender<HashMap<String, u32>>,
    next_id: u32,
}

impl HotKeys {
    pub fn new(presses: UnboundedSender<u32>) -> Self {
        Self::with_connection(zbus::Connection::session(), presses)
    }

    pub fn accelerator(&self, id: u32) -> Option<&str> {
        self.accelerators.iter().find(|(_, shortcut_id)| **shortcut_id == id).map(|(accelerator, _)| accelerator.as_str())
    }

    /// Binds each new set of accelerators on a thread that lives as long as the process.
    pub(super) fn with_connection(connection: impl Future<Output = zbus::Result<zbus::Connection>> + Send + 'static, presses: UnboundedSender<u32>) -> Self {
        let (changes, wanted) = futures::channel::mpsc::unbounded();
        std::thread::spawn(move || {
            futures::executor::block_on(async move {
                if let Err(error) = bind_portal_shortcuts(connection, wanted, presses).await {
                    eprintln!("[GlobalShortcuts] the GlobalShortcuts portal is not available: {error}");
                }
            })
        });
        Self { accelerators: HashMap::new(), changes, next_id: 1 }
    }
}

impl ShortcutRegistry for HotKeys {
    fn register(&mut self, binding: &Candidate) -> bool {
        self.accelerators.insert(binding.accelerator.clone(), self.next_id);
        self.next_id += 1;
        let _ = self.changes.unbounded_send(self.accelerators.clone());
        true
    }

    fn unregister(&mut self, accelerator: &str) {
        self.accelerators.remove(accelerator);
        let _ = self.changes.unbounded_send(self.accelerators.clone());
    }
}

/// `OnCommandsChanged` and `OnActivatedSignal`: a changed set closes the session and binds the set in a new one,
/// waiting for the previous bind (GNOME answers dialogs only in the order they were opened).
async fn bind_portal_shortcuts(connection: impl Future<Output = zbus::Result<zbus::Connection>>, mut wanted: UnboundedReceiver<HashMap<String, u32>>, presses: UnboundedSender<u32>) -> ashpd::Result<()> {
    let portal = GlobalShortcuts::with_connection(connection.await?).await?;
    // shortcut: activations are not matched to the current session's path (ashpd keeps it private), the ids are.
    let mut activated = std::pin::pin!(portal.receive_activated().await?.fuse());
    let mut session: Option<Session<GlobalShortcuts>> = None;
    let mut bound = HashMap::new();
    loop {
        futures::select! {
            accelerators = wanted.next() => {
                let Some(mut accelerators) = accelerators else { return Ok(()) };
                while let Ok(newer) = wanted.try_recv() {
                    accelerators = newer;
                }
                if accelerators.len() == bound.len() && accelerators.keys().all(|accelerator| bound.contains_key(accelerator)) {
                    bound = accelerators;
                    continue;
                }
                if let Some(old) = session.take() {
                    let _ = old.close().await;
                }
                bound.clear();
                if accelerators.is_empty() {
                    continue;
                }
                match bind_session(&portal, &accelerators).await {
                    Ok(new) => (session, bound) = (Some(new), accelerators),
                    Err(error) => eprintln!("[GlobalShortcuts] failed to bind shortcuts: {error}"),
                }
            }
            activation = activated.next() => {
                let Some(activation) = activation else { return Ok(()) };
                if let Some(id) = bound.get(activation.shortcut_id()) {
                    let _ = presses.unbounded_send(*id);
                }
            }
        }
    }
}

/// `CreateSession`, `OnListShortcuts` and `BindShortcuts`: the shortcuts the portal already stores are kept, and
/// the set is bound only when one of the accelerators is missing from them.
async fn bind_session(portal: &GlobalShortcuts, accelerators: &HashMap<String, u32>) -> ashpd::Result<Session<GlobalShortcuts>> {
    let session = portal.create_session(Default::default()).await?;
    let listed = portal.list_shortcuts(&session, Default::default()).await?.response()?;
    if accelerators.keys().all(|accelerator| listed.shortcuts().iter().any(|shortcut| shortcut.id() == accelerator)) {
        return Ok(session);
    }
    let mut shortcuts: Vec<NewShortcut> = listed.shortcuts().iter().filter(|shortcut| !accelerators.contains_key(shortcut.id())).map(|shortcut| NewShortcut::new(shortcut.id(), shortcut.description())).collect();
    for accelerator in accelerators.keys() {
        // Electron's command description; Electron 43 turns GlobalShortcutsPortalPreferredTrigger on.
        let description = format!("{} shortcut: {accelerator}", crate::product::name_short());
        shortcuts.push(NewShortcut::new(accelerator, description).preferred_trigger(xdg_trigger(accelerator).as_deref()));
    }
    portal.bind_shortcuts(&session, &shortcuts, None, Default::default()).await?.response()?;
    Ok(session)
}

/// xdg_shortcut.cc `AcceleratorToXdgShortcut`: none for a key the XDG shortcuts spec names differently.
pub(super) fn xdg_trigger(accelerator: &str) -> Option<String> {
    let mut parts: Vec<&str> = accelerator.split('+').collect();
    let key = match parts.pop()? {
        key if key.len() == 1 && key.chars().all(|char| char.is_ascii_alphanumeric()) => key.to_ascii_lowercase(),
        key if key.strip_prefix('F').and_then(|number| number.parse::<u8>().ok()).is_some_and(|number| (1..=12).contains(&number)) => key.into(),
        "," => "comma".into(),
        "." => "period".into(),
        "PageUp" => "Prior".into(),
        "PageDown" => "Next".into(),
        "Space" => "space".into(),
        "MediaStop" => "XF86AudioStop".into(),
        "MediaPlayPause" => "XF86AudioPlay".into(),
        key @ ("Home" | "End" | "Insert" | "Delete" | "Left" | "Up" | "Right" | "Down") => key.into(),
        _ => return None,
    };
    let mut trigger = Vec::new();
    // `getElectronAccelerator` names the Meta key `Super` on Linux.
    for (modifier, xdg) in [("Ctrl", "CTRL"), ("Alt", "ALT"), ("Shift", "SHIFT"), ("Super", "LOGO")] {
        if parts.contains(&modifier) {
            trigger.push(xdg.to_string());
        }
    }
    trigger.push(key);
    Some(trigger.join("+"))
}
