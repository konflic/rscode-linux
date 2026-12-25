//! Manual checks for this fork's stable Debian package. All I/O runs on the background executor.
use std::io::Read;
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, bail, ensure};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::{RELEASE_REPOSITORY, Update};

fn newer(version: &str, installed: &str) -> anyhow::Result<bool> {
    let status = Command::new("/usr/bin/dpkg").args(["--compare-versions", version, "gt", installed]).status()?;
    match status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => bail!("Could not compare package versions."),
    }
}

fn candidate(release: &Value, installed: &str) -> anyhow::Result<Option<Update>> {
    ensure!(release["draft"] == false && release["prerelease"] == false, "Expected a stable public release.");
    let tag = release["tag_name"].as_str().context("Missing release tag")?;
    ensure!(!tag.is_empty() && !matches!(tag, "." | "..") && !tag.chars().any(char::is_control), "Invalid release tag.");
    // Tags identify releases; the package determines its version, independently of release naming conventions.
    let mut packages = release["assets"].as_array().into_iter().flatten().filter_map(|asset| {
        if asset["state"] != "uploaded" { return None; }
        let file = asset["name"].as_str()?;
        let version = file.strip_prefix("rscode_")?.strip_suffix("_amd64.deb")?;
        Some((asset, file, version))
    });
    let (asset, file, version) = packages.next().context("The release has no amd64 package yet.")?;
    ensure!(packages.next().is_none(), "The release has multiple amd64 packages; expected one.");
    let validation = Command::new("/usr/bin/dpkg").args(["--validate-version", version]).output().context("Could not validate the Debian package version")?;
    ensure!(validation.status.success(), "Invalid Debian package version: {version}");
    if !newer(version, installed)? {
        return Ok(None);
    }
    let hash = asset["digest"].as_str().and_then(|s| s.strip_prefix("sha256:")).context("GitHub has no SHA-256 digest for this package.")?;
    ensure!(hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()), "Invalid package digest.");
    // Encode both as individual path segments, so a tag cannot change the URL's host, query or path structure.
    // Never follow a URL from a release description or asset metadata.
    let mut url = url::Url::parse(&format!("https://github.com/{RELEASE_REPOSITORY}/releases/download/"))?;
    url.path_segments_mut().expect("GitHub is a hierarchical URL").pop_if_empty().push(tag).push(file);
    let url = url.as_str().replace('+', "%2B");
    let timestamp = release["published_at"].as_str().and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok()).map_or(0, |d| d.timestamp_millis());
    Ok(Some(Update { version: tag.into(), product_version: version.into(), timestamp, url, sha256hash: hash.to_ascii_lowercase() }))
}

pub(super) fn check(installed: &str) -> anyhow::Result<Option<Update>> {
    let (status, body) = super::fetch_feed(&format!("https://api.github.com/repos/{RELEASE_REPOSITORY}/releases/latest"))?;
    match status {
        404 => Ok(None),
        200 => candidate(&serde_json::from_slice(&body)?, installed),
        _ => bail!("GitHub could not check for updates (HTTP {status})."),
    }
}

fn verify(path: &Path, update: &Update) -> anyhow::Result<()> {
    let mut sha = Sha256::new();
    let mut file = std::fs::File::open(path)?;
    let mut buf = [0; 65536];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 { break; }
        sha.update(&buf[..n]);
    }
    ensure!(sha.finalize().iter().map(|byte| format!("{byte:02x}")).collect::<String>() == update.sha256hash, "The package does not match GitHub's SHA-256 digest.");
    for (field, expected) in [("Package", "rscode"), ("Architecture", "amd64"), ("Version", update.product_version.as_str())] {
        let result = Command::new("/usr/bin/dpkg-deb").arg("--field").arg(path).arg(field).output()?;
        ensure!(result.status.success() && std::str::from_utf8(&result.stdout)?.trim() == expected, "Unexpected package {field}.");
    }
    Ok(())
}

pub(super) fn install(update: &Update) -> anyhow::Result<()> {
    let dir = Path::new("/tmp").join(format!("rscode-update-{:016x}", getrandom::u64().map_err(|_| anyhow::anyhow!("No system randomness"))?));
    std::fs::DirBuilder::new().mode(0o700).create(&dir)?;
    let path = dir.join("rscode.deb");
    let result = (|| {
        let status = Command::new(super::CURL)
            .args(["-q", "-fsSL", "--proto", "=https", "--max-time", "300", "--max-filesize", "536870912", "-o"])
            .arg(&path).arg(&update.url).status()?;
        ensure!(status.success(), "The update download failed.");
        verify(&path, update)?;
        // Only the system package manager runs with elevated privileges, after desktop authorization.
        let status = Command::new("/usr/bin/pkexec").args(["/usr/bin/apt-get", "--no-remove", "--no-install-recommends", "-y", "install"])
            .arg(&path).status().context("Could not start desktop authorization")?;
        ensure!(status.success(), "Installation was canceled or APT could not install the package.");
        Ok(())
    })();
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_dir(dir);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn release() -> Value {
        json!({"tag_name":"v1.150.0.1+privacy10", "draft":false, "prerelease":false,
          "assets":[{"state":"uploaded","name":"rscode_1.150.0.1+privacy10_amd64.deb","digest":format!("sha256:{}", "ab".repeat(32))}]})
    }

    #[test]
    fn only_a_newer_stable_deb_is_offered() {
        let current = "1.150.0.1+privacy2";
        let mut feed = release();
        feed["assets"][0]["browser_download_url"] = json!("https://example.invalid/another.deb");
        let update = candidate(&feed, current).unwrap().unwrap();
        assert_eq!(update.url, "https://github.com/konflic/rscode-linux/releases/download/v1.150.0.1%2Bprivacy10/rscode_1.150.0.1%2Bprivacy10_amd64.deb");
        assert!(candidate(&release(), &update.product_version).unwrap().is_none());
        assert!(candidate(&release(), "1.150.0.1+privacy11").unwrap().is_none());
        for key in ["draft", "prerelease"] {
            let mut other = release();
            other[key] = json!(true);
            assert!(candidate(&other, current).is_err());
        }
        let mut bad = release();
        bad["assets"][0]["digest"] = json!("sha256:bad");
        assert!(candidate(&bad, current).is_err());
        bad = release();
        bad["assets"][0]["name"] = json!("another.deb");
        assert!(candidate(&bad, current).is_err());
        bad = release();
        bad["tag_name"] = json!("..");
        assert!(candidate(&bad, current).is_err());
    }

    #[test]
    fn fork_revisions_upgrade_legacy_packages_and_compare_numerically() {
        let mut feed = release();
        let set_version = |feed: &mut Value, version: &str| {
            feed["tag_name"] = json!(format!("v{version}"));
            feed["assets"][0]["name"] = json!(format!("rscode_{version}_amd64.deb"));
        };
        set_version(&mut feed, "1.151.0.5.1-privacy");
        let update = candidate(&feed, "1.151.0.1+privacy7").unwrap().unwrap();
        assert_eq!(update.product_version, "1.151.0.5.1-privacy");
        assert_eq!(update.url, "https://github.com/konflic/rscode-linux/releases/download/v1.151.0.5.1-privacy/rscode_1.151.0.5.1-privacy_amd64.deb");
        assert!(candidate(&feed, &update.product_version).unwrap().is_none());
        set_version(&mut feed, "1.151.0.5.10-privacy");
        assert!(candidate(&feed, "1.151.0.5.2-privacy").unwrap().is_some());
        for invalid in ["1.151.0.5.1-privacy/redirect", "", "latest", "1.0 bad", "-1.0"] {
            set_version(&mut feed, invalid);
            assert!(candidate(&feed, "1.151.0.1+privacy7").is_err());
        }
    }

    #[test]
    fn package_versions_are_independent_of_tag_prefix_suffix_and_component_count() {
        let mut feed = release();
        for (tag, version) in [
            ("v2.0", "2.0"),
            ("2.1", "2.1-2"),
            ("linux-stable", "2026.12.25+linux.1"),
            ("release/next", "2:1.0~rc1-1"),
            ("v1.151.0.5.1-privacy", "1.151.0.5.1-preview"),
            ("another-name", "1.151.0.5-privacy"),
        ] {
            feed["tag_name"] = json!(tag);
            feed["assets"][0]["name"] = json!(format!("rscode_{version}_amd64.deb"));
            let update = candidate(&feed, "1.0").unwrap().unwrap();
            assert_eq!(update.version, tag);
            assert_eq!(update.product_version, version);
            assert!(candidate(&feed, version).unwrap().is_none());
        }
        feed["assets"][0]["name"] = json!("rscode_2.0~rc1-1_amd64.deb");
        assert!(candidate(&feed, "2.0-1").unwrap().is_none(), "Debian ordering prevents a downgrade");
    }

    #[test]
    fn release_tags_cannot_redirect_downloads_outside_the_repository() {
        let mut feed = release();
        feed["tag_name"] = json!("linux/next?source=other#part%2F");
        feed["assets"][0]["browser_download_url"] = json!("https://example.invalid/rscode.deb");
        let update = candidate(&feed, "1.0").unwrap().unwrap();
        assert_eq!(update.url, "https://github.com/konflic/rscode-linux/releases/download/linux%2Fnext%3Fsource=other%23part%252F/rscode_1.150.0.1%2Bprivacy10_amd64.deb");
        for invalid in ["", ".", "..", "v2.0\n"] {
            feed["tag_name"] = json!(invalid);
            assert!(candidate(&feed, "1.0").is_err());
        }
    }

    #[test]
    fn package_selection_ignores_other_assets_and_rejects_ambiguity() {
        let mut feed = release();
        let asset = feed["assets"][0].clone();
        for name in ["rscode_2.0_arm64.deb", "rscode_2.0_amd64.deb.sha256", "other_2.0_amd64.deb"] {
            let mut other = asset.clone();
            other["name"] = json!(name);
            feed["assets"].as_array_mut().unwrap().push(other);
        }
        let mut pending = asset.clone();
        pending["state"] = json!("new");
        feed["assets"].as_array_mut().unwrap().push(pending);
        assert_eq!(candidate(&feed, "1.0").unwrap().unwrap().product_version, "1.150.0.1+privacy10");
        feed["assets"].as_array_mut().unwrap().push(asset);
        assert!(candidate(&feed, "1.0").unwrap_err().to_string().contains("multiple amd64 packages"));
    }
}
