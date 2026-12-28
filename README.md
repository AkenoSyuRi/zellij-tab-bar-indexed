# zellij-tab-bar-indexed

Standalone tab-bar and compact-bar plugins for [Zellij](https://zellij.dev/) with centered tabs and optional tab indices.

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
On narrow terminals, the bars shorten the session prefix and truncate long labels at grapheme boundaries. Tabs show Zellij's attention and mute markers.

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

On Windows, use a drive-letter path such as `file:D:/plugins/tab-bar.wasm`.

### Grant Permissions

Each plugin requests `ReadApplicationState`, `ChangeApplicationState`, and `RunActionsAsUser` together. These allow it to display tabs, switch between them, and reorder them. Zellij grants or denies the whole request, so the tab bar requires approval before it can display tabs or handle mouse input.

Focus the permission prompt in the bar and press `y`. With the default keybindings, press `Ctrl+p`, then `k` for the top bar or `j` for the bottom bar, then `Enter` and `y`. Zellij saves the approval for future sessions. If you previously approved an older version, approve the new prompt to include `RunActionsAsUser`. If you declined, start a new session to get the prompt again.

## Tab Mouse Controls

Hold the left mouse button and drag a tab to change the session's tab order while dragging. The numbers follow the new order. Releasing focuses the dragged tab and keeps the order, including when the pointer leaves the bar.

Click a tab to switch to it. On either bar, scroll up to switch to the tab on the left or down to switch to the tab on the right. Scrolling stops at the first and last tabs.

Right-click a tab or empty space to open Zellij's tab or bar menu. Double-click the active tab to rename it or double-click empty space to create a tab. The standard bar also has a `+` button for creating a tab.

Click the session indicator to open Zellij's session panel. In the compact bar, clicking the mode label returns to the configured base mode.

## Configuration

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `show_tab_indices` | bool | `false` | Show `<1>`, `<2>`, etc. in tab labels |
| `double_click_tab` | string | `rename` | Set to `none` to disable double-click renaming |
| `double_click_empty` | string | `new_tab` | Set to `none` to disable double-click tab creation |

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
