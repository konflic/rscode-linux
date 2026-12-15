use std::path::{Path, PathBuf};
use std::process::Command;

use super::*;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("code-gpui-shell-command-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn app_with_script(dir: &Path) -> PathBuf {
    let app_root = dir.join("RSCode-linux-x64/resources/app");
    std::fs::create_dir_all(shell_script(&app_root).parent().unwrap()).unwrap();
    std::fs::write(shell_script(&app_root), "#!/usr/bin/env bash\n").unwrap();
    app_root
}

#[test]
fn the_link_needs_the_apps_script() {
    let dir = temp_dir("missing");
    let error = shell_command_link(&dir, &dir.join("bin")).unwrap_err();
    assert_eq!(error, format!("Unable to find shell script in '{}'", shell_script(&dir).display()));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn install_links_the_command_to_the_apps_script() {
    let dir = temp_dir("install");
    let link = shell_command_link(&app_with_script(&dir), &dir.join("usr/local/bin")).unwrap();
    assert_eq!(link.source, dir.join("usr/local/bin").join(application_name()));
    assert!(!is_installed(&link).unwrap());

    // `ln -sf` replaces what is there.
    std::fs::create_dir_all(link.source.parent().unwrap()).unwrap();
    std::fs::write(&link.source, "an older command").unwrap();
    assert!(!is_installed(&link).unwrap());
    assert!(Command::new("/bin/sh").arg("-c").arg(install_script(&link)).status().unwrap().success());
    assert!(is_installed(&link).unwrap());
    assert_eq!(std::fs::read_link(&link.source).unwrap(), link.target);
    std::fs::remove_dir_all(&dir).unwrap();
}
