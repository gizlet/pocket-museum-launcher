# Pocket Museum

Keep the RAG-only launcher focused on the collection. See README.md for setup and controls.

* Run `./scripts/dev.sh test`, `cargo fmt --check` and `cargo clippy --locked --all-targets -- -D warnings` before release. Run `./scripts/dev.sh package` for the ARM64 package. `./scripts/dev.sh build` and `./scripts/dev.sh run` exercise desktop builds.
* Use gizlet/device-input for all input. Fit 640×480, 720×720, 1024×768 and wide windows. Resolve profile preferences via GIZLET_LANG, GIZLET_SWAP_AB and GIZLET_SAVE_DIR.
* Keep the launcher ID, saves and permissions consistent. Respect read-only preview, kids mode and handoff. Never bundle ROMs, BIOS files or commercial box art. Document third-party sources and licenses in ASSETS.md.
* A push to main publishes the development channel via GitHub Actions. A matching version tag on main publishes stable. Keep gizlet.toml version plain. Raise it by PR after a stable tag. Update docs for behavior changes.

Started with gizlet/skill at a4b8e6a.

Checked against the custom launcher and release guides in gizlet/skill at e9c4763. The administrative host API is not available in the browser. See README.md for the desktop tour, screenshot capture and frame profiler.

At 640×480 the selected title uses 42 logical pixels and controls use 19–23. Keep instructions contextual. Check `--proof DIR --lang zh-CN --size 640x480`, English, A/B swap, reduced motion and a wide view after changing the UI. The tour must never send demo IDs to the host or ask to read saves.
