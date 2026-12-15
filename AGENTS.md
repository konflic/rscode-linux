# RSCode (pure linux edition)

The owner's instructions take precedence. Keep changes scoped to Linux and keep the interface in English.

- Never edit the VS Code checkout. Put source patches under `port/patches` and product overrides in `port/product.json`.
- Never touch another session's worktree or push to main unless requested by the owner.
- This repository is public. Keep credentials, personal information, internal links and private host names out of changes and commits.
- Follow [Linux packaging](docs/packaging.md). Run builds locally. Use `port/tools/cargo-test` for Rust tests and `cargo gc` for other Cargo commands.
- Read [memory safety](docs/memory-safety.md) before touching unsafe code or FFI. Keep the inventory current and run `bun port/tools/docs-check.ts`.
- Keep I/O and work proportional to a whole document off the UI thread. Check changes to hot paths for regressions.
- Preserve the manual update model and privacy defaults. Record material decisions in [port notes](port/notes.md).
- Use title-style capitalization for UI labels. Keep Markdown paragraphs on one source line. Remove temporary files after use.
