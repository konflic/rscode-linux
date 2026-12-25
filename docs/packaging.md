# Building RSCode (pure linux edition)

Run commands at the repository root. The editor requires a Wayland session. The [Linux workflow](../.github/workflows/linux.yml) lists the Ubuntu development packages. Use Rust 1.100.0 with cargo-gc 0.2, Zig 0.17.1, Node.js 24 and Bun 1.4.5. The native Ubuntu build image is defined in [Dockerfile](../port/tools/linux/Dockerfile).

## Build from source

Use a separate VS Code 1.151.0 checkout. Set `VSCODE_SRC` to its path. Keep port changes under `port/patches`. The extension host builder patches a copy of the source tree.

```bash
export VSCODE_SRC="$PWD/upstream"
git clone --branch 1.151.0 --depth 1 https://github.com/microsoft/vscode "$VSCODE_SRC"
(
  cd "$VSCODE_SRC" || exit
  VSCODE_SKIP_NODE_VERSION_CHECK=1 npx -y pnpm@12.26.0 install &&
    npx -y pnpm@12.26.0 run compile
)
port/tools/fetch-ghostty-zig-packages
bun port/tools/build-exthost
(cd native && cargo gc build --release --locked -p app)
port/tools/package-linux
```

The staging step writes `RSCode-linux-x64` in the Cargo target directory, which defaults to `native/target`. Run `port/tools/package-deb` to produce the amd64 Debian package and its SHA-256 file. For a memory-constrained build, set the following variables before compiling.

```bash
export CARGO_BUILD_JOBS=2 CARGO_PROFILE_RELEASE_DEBUG=false
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
export CARGO_PROFILE_RELEASE_OPT_LEVEL=2
```

For a local container, `port/tools/linux-build 'cd native && cargo gc build --release --locked -p app'` runs the compiler as the current user after the source checkout is prepared. Build on the target architecture. The Debian package requires Ubuntu 24.04 amd64.

## Debian package

Run `port/tools/package-deb` after the Linux build. The package uses the locally compiled native binary and extension host. Bash, file, jq, binutils, Git, dpkg-dev and xz-utils are required.

To reproduce the release using prebuilt runtime resources, skip the pnpm steps and `port/tools/package-linux` above. Keep the VS Code checkout, the extension host build and the Rust build. Verify the pinned archive before using its Bun runtime, CLI wrapper, extensions, modules and media.

```bash
mkdir -p native/target/runtime
curl -fL -o native/target/runtime.tar.gz https://github.com/rokartur/rscode/releases/download/v1.151.0.1/RSCode-1.151.0.1-linux-x64.tar.gz
echo '51816fb5f8cc8b15423c462642da5917b57267953b07cfcfbcfeb9b4adaf6af1  native/target/runtime.tar.gz' | sha256sum -c - &&
  tar xzf native/target/runtime.tar.gz -C native/target/runtime --strip-components=1 &&
  port/tools/package-deb native/target/runtime
```

## Verification and release

Run `bun test port/tools port/extensions` and `bun port/tools/docs-check.ts`. After extracting the Debian package with `dpkg-deb -x`, point `APP` at the extracted executable under `usr/lib/rscode/rscode`. Run `port/tools/linux/smoke` and `FIXTURE=privacy-tests port/tools/linux/smoke` with that variable exported. Install Sway and Mesa Vulkan drivers for these checks. The smoke runner creates a headless Wayland session with XWayland disabled. Run `RSCODE_LIB="$(dirname "$APP")" bun port/tools/telemetry-source-check` to scan the packaged editor and resources for known telemetry endpoints.

Use the stable tag `v1.151.0.5.2-privacy` for Debian version `1.151.0.5.2-privacy`. Upload the matching `.deb` and `.deb.sha256` files to the same GitHub release. Increment the fork revision in `port/product.json` (`debVersion`) for each replacement. Keep the format `vMAJOR.MINOR.PATCH.UPSTREAM.FORK-privacy`. The package version is independent of the pinned runtime baseline. Older releases that only accept `+privacyN` tags need a one-time manual installation to adopt this format. The update checker requires a published, stable release with an uploaded `rscode_VERSION_amd64.deb` and a GitHub-provided SHA-256 asset digest.

Starting with `1.151.0.5.2-privacy`, the tag is only a release identifier: it need not start with `v` or match the package version. Publish exactly one uploaded `rscode_VERSION_amd64.deb` per release. The updater reads `VERSION` from that asset name and uses `dpkg --validate-version` and `dpkg --compare-versions`, so different numeric component counts, suffixes and Debian epochs do not require a parser change. The downloaded package must still have the expected package name, architecture, version and SHA-256 digest. Draft and prerelease releases are not offered.
