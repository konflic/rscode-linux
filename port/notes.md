# RSCode (pure linux edition) build decisions

The Linux fork uses [RSCode 1.151.0.1](https://github.com/rokartur/rscode/releases/tag/v1.151.0.1) as the compatibility baseline for VS Code 1.151.0, runtime resources and selected native fixes. Keep the Wayland workbench, manual updater, English interface and single settings store when porting changes from upstream.

The extension host passes `--no-env-file` to Bun so a workspace cannot configure the host through dotenv files. On Linux, `setpriv` requests a parent-death signal for the host. File watches ignore read-only events and avoid traversing directory symlinks. Terminal output is processed in bounded batches to keep keyboard input responsive.

The Linux workbench uses GPUI’s Linux backend directly. The only graphical backend is Wayland. GPUI exposes the compositor’s active XKB keymap on the UI thread. The editor uses this map for layout detection and the desktop portal for global shortcuts. The smoke runner disables XWayland to catch fallback dependencies. The English UI uses built-in strings and default extension messages. The application preserves programming-language and text encoding support.

The extension host in `native/crates/exthost/src/session.rs::init_data` uses temporary identifiers and a fixed first-session date. The registry in `native/crates/config/src/registry.rs::Registry::insert` sets privacy defaults for the editor and built-in extensions. Third-party extensions have their own storage and networking.

Debian packaging follows VS Code’s Linux desktop and MIME integration and Tauri’s application layout under `/usr/lib`. The Linux update service follows [VS Code’s explicit check](https://github.com/microsoft/vscode/blob/1.151.0/src/vs/platform/update/electron-main/updateService.linux.ts) and [Tauri’s verification before installation](https://github.com/tauri-apps/plugins-workspace/blob/v2/plugins/updater/src/updater.rs). The fork uses the [GitHub release asset digest](https://docs.github.com/en/rest/releases/releases#get-the-latest-release), Debian version ordering and desktop authorization for APT. No unattended check or install runs. The digest depends on GitHub and repository security.

File search uses NUL-delimited ripgrep paths on Linux. Fuzzy matching compares Unicode-normalized text, while glob matching and file operations use the original path. Text search keeps its newline-delimited JSON stream.

The text editor reads and decodes files on the background executor. A read that takes longer than the one-millisecond fast path leaves a loading tab in place. Navigation waits for that tab to resolve. Disk saves use immutable line snapshots and serialize writes by path. Watcher reloads check the model identity, version and encoding before applying a result. The encoding picker samples at most 64 KiB.

A confirmed Debian installation stays exclusive until APT returns, even if the user changes the update setting. A failed install respects the latest preference. After success, the editor asks for a manual restart and blocks further installs until then.

On Linux, Ctrl+Click opens links and Alt+Click adds cursors. Setting `editor.multiCursorModifier` to `ctrlCmd` swaps them. Editors honor language overrides and the terminal uses the global setting. GPUI’s platform modifier is Super. Shell shortcuts keep Ctrl+A and Ctrl+C, Alt sends an escape prefix, and Shift forces text selection in mouse-reporting terminals.

The workbench zoom commands change terminal text when the terminal has focus and editor text otherwise. Each keeps its own zoom level relative to the configured font size. The application stores both levels globally and restores them across restarts. A reset removes only the focused level. Zooming leaves user and project font settings unchanged.

The terminal uses the selected font for cell measurements and gives it first choice of glyphs. Non-ASCII rows can fall back to [Symbols Nerd Font Mono 3.4.0](https://github.com/ryanoasis/nerd-fonts/tree/v3.4.0/patched-fonts/NerdFontsSymbolsOnly), embedded from `port/fonts` with its [license](fonts/LICENSE-Nerd-Fonts.txt) included in Linux packages. Terminal tabs resolve profile icons and fall back to `terminal.integrated.tabs.defaultIcon`. Linux defaults `terminal.integrated.tabs.showActions` to `always` so Split and Kill remain available with multiple tabs.

The Command Palette opens in the center of the active window. Its input stays in place as filtering shrinks the list. Quick Open and other pickers still open near the top. An explicit saved position takes precedence for all pickers.

Process Explorer draws the same controls and resize edges as the main window when Wayland uses client decorations. Closing it saves its own window bounds and leaves the workbench open.

The startup editor defaults to `none`. Old Welcome settings also leave the editor area empty. The README, untitled file and terminal options remain available. The workbench no longer tracks guided tours or restores tutorial editors. Explicit update actions use the fork’s releases and Debian version. Help has no release notes link.

Linux defaults `workbench.modernUIFrostedGlass` to false for solid menus, the Command Palette and other pop-ups. Users can turn the effect back on in Settings.

RSCode has one global user configuration. The default preferences directory is `~/.vscode/User/`. On the first run, `native/crates/app/src/user_paths.rs` copies missing preferences from the previous default user directory and preserves existing files. Named profiles stay on disk and are no longer selected. An explicit `--user-data-dir` keeps its own User directory.

Folder settings, tasks, launch configurations, MCP files and extension recommendations use only `.vscode/`. Multi-root workspace files keep their own settings. The extension host retains the configuration protocol's empty application layer and uses one user extension index. RSCode's default extension directory stays at `~/.rscode/extensions/`, separate from VS Code's installation.

RSCode runs project tests through terminal commands and tasks. The workbench has no test controller, Test Explorer, results panel, test peek or coverage decorations. Extension views targeting the removed Testing container are skipped so they cannot appear in Explorer. The extension host keeps the upstream RPC identifiers in their assigned slots for protocol compatibility. Testing requests receive the session's default empty reply.

The 1.151.0.5.1-privacy Debian release selectively ports upstream fixes through `dafea1fcdf7` (December 25, 2026), retaining the VS Code 1.151.0 and RSCode 1.151.0.1 runtime baseline. SQLite contention is handled without replacing healthy databases, corruption recovery and backup publication use file locks, and queued writes preserve other processes' rows (upstream #513). Settings read errors preserve the original file. Linux move validation and Quick Open preserve case-distinct paths; Quick Open comparisons also handle non-UTF-8 paths (#801, #1611, #1719, #1750). Deleting an untitled workspace preserves sibling saved files (#1374).

JSONC and plist nesting stop at 128 levels (#821, #820). JSONC skips the rejected value and preserves sibling settings; callers still receive a parse error. VSIX extraction streams entries to disk, validates their declared sizes and CRCs, removes failed entries and caps in-memory reads (#641). Webview host messages are accepted only while the configured HTTPS host origin is committed (#801); WebKitGTK 2.x does not expose a sender frame, so this check does not distinguish an embedded frame's message. The Wayland GLib pump pairs prepare/query with check before returning, releasing an announced display read before EGL initialization (#836).

Linux recursive watches prune excluded directories and watch new included directories as they appear (#344). Source Control caches resource rows by group generation (#792). Large-file edits use indexed UTF-16 offsets (#1191); the index is prepared with parsed file text on the background worker and updated with edits. Text backups capture immutable lines and their resolved file stat, then serialize and write on a worker (#1192). Cancelled backups cannot republish after saving. Shutdown and workspace changes await backups and refuse completion if their snapshots became stale.

The vendored `khronos-egl` 6.0.0 patch turns an EGL failure without a reported error into a normal error so wgpu can fall back to Vulkan (#1142). Release packaging now stages only the Linux amd64 application and produces a Debian package and checksum. AppImage and Nix packaging are removed. The English interface, Wayland-only backend, manual updates, privacy defaults and omitted Testing, profiles and onboarding remain the fork's product choices.

Automatic local history writes use the same active settings directory as history reads and manual entries. The old process-wide user-data path could differ after the Linux preference migration, leaving saved entries outside the directory shown by the Timeline and restore picker.

The release version is `1.151.0.5.1-privacy`, stored as `debVersion` in `port/product.json`. Packaging, About and the CLI display it; extensions retain VS Code's compatibility version. The updater accepts both the legacy `+privacyN` tags and five-part `-privacy` versions, comparing them with dpkg. Existing legacy-only clients need one manual package installation to adopt the new format.

After that release, update discovery uses the version in the uploaded `rscode_VERSION_amd64.deb` asset rather than parsing the release tag. Dpkg validates and compares versions; there is no fork-specific suffix or component-count restriction. Tags and filenames are encoded as individual URL path segments under the fixed release repository. Missing or ambiguous amd64 assets fail explicitly, and package identity, architecture, version and SHA-256 checks remain mandatory before installation.
