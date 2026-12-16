<img src="port/AppIcon.png" alt="RSCode" width="96" height="96">

# RSCode (pure linux edition)

An English-only Linux editor based on [RSCode](https://github.com/rokartur/rscode) and VS Code 1.150.0. The native workbench uses Rust and GPUI. Programming languages, Unicode text, keyboard layouts and language servers are still supported.

## What’s new in 1.150.0.1+privacy4

- RSCode uses one set of global preferences and supports per-project overrides in `.vscode/`. Named and temporary user profiles have been removed.
- Run tests in the terminal or with **Tasks: Run Test Task**. The Testing sidebar, Test Results panel and editor coverage controls have been removed.
- Ctrl+Click opens links in the terminal and editor. Ctrl++ or Ctrl+= zooms in, Ctrl+- zooms out, and Ctrl+Numpad0 resets the zoom. Editors and terminals keep separate zoom levels.
- Click a font family or size field in Settings to edit it. Menus and the Command Palette now have solid backgrounds by default.
- RSCode opens, saves and reloads text files in the background. Closing a tab waits for the save to finish and keeps newer edits open.
- File search preserves distinct Unicode filenames and filenames containing line breaks. It also reuses compiled glob patterns.
- The encoding picker reads at most 64 KiB. RSCode calculates indentation guides for consecutive blank lines in a single pass.
- Changing update settings during an installation no longer allows a second install to start.

## Install on Ubuntu 24.04 amd64

**Wayland is required.** Check your session with `echo "$XDG_SESSION_TYPE"`. If it prints `x11`, switch to a Wayland session first or stay on [privacy2](https://github.com/konflic/rscode/releases/tag/v1.150.0.1%2Bprivacy2).

Download the Debian package and its matching checksum from [Releases](https://github.com/konflic/rscode/releases). Run these commands from the download directory.

```bash
sha256sum -c rscode_1.150.0.1+privacy4_amd64.deb.sha256 &&
  sudo apt install ./rscode_1.150.0.1+privacy4_amd64.deb
```

Open RSCode from the applications menu or run `rscode .` in a project directory.

## Settings and extensions

| Scope | Default location |
|---|---|
| Global settings and keyboard shortcuts | `~/.vscode/User/settings.json` and `~/.vscode/User/keybindings.json` |
| Project settings, tasks, debugging and extension recommendations | `<project>/.vscode/` |
| Multi-root workspace settings | The `settings` section of the `.code-workspace` file |
| RSCode extensions | `~/.rscode/extensions/` |

On first launch, RSCode copies missing preferences and snippets from `~/.rscode/User/`. Existing destination files take precedence. The originals and any named profiles remain on disk. If you kept project configuration in `.rscode/` or `.vsrustium/`, merge the entries you want into the project's `.vscode/` directory.

The Extensions view uses [Open VSX](https://open-vsx.org/). RSCode keeps its installed extensions separate from VS Code's. Use **Import Settings** to choose what to bring over from another editor, or install a compatible package with `rscode --install-extension ./extension.vsix`.

## What changed

- Removed the website and its analytics script, remote build automation, unused installers, signing tools, icons, benchmarks, screenshots, planning files and unrelated workflows.
- Reduced the native platform dependencies and packaging tools to Linux. Kept Wayland, x64 and arm64 archives, AppImages, local Nix packaging and the amd64 Debian package.
- Removed the display language picker, language packs, translation index and translated TypeScript diagnostics. The workbench and extension host use English.
- Replaced stored machine and device identifiers with random values for each extension host. The extension API gets a fixed placeholder for the first session date. Existing profile data stays on disk.
- Disabled editor telemetry, experiments and crash reporting by default. The extension host sets `DO_NOT_TRACK=1` and uses inert telemetry clients.
- Disabled automatic extension checks and updates, startup recommendation prompts, release notes, remote JSON schemas, npm metadata lookups and TypeScript automatic type acquisition by default. Tombi starts offline.

These defaults do not block networking. Installed extensions can store their own data and make requests. User settings can override defaults.

## Updates

In the Debian build, open **Manage → Check for Updates** to contact the [latest stable release](https://github.com/konflic/rscode/releases/latest) on this fork. No check runs at startup or on a schedule. GitHub sees the network request. The editor sends no installation ID.

Choose **Download and Install** to fetch a newer amd64 package. RSCode verifies the SHA-256 digest reported by GitHub and checks the package name, architecture and version before asking Ubuntu to authorize APT. The digest checks file integrity and depends on trust in the GitHub release. Save your work and restart the editor after installation. Set `update.mode` to `none` to disable the command.

## Build

See [Linux packaging](docs/packaging.md) for the source checkout, exact tool versions, build commands, verification and release filenames. The [Linux workflow](.github/workflows/linux.yml) builds packages on demand.

## License

See [LICENSE.txt](LICENSE.txt), [NOTICE.txt](NOTICE.txt) and the [vendored code notes](native/vendor/README.md).
