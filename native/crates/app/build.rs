include!("../../vscode_src.rs");

fn main() {
    assert_eq!(std::env::var("CARGO_CFG_TARGET_OS").as_deref(), Ok("linux"), "RSCode requires Linux");
    emit_vscode_src();
}
