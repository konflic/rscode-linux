//! Show GTK dialogs with a verification checkbox.

mod linux;

use std::cell::Cell;

use futures::channel::oneshot;
use gpui::{App, PromptLevel, Window};

thread_local! {
    /// dialogMainService.ts's dialog queues: the native message boxes and file panels showing, all on the main thread.
    static OPEN_DIALOGS: Cell<usize> = const { Cell::new(0) };
}

/// A native dialog that `has_open_dialogs` counts until it is dropped.
pub struct OpenDialog(());

impl OpenDialog {
    pub fn new() -> Self {
        OPEN_DIALOGS.set(OPEN_DIALOGS.get() + 1);
        OpenDialog(())
    }
}

impl Drop for OpenDialog {
    fn drop(&mut self) {
        OPEN_DIALOGS.set(OPEN_DIALOGS.get() - 1);
    }
}

/// dialogMainService.ts `hasOpenDialogs`, the unattended restart's `app.dialogOpen`.
pub fn has_open_dialogs() -> bool {
    OPEN_DIALOGS.get() > 0
}

/// How a dialog answers while extension tests run (dialogService.ts `skipDialogs`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum InTests {
    /// `confirm`: confirmed without showing, the first button.
    Confirm,
    /// `prompt`, `input`, `info`, `warn`, `error`: refused, the receiver is cancelled.
    Refuse,
    /// A main process dialog, which upstream's skipDialogs does not reach.
    Show,
}

/// The pressed button's index (buttons in `massageMessageBoxOptions` order: primary first, cancel last) and
/// whether the checkbox, if any, was checked.
/// With `window.dialogStyle: custom` the workbench's custom dialog shows it instead (dialog.contribution.ts).
pub fn show_message_box(window: &Window, in_tests: InTests, level: PromptLevel, message: &str, detail: Option<&str>, buttons: &[&str], checkbox: Option<&str>, cx: &App) -> oneshot::Receiver<(usize, bool)> {
    show_message_box_with_checkbox(window, in_tests, level, message, detail, buttons, checkbox.map(|label| (label, false)), cx)
}

/// `show_message_box` with the checkbox's label and its state when the box opens.
pub fn show_message_box_with_checkbox(window: &Window, in_tests: InTests, level: PromptLevel, message: &str, detail: Option<&str>, buttons: &[&str], checkbox: Option<(&str, bool)>, cx: &App) -> oneshot::Receiver<(usize, bool)> {
    let (sender, receiver) = oneshot::channel();
    let x_window = crate::webview::gpui_x_window(window);
    let native_box = x_window.is_some();
    // Weak: the task waits on the custom dialog's answer, whose sender the workbench holds while the dialog is open.
    let workbench = crate::workbench::auxiliary_windows::window_workbench(window, cx).map(|workbench| workbench.downgrade());
    let (message, detail, checkbox) = (message.to_owned(), detail.map(str::to_owned), checkbox.map(|(label, checked)| (label.to_owned(), checked)));
    let buttons: Vec<String> = buttons.iter().map(|button| button.to_string()).collect();
    // Begun after this update returns: the sheet takes the key window and GPUI's handlers must not run re-entrantly,
    // and the workbench the caller updates can be read for its dialog style only then.
    cx.spawn(async move |cx| {
        let style = workbench.as_ref().and_then(|workbench| workbench.read_with(cx, |workbench, _| (workbench.skip_dialogs, workbench.uses_custom_dialogs())).ok());
        let (skip_dialogs, custom) = style.unwrap_or_default();
        if skip_dialogs && in_tests != InTests::Show {
            if in_tests == InTests::Confirm {
                let _ = sender.send((0, false));
            }
            return;
        }
        // Without GTK on X11 (a Wayland session) the custom dialog stands in for Electron's GTK message box.
        if let (true, Some(workbench)) = (custom || !native_box, workbench) {
            let Ok(answer) = workbench.update(cx, |workbench, cx| workbench.show_custom_message_box(level, message, detail, buttons, checkbox, cx)) else { return };
            if let Ok(answer) = answer.await {
                let _ = sender.send(answer);
            }
            return;
        }
        if let Some(x_window) = x_window {
            linux::show(x_window, level, &message, detail.as_deref(), &buttons, checkbox, sender);
        }
    })
    .detach();
    receiver
}
