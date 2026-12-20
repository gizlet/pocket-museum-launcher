# Pocket Museum · 口袋博物馆

[Install for Gizlet OS](https://gizlet.io/github.com/gizlet/pocket-museum-launcher) · [中文介绍](store/about.zh-CN.md) · [Gallery guide](store/about.en.md)

A controller-first gallery for the player's installed [RAG](https://github.com/gizlet/runtime-rag) games. Pick up a cartridge, rotate it, examine its box and press A to start it in dynamic HD-2D. The eight illustrated exhibits in the optional offline tour are fictional. This repository contains no games, BIOS files or commercial box art.

![Night gallery](store/screenshots/01-gallery.png)

| Inspection | Ivory | Collection |
| --- | --- | --- |
| ![Circuit board](store/screenshots/02-inspect.png) | ![Box](store/screenshots/03-box.png) | ![Wall](store/screenshots/04-wall.png) |

## On your handheld

Use Gizlet OS 0.28.0 or newer. Install a game package using the RAG runner, then open Pocket Museum in Apps. It can also replace Home under the profile settings. Grant **Read apps** and **Launch apps** if asked. No file-management or save-management permission is needed. Press B from All to return to System Home. Hold SELECT for a second at boot or on return to keep the system launcher.

The gallery follows the installed list. `.nes`, `.fds`, `.unf`, `.unif`, `.gb`, `.gbc`, `.gba` and ZIP entries inside RAG packages are supported. It does not enumerate a loose ROM folder. A ZIP uses its first supported entry, up to 64 MiB. When the archive is only available inside the runner, the declared platform determines its hall. Cover art, game screenshots, then icons are tried in order. A package without any usable image gets a miniature landscape based on its ID. Refresh in START after changing the library.

A launcher-only package stays on the shelf and can still be inspected and favorited. **No ROM** means the required cartridge data is missing. Link it from the game's system details or scan TF2 in Settings → Storage. **Offline** means its drive needs reconnecting. Press A to check again. A successful check restores Start without launching the game automatically.

With Read apps and Launch apps granted, a host that reports `playability` resolves required slots, including externally mounted and ZIP-backed ROMs. If a host cannot report bindings (including Gizlet OS 0.28.0 and unconfigured secondary mode), **Link ROM** marks a local ROM slot. Press A for instructions. Only if you already linked your ROM in the system launcher, press X in this prompt to play. B cancels. A reported missing or offline slot cannot be confirmed manually. The gallery never scans removable media itself.

When set as Home the launcher asks the host to launch the selected ID with `--mode=hd2d-dynamic`, then exits. The OS returns to the same exhibit using `return_context`. Ordinary host app mode returns to System Home. Direct launch without a host socket is limited to unconfigured, non-kids app sessions verified by the app broker. It closes the native window and audio, runs the game via `gizlet run`, then restores the collection. A missing permission on an active host never triggers a different backend. Preview is read-only. RAG 0.1.6 or later starts ordinary system launches in sharp pixels and keeps the opening mode out of persistent preferences. Both entries use the same game ID and saves.

This is an ARM64 Gizlet OS application. The host socket, local application catalog and display handoff require the handheld. There is no web package. A desktop build provides local development and the offline tour.

## Controls

| Handheld | Desktop defaults | Action |
| --- | --- | --- |
| D-pad / left stick | Arrows or WASD | Browse the gallery. In inspection rotate the object. The right stick gives finer control. |
| A / B | Enter or K / Backspace or J | Play or confirm / return or exit. During a tour screening, A toggles depth and B returns. |
| X / Y | I / U | Inspect / change between cartridge and retail box. In the Link ROM prompt X confirms an existing binding. Y changes depth during a screening. |
| L1 / R1 | Q / E | Change hall or flip the object in inspection |
| L2 / R2 | Z / C | Cycle layout / lighting |
| SELECT / START | O / P | Toggle favorite / open settings and offline tour |

In the offline tour, A demonstrates insertion with an original 2D or HD-2D scene. Tilt with the right stick or D-pad. No emulator or game data is used by the tour. The device-input mapping and profile A/B swap apply. Settings include effects, music level, vibration on supported controllers, reduced motion and FC / NES shell. The launcher stores preferences and favorite IDs under `GIZLET_SAVE_DIR/gallery.json`. Tour changes are temporary.

## Development

On macOS install Xcode command-line tools, Rust 1.88+, CMake, libclang, Python 3.11+ and Zig 0.17.1. Linux builds need a C/C++ toolchain, CMake, libclang, OpenGL, X11, Xcursor, Xi, Xinerama and Xrandr development headers. Run commands at the repository root.

```sh
./scripts/dev.sh build
./scripts/dev.sh test
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
./scripts/dev.sh run -- --demo --lang zh-CN --size 640x480
cargo run --release --locked -- --profile 960 --size 1024x768
cargo run --release --locked -- --capture store/screenshots --lang zh-CN
```

For a broker test, build `gizlet-cli` in the Gizlet OS launcher checkout, then run `gizlet-cli host mock --socket PATH --mode launcher --grant apps.read,apps.launch --apps FILE`. Set `GIZLET_HOST_SOCK=PATH` and run `./scripts/dev.sh run -- --list` or `./scripts/dev.sh run`. Each test game needs `kind` app, `category` game, `runner` github.com/gizlet/runtime-rag and a supported `entry_extension` such as gbc. For an external ROM set `playability` to `ready`, `missing` or `offline`. A mock without a public manifest needs `playability` to establish readiness. Older hosts can use matching installed package manifests for identification.

### Package and verify

Install `rustup target add aarch64-unknown-linux-gnu`. Set `GIZLET_RAYLIB_LIB` to the directory containing Runtime 1's ARM64 `libraylib.so` with SONAME `libraylib.so.600`. Build it with `bazel build --config=rk3326 //runtime:raylib` in gizlet/os or use the signed v0.28.0 runtime as in the CI workflow. `PYTHON=python3.12` selects a current Python on macOS.

```sh
./scripts/dev.sh package
python3.12 scripts/verify.py
```

The GitHub Store workflow builds a development release on main and a stable release for a matching version tag. The verifier checks executable type, permissions, checksums, screenshots and complete packaged assets. `--profile N` runs a repeatable sequence of fast browsing, turning, box changes and alternate views after 60 warm-up frames. Desktop CPU and submission timing is not a measurement of handheld performance.

## Structure and artwork

`insert.rs` seats the selected cartridge in a layered dock and `theater.rs` renders the offline miniature. `src/host/` and `src/host.rs` handle the two authorized entry paths. `state.rs` and `controls.rs` handle transitions and repeat. `ui.rs` and `paint.rs` draw the gallery. `exhibit/` builds static meshes and lights the print, bevels and circuit board with GLSL 330 / ES 300. `covers.rs` bounds GPU resources and decodes covers off the UI thread. `audio.rs` streams the music, ducks it while inspecting and mutes it during handoff or other foreground audio.

Use `--proof DIR` on desktop to capture long titles, missing artwork, ROM status badges and prompts, the insertion sequence, both theater modes, permission hints and empty states. `scripts/slot.py` draws the cradle, and `scripts/theater.py` paints the original pixel scene. `store/art.py` generates the gallery plates and Store assets with Pillow and NumPy. `scripts/exhibits.py` paints the housing atlases. `scripts/subset.py` uses fonttools to regenerate the fallback from Gizlet Sans Bold. Prefer the system fonts under `GIZLET_FONT_DIR` for installed libraries. See [ASSETS.md](ASSETS.md) and [LICENSE](LICENSE) for provenance and MIT code terms.
