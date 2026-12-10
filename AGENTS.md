# Repository Guidelines

## Project Structure

- `tab-bar/src/` contains the standard ribbon-style bar. `compact-bar/src/` contains the compact bar, mode indicators, and tooltip code.
- Each plugin handles events in `main.rs` and assembles its bar in `line.rs`. Both use `shared/bar_line.rs` for session prefixes and centered layout, `shared/tab.rs` for labels, `shared/tab_mouse.rs` for mouse interaction, and `shared/session_indicator.rs` for the session dropdown.
- `README.md` documents installation and permissions. `screenshot.png` shows the UI. `.github/workflows/release.yml` builds both plugins and publishes artifacts for release tags.

## Build and Run Locally

Run these commands from the workspace root.

```sh
rustup target add wasm32-wasip1
cargo build --release --target wasm32-wasip1
```

Install the WASI target once. The build produces `tab-bar.wasm` and `compact-bar.wasm` in `target/wasm32-wasip1/release/`. To run them, point the Zellij plugin aliases at those files and grant permissions using the steps in [README.md](README.md#installation). Use Zellij 0.46.0 or later.

## Rust Style and Plugin Behavior

Use four-space indentation, `snake_case` for modules and functions, and `UpperCamelCase` for types. Follow the surrounding Rust 2021 code. Use `cargo fmt --all -- --check` to inspect formatting and keep cleanup scoped to your changes. Keep shared mouse behavior in `shared/tab_mouse.rs`. Keep each bar focusable until permission is granted, and retain the `InitialKeybinds` subscription after approval.

## Testing

Run `cargo test --workspace --target <host-triple>` for both plugins, including the shared rendering regressions in `shared/tab_layout_tests.rs`. Use the host triple from `rustc -vV`. Build the release WASMs and load both bars in a fresh Zellij session with several tabs. Compare the [tab mouse controls](README.md#tab-mouse-controls) with the built-in bars. With `show_tab_indices true`, verify that the session order and indices update during the drag. Release outside the bar and confirm that the order is kept and the dragged tab is focused. For permission changes, test the prompt and confirm the bar renders after approval.

## Commits and Pull Requests

Use short, imperative subjects. Follow the prefixes used in recent history, such as `feat:`, `fix:`, and `docs:`. In pull requests, explain the behavior change and report the Zellij version, build result, and manual checks. Link a relevant issue when one exists and include a screenshot for visual changes. Keep generated WASM files and `Cargo.lock` out of commits.
