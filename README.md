# Pocket Museum · 口袋博物馆

A Gizlet OS launcher for installed NES / FC, GB, GBC and GBA games that use RAG. The handheld's D-pad browses exhibits. A starts the game and B goes back. Desktop defaults include the arrow keys, Enter and Backspace. The library and launch permissions live in the handheld's host broker, so there is no browser package.

## Development

On macOS use Rust 1.88 or newer, Xcode CLI tools, CMake, libclang, Python 3.11+ and Zig 0.17.1. On Linux install the equivalent C/C++ and X11/OpenGL development packages. Use `./scripts/dev.sh run`, `./scripts/dev.sh build` and `./scripts/dev.sh test`. For `./scripts/dev.sh package`, install the Rust aarch64-unknown-linux-gnu target and point `GIZLET_RAYLIB_LIB` at the Gizlet OS Runtime 1 raylib 6.0 build. Use `PYTHON=python3.12` on macOS.

`src/main.rs` owns the native window, `gizlet.toml` the handheld metadata. This project uses the GitHub Store release route. Code is MIT licensed. The command adapter comes from gizlet/skill and the Zig wrapper from gizlet/banana-linux-style-launcher, both MIT.
