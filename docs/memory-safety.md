# Memory safety in RSCode (pure linux edition)

Keep unsafe code in the Linux integration layers of `app` and `exthost`. Look for a safe library API first. Restrict each block to the calls that require it. Write a preceding `// SAFETY:` comment explaining how the caller guarantees pointer validity, lifetimes, ownership and thread affinity. Validate external input before the call. A safe wrapper must enforce the contract for every caller.

## Inventory

Paths are relative to `native/crates`. Add a row and test the affected path whenever a new file needs unsafe code.

| File | Boundary | Safety requirement |
|---|---|---|
| `app/src/cli.rs` | libc `poll` and `ioctl` | The poll descriptor and terminal size buffer remain valid for the duration of each call. |
| `app/src/diagnostics.rs` | libc `getloadavg` and `getifaddrs` | Fixed-size buffers. Read the interface list before calling `freeifaddrs`. |
| `app/src/main.rs` | `std::env::set_var` at startup | No other thread reads the environment yet: only the `launch` thread exists, and it reads none. See [Known weak points](#known-weak-points). |
| `app/src/shell_env.rs` | `pre_exec` with `setsid` | Only async-signal-safe calls between fork and exec. |
| `app/src/terminal/profiles.rs` | `getpwuid_r` | The buffer belongs to the caller, so the call is safe on any thread. |
| `app/src/terminal/pty.rs` | `openpty`, termios, `ioctl`, `kill`, `pre_exec` | The fds are owned once. Kernel structs are valid when zeroed. Only async-signal-safe calls between fork and exec. |
| `app/src/webview/linux.rs` | WebKitGTK and GTK through `ffi`, synthesized GDK events | GTK calls on the GTK thread. Boxed callback data is taken back once. |
| `app/src/webview/linux/pump.rs` | GLib's poll fds (`g_main_context_prepare`/`query`/`check`), an eventfd and `poll(2)` on the pump's doorbell thread | GLib's prepare, query and check with the context acquired; every prepare is paired with check before returning, releasing GDK's announced Wayland read. The doorbell's thread only polls descriptor numbers and never closes them; a descriptor closed meanwhile reads as ready (`POLLNVAL`), which rings once. |
| `app/src/workbench/dialogs.rs` | libc `uname` | A zeroed struct that the call fills with NUL-terminated strings. |
| `app/src/workbench/process_explorer.rs` | libc `kill`, `sysconf` | The pid is a row of the process list. |
| `app/src/workbench/terminal_quick_fix.rs` | libc `kill` | The pid is a field of digits from `lsof`, never 0 or negative (`capture_pid`). |

## Checks

Run `bun port/tools/docs-check.ts` to compare this inventory with the source. Run `cargo gc clippy --workspace --all-targets --locked -- -D warnings` in `native`. Review safety comments manually, including callback lifetimes and error paths. These checks do not verify external libraries or FFI contracts.

## Known weak points

- `app/src/main.rs::apply_shell_env` and `use_shared_memory_webview_frames` call `set_var` while the `launch` thread already runs. The thread reads no environment variable, so there is no race today. The fact is fragile: a later change to `app/src/launch.rs::listen` can break it without a compile error.
- `app/src/terminal/pty.rs::kill` signals the stored pid. After the shell exits, the OS can give that pid to a different process.
