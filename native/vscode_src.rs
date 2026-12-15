// Resolve the same source checkout as port/tools/vscode-src.sh.
fn manifest_dir() -> std::path::PathBuf {
    std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR for build scripts").into()
}

fn emit_vscode_src() -> std::path::PathBuf {
    println!("cargo::rerun-if-env-changed=VSCODE_SRC");
    let repo = manifest_dir().join("../../..");
    let src = repo.join(std::env::var_os("VSCODE_SRC").unwrap_or_else(|| "upstream".into()));
    let src = src.canonicalize().unwrap_or_else(|error| panic!("VSCODE_SRC {}: {error} (README.md: clone VS Code into upstream/)", src.display()));
    println!("cargo::rustc-env=VSCODE_SRC={}", src.display());
    src
}
