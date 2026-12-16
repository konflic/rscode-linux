//! Open the configured startup editor only when no editor was restored.

use std::path::{Path, PathBuf};

use gpui::{AppContext, Context, Window};
use serde_json::{Value, json};

use super::Workbench;

impl Workbench {
    pub(crate) fn open_startup_editor(&mut self, skip: bool, window: &mut Window, cx: &mut Context<Self>) {
        if skip || self.editors.active().is_some() {
            return;
        }
        let command = match self.setting("workbench.startupEditor").as_str() {
            Some("readme") => return self.open_readme(window, cx),
            Some("terminal") => "workbench.action.createTerminalEditor",
            Some("newUntitledFile") if self.workspace().is_none() => "workbench.action.files.newUntitledFile",
            _ => return,
        };
        drop(self.execute_command(command, Vec::new(), window, cx));
    }

    pub(super) fn open_readme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let folders: Vec<PathBuf> = self.workspace().map(|workspace| workspace.folders.iter().filter_map(|folder| folder.local_path()).map(Path::to_path_buf).collect()).unwrap_or_default();
        let readmes = cx.background_spawn(async move {
            let mut readmes = Vec::new();
            for folder in folders {
                let mut names: Vec<String> = std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
                names.sort();
                let name = names.iter().find(|name| name.to_lowercase() == "readme.md").or_else(|| names.iter().find(|name| name.to_lowercase().starts_with("readme")));
                readmes.extend(name.map(|name| folder.join(name)));
            }
            readmes
        });
        cx.spawn_in(window, async move |workbench, cx| {
            let readmes = readmes.await;
            let _ = workbench.update_in(cx, |workbench, window, cx| {
                if workbench.editors.active().is_some() {
                    return;
                }
                let (markdown, others): (Vec<PathBuf>, Vec<PathBuf>) = readmes.into_iter().partition(|readme| readme.to_string_lossy().to_lowercase().ends_with(".md"));
                if !markdown.is_empty() {
                    let uris: Vec<Value> = markdown.iter().map(|path| json!(crate::editor_history::file_uri_string(path))).collect();
                    drop(workbench.execute_command("markdown.showPreview", vec![Value::Null, Value::Array(uris), json!({ "locked": true })], window, cx));
                }
                for readme in others {
                    workbench.open_file(readme, true, window, cx);
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// startupPage.ts `run`: `workbench.startupEditor` `terminal` opens a terminal editor.
    #[gpui::test]
    fn the_terminal_startup_editor_opens_a_terminal_editor(cx: &mut gpui::TestAppContext) {
        let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
        let theme = crate::theme::load_theme(&[exthost::scan::scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap()], "Dark Modern").unwrap();
        let user = std::env::temp_dir().join(format!("code-gpui-startup-terminal-{}", std::process::id())).join("User");
        let settings = config::service::Settings::load(config::registry::Registry::with_extensions(&[]), user, None);
        let settings = std::sync::Arc::new(std::sync::Mutex::new(settings));
        let (workbench, cx) = cx.add_window_view(|_, cx| Workbench::new(theme, app_root, None, crate::languages::Languages::new(&[]), settings, crate::host_sync::HostSync::new(std::sync::mpsc::channel().0), cx));
        workbench.update_in(cx, |workbench, window, cx| {
            assert_eq!(workbench.setting("workbench.startupEditor"), "none");
            for old in ["welcomePage", "welcomePageInEmptyWorkbench"] {
                workbench.settings.lock().unwrap().update_value_derived("workbench.startupEditor", Some(&json!(old))).unwrap();
                workbench.open_startup_editor(false, window, cx);
                assert!(workbench.editors.active().is_none());
            }
            workbench.settings.lock().unwrap().update_value_derived("workbench.startupEditor", Some(&json!("terminal"))).unwrap();
            workbench.open_startup_editor(true, window, cx);
            assert!(workbench.editors.active().is_none());
            workbench.open_startup_editor(false, window, cx);
        });
        cx.run_until_parked();
        let scheme = workbench.read_with(cx, |workbench, _| workbench.editors.active().map(|editor| editor.document().scheme.clone()));
        assert_eq!(scheme.as_deref(), Some(super::super::terminal_editor::TERMINAL_EDITOR_SCHEME));
    }
}
