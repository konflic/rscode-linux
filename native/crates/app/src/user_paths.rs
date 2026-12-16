//! Linux user preferences and private application data. Migration runs before GPUI starts.
use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

pub fn data_dir(home: &Path) -> PathBuf {
    home.join(".rscode")
}

/// Explicit user data directories keep their own User folder.
pub fn settings_home(data: &Path) -> PathBuf {
    if let Some(home) = crate::home_dir().filter(|home| data == data_dir(home)) {
        return home.join(".vscode/User");
    }
    data.join("User")
}

pub fn initialize(home: &Path) -> io::Result<PathBuf> {
    let data = data_dir(home);
    let user = home.join(".vscode/User");
    fs::create_dir_all(&user)?;
    let marker = data.join("preferences-migrated-v1");
    if marker.is_file() {
        return Ok(data);
    }
    if !data.exists() {
        copy_missing(&home.join(".vsrustium"), &data)?;
    }
    fs::create_dir_all(&data)?;
    // Internal state, extension files and named profiles stay in place.
    for name in ["settings.json", "keybindings.json", "tasks.json", "mcp.json", "snippets", "prompts"] {
        copy_missing(&data.join("User").join(name), &user.join(name))?;
    }
    match fs::File::create_new(marker) {
        Ok(_) => Ok(data),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Ok(data),
        Err(error) => Err(error),
    }
}

fn copy_missing(source: &Path, target: &Path) -> io::Result<()> {
    let metadata = match fs::symlink_metadata(source) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if let Ok(existing) = fs::symlink_metadata(target) {
        if !existing.is_dir() || !metadata.is_dir() {
            return Ok(());
        }
    }
    if metadata.is_dir() {
        fs::create_dir_all(target)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            copy_missing(&entry.path(), &target.join(entry.file_name()))?;
        }
    } else if metadata.is_file() {
        let mut input = fs::File::open(source)?;
        let mut output = match fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(target) {
            Ok(output) => output,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => return Ok(()),
            Err(error) => return Err(error),
        };
        let result = io::copy(&mut input, &mut output).and_then(|_| output.set_permissions(metadata.permissions()));
        if let Err(error) = result {
            let _ = fs::remove_file(target);
            return Err(error);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_preferences_and_extensions_have_separate_roots() {
        let home = crate::home_dir().unwrap();
        let data = data_dir(&home);
        assert_eq!(settings_home(&data), home.join(".vscode/User"));
        assert_eq!(data.join("extensions"), home.join(".rscode/extensions"));
    }

    #[test]
    fn migration_keeps_existing_files_and_runs_once() {
        let home = std::env::temp_dir().join(format!("rscode-paths-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        let old = home.join(".rscode");
        let user = home.join(".vscode/User");
        for (path, text) in [
            (old.join("User/settings.json"), "old"),
            (old.join("User/keybindings.json"), "shortcuts"),
            (old.join("User/snippets/rust.json"), "snippets"),
            (old.join("User/profiles/a/settings.json"), "other"),
            (old.join("User/globalStorage/state.vscdb"), "state"),
            (old.join("extensions/extensions.json"), "rscode"),
            (home.join(".vscode/extensions/extensions.json"), "vscode"),
            (user.join("settings.json"), "new"),
        ] {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let data = initialize(&home).unwrap();
        assert_eq!(fs::read_to_string(user.join("settings.json")).unwrap(), "new");
        assert_eq!(fs::read_to_string(old.join("User/settings.json")).unwrap(), "old");
        assert_eq!(fs::read_to_string(user.join("keybindings.json")).unwrap(), "shortcuts");
        assert_eq!(fs::read_to_string(data.join("User/globalStorage/state.vscdb")).unwrap(), "state");
        assert_eq!(fs::read_to_string(user.join("snippets/rust.json")).unwrap(), "snippets");
        assert_eq!(data, old);
        assert!(!user.join("profiles").exists());
        assert!(!user.join("globalStorage").exists());
        assert_eq!(fs::read_to_string(data.join("extensions/extensions.json")).unwrap(), "rscode");
        assert_eq!(fs::read_to_string(home.join(".vscode/extensions/extensions.json")).unwrap(), "vscode");
        fs::remove_file(user.join("keybindings.json")).unwrap();
        initialize(&home).unwrap();
        assert!(!user.join("keybindings.json").exists());
        assert_eq!(settings_home(&home.join("custom")), home.join("custom/User"));
        fs::remove_dir_all(home).unwrap();
    }
}
