//! Manage the per-user Linux command link under ~/.local/bin.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

use gpui::{AsyncWindowContext, PromptLevel};

use super::Workbench;
use crate::commands::Outcome;
use crate::dialog::{self, InTests};
use crate::product;

impl Workbench {
    pub(super) fn register_shell_command_commands(&mut self) {
        self.commands.register("workbench.action.installCommandLine", |workbench, _, window, cx| {
            let link = shell_command_link(&workbench.app_root, &command_folder());
            cx.spawn_in(window, async move |_, cx| {
                let installed = match link {
                    Ok(link) => install_shell_command(&link, cx).await,
                    Err(error) => Err(error),
                };
                report(installed, "successfully installed in PATH", cx);
            })
            .detach();
            Outcome::done()
        });
        self.commands.register("workbench.action.uninstallCommandLine", |workbench, _, window, cx| {
            let link = shell_command_link(&workbench.app_root, &command_folder());
            cx.spawn_in(window, async move |_, cx| {
                let uninstalled = match link {
                    Ok(link) => uninstall_shell_command(&link, cx).await,
                    Err(error) => Err(error),
                };
                report(uninstalled, "successfully uninstalled from PATH", cx);
            })
            .detach();
            Outcome::done()
        });
    }
}

/// `getShellCommandLink`: `source` is the command in PATH, `target` the app's script.
#[derive(Debug)]
struct ShellCommandLink {
    source: PathBuf,
    target: PathBuf,
}

fn application_name() -> &'static str {
    product::get("applicationName").as_str().expect("product.json has applicationName")
}

fn shell_command_link(app_root: &Path, bin: &Path) -> Result<ShellCommandLink, String> {
    let target = shell_script(app_root);
    if !target.exists() {
        return Err(format!("Unable to find shell script in '{}'", target.display()));
    }
    Ok(ShellCommandLink { source: bin.join(application_name()), target })
}

/// package-linux writes `bin/<applicationName>` beside `resources/app`, as VS Code's Linux archive.
fn shell_script(app_root: &Path) -> PathBuf {
    app_root.ancestors().nth(2).unwrap_or(app_root).join("bin").join(application_name())
}

/// The folder in PATH the command goes to: on Linux the user's own, which needs no privileges and which the
/// desktop file's `Exec=<applicationName>` finds.
fn command_folder() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/bin")
}

async fn install_shell_command(link: &ShellCommandLink, _cx: &mut AsyncWindowContext) -> Result<bool, String> {
    if is_installed(link).map_err(|error| error.to_string())? {
        return Ok(true);
    }
    let installed = Command::new("/bin/sh").arg("-c").arg(install_script(link)).status().is_ok_and(|status| status.success());
    installed.then_some(true).ok_or_else(|| format!("Unable to install the shell command '{}'.", link.source.display()))
}

async fn uninstall_shell_command(link: &ShellCommandLink, _cx: &mut AsyncWindowContext) -> Result<bool, String> {
    match std::fs::remove_file(&link.source) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(true),
        Err(error) => Err(error.to_string()),
    }
}

/// `source` is a symbolic link resolving to `target`.
fn is_installed(link: &ShellCommandLink) -> std::io::Result<bool> {
    match std::fs::symlink_metadata(&link.source) {
        Ok(metadata) => Ok(metadata.is_symlink() && std::fs::canonicalize(&link.source).ok() == std::fs::canonicalize(&link.target).ok()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn install_script(link: &ShellCommandLink) -> String {
    let bin = link.source.parent().expect("the command is in a folder");
    format!("mkdir -p {} && ln -sf {} {}", shell_quote(bin), shell_quote(&link.target), shell_quote(&link.source))
}

/// installActions.ts: `dialogService.info` on success, `dialogService.error` on failure, nothing on cancel.
fn report(result: Result<bool, String>, done: &str, cx: &mut AsyncWindowContext) {
    let (level, message) = match result {
        Ok(false) => return,
        Ok(true) => (PromptLevel::Info, format!("Shell command '{}' {done}.", application_name())),
        Err(error) => (PromptLevel::Critical, error),
    };
    let _ = cx.update(|window, cx| drop(dialog::show_message_box(window, InTests::Refuse, level, &message, None, &["OK"], None, cx)));
}

fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests;
