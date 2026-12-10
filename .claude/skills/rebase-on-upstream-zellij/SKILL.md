---
name: rebase-on-upstream-zellij
description: Rebase this fork's tab-bar and compact-bar plugins onto a new upstream Zellij release. Use for upstream rebases and Zellij version upgrades.
---

# Rebase on upstream zellij

## Upstream sources

Do not just bump `zellij-tile` versions. Upstream patch releases routinely change `default-plugins/*/src/*.rs` (new fields in `Action::*` variants needing `..` in `matches!`, new `EventType`/`KeybindsVec` items). A pure deps bump compile-fails or silently misses fixes.

At v0.46.1 upstream bundles both bars under `default-plugins/bars/src/`. Compare `tab_bar/`, `compact_bar/`, and their shared modules against the fork's two binaries and `shared/`. Older tags keep each bar under `default-plugins/<plugin>/src/`.

## Fork behavior to preserve

1. Both plugins read `show_tab_indices` and pass it to `shared/tab.rs`. Keep the optional one-based number in the rendered width and center the visible tabs through `shared/bar_line.rs`. Check mouse hit testing against those rendered columns in `shared/tab_mouse.rs`.
2. Each bar's `main.rs` requests `ReadApplicationState`, `ChangeApplicationState`, and `RunActionsAsUser`. Keep the bar selectable for the prompt. On grant it calls `set_selectable(false)` and `subscribe(BAR_EVENTS)`. Keep `InitialKeybinds` in that list for Locked-mode cold starts. The compact tooltip has its own subscriptions.

## Workflow

1. `git checkout -b rebase-<new_tag>` from clean main.
2. In an upstream checkout, run `git diff <old_tag> <new_tag> -- default-plugins/bars default-plugins/tab-bar default-plugins/compact-bar`. If both tags use separate plugin directories, `scripts/three_way_diff.sh <old_tag> <new_tag>` also generates per-plugin patches.
3. Verify `zellij-tile <new>` is on crates.io (`curl -s https://crates.io/api/v1/crates/zellij-tile | jq '.versions[0:5][].num'`). If not, fall back to a git dep on the tag.
4. Apply upstream changes to their corresponding local modules and keep both plugin manifests pointed at the selected SDK. Run `cargo check --target wasm32-wasip1` after each logical change.
5. Compare the resulting behavior with the target release. Use the host tests and fresh-session checks in the repository's `AGENTS.md` to verify numbering, centering, mouse actions, and permission handling in both bars.
6. `cargo build --release` produces `target/wasm32-wasip1/release/{tab-bar,compact-bar}.wasm`. Zero warnings.

## Finalize

```bash
git checkout main
git merge --squash rebase-<new_tag>
git commit -m "rebase customizations on zellij <new_tag>"
git tag -a <new_tag> -m "Rebased on zellij <new_tag>"
git push origin main <new_tag>
```

Tag format matches existing pattern (`v0.44.0`, iterations as `v0.44.0-1`). CI (`.github/workflows/release.yml`) triggers on `v*.*.*[-*]` and publishes both `.wasm` + sha256sums.

## Environment notes

- `Cargo.lock` is `.gitignore`d here. `cargo update -p zellij-tile -p zellij-tile-utils` locally, do not commit.
- On macOS with rustup, cargo is not on `$PATH` by default. Prefix invocations with `export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH"`.
- `[lib]` section in plugin `Cargo.toml`s is intentionally absent — plugins build as binary crates targeting wasm32-wasip1.
