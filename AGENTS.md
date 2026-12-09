# Repository Guidelines

## Project Structure

- `tab-bar/src/` contains the standard ribbon-style bar. `compact-bar/src/` contains the compact bar, mode indicators, and tooltip code.
- Each plugin handles events in `main.rs`, lays out the bar in `line.rs`, and draws tab labels in `tab.rs`. Both include `shared/tab_mouse.rs` for hit testing, clicks, and drag-and-drop.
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

The repository relies on the WASM release build and manual smoke tests. When changing shared behavior, load both bars in a fresh Zellij session with several tabs. Check single-click switching, wheel navigation, drag order, updated indices with `show_tab_indices true`, and cancellation when releasing outside the bar. For permission changes, test the prompt and confirm the bar renders after approval.

## Commits and Pull Requests

Use short, imperative subjects. Follow the prefixes used in recent history, such as `feat:`, `fix:`, and `docs:`. In pull requests, explain the behavior change and report the Zellij version, build result, and manual checks. Link a relevant issue when one exists and include a screenshot for visual changes. Keep generated WASM files and `Cargo.lock` out of commits.
