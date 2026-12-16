//! mainThreadStorage.ts with the ExtensionStorageService calls it makes: each extension's `globalState` is one
//! JSON string under its id in the global `state.vscdb`, its `workspaceState` the same in the workspace's.
//! Left out: `$acceptValue` for shared keys another window changed (the port has one window) and the
//! storage migration between extension ids.

use std::path::Path;
use std::sync::{Arc, Mutex};

use config::workspace::Workspace;
use serde_json::Value;
use storage::Storage;

use crate::rpc::{Arg, Reply};
use crate::session::{SessionPaths, workspace_id};

pub struct MainThreadStorage {
    /// StorageScope.PROFILE, which is the application storage in the default profile; the workbench keeps its
    /// own keys (the command history, the quick input position) in it too.
    pub profile: Arc<Mutex<Storage>>,
    /// StorageScope.WORKSPACE; the workbench keeps the editor history (`history.entries`) in it too.
    pub workspace: Arc<Mutex<Storage>>,
}

impl MainThreadStorage {
    /// Opens `state.vscdb` in the profile's `global` storage folder (`User/globalStorage` in the default profile)
    /// and `User/workspaceStorage/<id>/state.vscdb`, creating the folders. A window without a folder keeps its
    /// workspace state in memory.
    pub fn open(paths: &SessionPaths, global: &Path) -> std::io::Result<Self> {
        std::fs::create_dir_all(global)?;
        let workspace = match paths.workspace {
            Some(workspace) => Storage::open(&workspace_storage(paths.user_data, workspace)?),
            None => Storage::in_memory(),
        };
        let workspace = Arc::new(Mutex::new(workspace));
        Ok(MainThreadStorage { profile: Arc::new(Mutex::new(Storage::open(&global.join("state.vscdb")))), workspace })
    }

    pub fn in_memory() -> Self {
        MainThreadStorage { profile: Arc::new(Mutex::new(Storage::in_memory())), workspace: Arc::new(Mutex::new(Storage::in_memory())) }
    }

    pub fn serve(&mut self, method: &str, args: &[Arg]) -> Reply {
        let arg = |index: usize| match args.get(index) {
            Some(Arg::Json(value)) => value,
            _ => &Value::Null,
        };
        let shared = arg(0).as_bool() == Some(true);
        let mut profile = self.profile.lock().unwrap();
        let mut workspace = self.workspace.lock().unwrap();
        let storage = if shared { &mut *profile } else { &mut *workspace };
        match method {
            "$initializeExtensionStorage" => {
                let Some(extension_id) = arg(1).as_str() else { return Reply::Empty };
                storage.get(extension_id).map_or(Reply::Empty, |raw| Reply::Json(Value::String(raw.to_owned())))
            }
            "$setValue" => {
                let Some(extension_id) = arg(1).as_str() else { return Reply::Empty };
                match arg(2) {
                    Value::Null => storage.delete(extension_id),
                    state => storage.set(extension_id, state.to_string()),
                }
                Reply::Empty
            }
            "$registerExtensionStorageKeysToSync" => {
                let extension = arg(0);
                let Some(id) = extension["id"].as_str() else { return Reply::Empty };
                let id = id.to_lowercase();
                let key = format!("extensionKeys/{id}@{}", extension["version"].as_str().unwrap_or_default());
                profile.set(&key, arg(1).to_string());
                Reply::Empty
            }
            _ => Reply::Empty,
        }
    }
}

/// `generateUuid()`: a version 4 UUID.
pub fn generate_uuid() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the OS random source is readable");
    bytes[6] = bytes[6] & 0x0f | 0x40;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}

/// Upstream also writes `workspace.json` next to the database for its cleanup of stale workspace storage,
/// which the port does not have.
fn workspace_storage(user_data: &Path, workspace: &Workspace) -> std::io::Result<std::path::PathBuf> {
    let dir = user_data.join("User/workspaceStorage").join(workspace_id(workspace));
    std::fs::create_dir_all(&dir)?;
    Ok(dir.join("state.vscdb"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_with_no_arguments_does_not_panic() {
        let mut storage = MainThreadStorage::in_memory();
        // Each of these read an extension id out of an argument that an empty vector does not hold.
        assert_eq!(storage.serve("$setValue", &[]), Reply::Empty);
        assert_eq!(storage.serve("$initializeExtensionStorage", &[]), Reply::Empty);
        assert_eq!(storage.serve("$registerExtensionStorageKeysToSync", &[]), Reply::Empty);
    }
}
