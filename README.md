# zellij-tab-bar-indexed

Standalone tab-bar and compact-bar plugins for [Zellij](https://zellij.dev/) with optional tab indices and mouse tab reordering.

![screenshot](screenshot.png)

## Why This Exists

These plugins are based on Zellij's original `tab-bar` and `compact-bar`. The `show_tab_indices` option displays numeric indices (`<1>`, `<2>`, etc.) in tab labels.

This feature is proposed upstream in [zellij-org/zellij#4606](https://github.com/zellij-org/zellij/pull/4606). Until the PR is merged, these standalone plugins let you use it today.

## Available Plugins

| Plugin | Description |
|--------|-------------|
| `tab-bar.wasm` | Standard tab bar with tabs displayed as ribbons |
| `compact-bar.wasm` | Compact bar with mode indicator and tooltip support |

Both plugins center the visible tabs as a group across the full bar. If the centered group would overlap the session information or status indicators, it shifts just far enough to fit between them.

## Installation

**Both plugins require Zellij 0.46.0 or later.**

[Build the plugins from this checkout](#building-from-source). In the `plugins` block of your Zellij `config.kdl`, replace the `tab-bar` entry for the default layout, the `compact-bar` entry for the compact layout, or both. Use the absolute paths to the built WASM files and start a new session.

```kdl
plugins {
    tab-bar location="file:/absolute/path/to/tab-bar.wasm" {
        show_tab_indices true
    }
    compact-bar location="file:/absolute/path/to/compact-bar.wasm" {
        show_tab_indices true
    }
}
```

### Grant Permissions

Each plugin requests `ReadApplicationState`, `ChangeApplicationState`, and `RunActionsAsUser` together. These allow it to display tabs, switch between them, and reorder them. Zellij grants or denies the whole request, so the tab bar requires approval before it can display tabs or handle mouse input.

Focus the permission prompt in the bar and press `y`. With the default keybindings, press `Ctrl+p`, then `k` for the top bar or `j` for the bottom bar, then `Enter` and `y`. Zellij saves the approval for future sessions. If you previously approved an older version, approve the new prompt to include `RunActionsAsUser`. If you declined, start a new session to get the prompt again.

## Reordering Tabs

Hold the left mouse button and drag until the tab shifts to its new position. Tab numbers update as you drag. Release over a tab to apply the order, or outside the tabs to cancel. Click a tab to switch to it, or right-click it to open Zellij's tab menu.

## Configuration

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `show_tab_indices` | bool | `false` | Show `<1>`, `<2>`, etc. in tab labels |

### Compact Bar Limitations

**Note:** The tooltip feature (`tooltip` config option) does not work with file-based plugins due to a Zellij limitation.

## Building from Source

```bash
rustup target add wasm32-wasip1
cargo build --release --target wasm32-wasip1
# Outputs:
#   target/wasm32-wasip1/release/tab-bar.wasm
#   target/wasm32-wasip1/release/compact-bar.wasm
```

## License

MIT. Based on the default tab-bar and compact-bar plugins from [zellij-org/zellij](https://github.com/zellij-org/zellij).
