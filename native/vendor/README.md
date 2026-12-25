# Vendored libraries for RSCode (pure linux edition)

The Linux backend and GPUI core come from [gpui-fast](https://github.com/longbridge/gpui-fast/tree/c606fa619ddeed9fb6b2635a9a3ecba31b70f99e) at c606fa619ddeed9fb6b2635a9a3ecba31b70f99e. See the Apache license in `gpui-fast` and the separate licenses for embedded fonts under `gpui-fast/assets/fonts`.

The MIT-licensed `onig` crate 6.5.3 is patched through `native/Cargo.toml`. Its `Regex::search_with_encoding` and `Regex::match_with_encoding` treat a backtracking retry limit as no match to avoid aborting the editor.

`khronos-egl` is version 6.0.0 (MIT or Apache-2.0), with the upstream RSCode NVIDIA error-handling fix from `15d20ce7a39`. A failed EGL call with no error returns `BadDisplay` or `BadAccess` instead of panicking, allowing wgpu to try Vulkan.
