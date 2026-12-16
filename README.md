# RSCode (pure linux edition)

An English-only Linux editor based on [RSCode](https://github.com/rokartur/rscode) and VS Code 1.150.0. The native workbench uses Rust and GPUI. Programming languages, Unicode text, keyboard layouts and language servers are still supported.

## What’s new in 1.150.0.1+privacy4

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
