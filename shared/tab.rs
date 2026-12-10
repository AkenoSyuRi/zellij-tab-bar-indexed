use ansi_term::{ANSIString, ANSIStrings, Style};
use zellij_tile::graphemes::{display_width, truncate_end};
use zellij_tile::prelude::*;
use zellij_tile_utils::style;

use crate::bar_line::{session_dimmed, tab_separator};
use crate::tab_mouse::{LinePart, TabId, TabTarget};

pub(crate) struct TabStyle<'a> {
    pub(crate) mode: &'a ModeInfo,
    pub(crate) max_width: usize,
    pub(crate) show_indices: bool,
    pub(crate) hovered: Option<TabTarget>,
    pub(crate) dragged_tab_id: Option<TabId>,
}

pub(crate) fn render_tabs(tabs: &[TabInfo], style: TabStyle<'_>) -> Vec<LinePart> {
    tabs.iter().map(|tab| render_tab(tab, &style)).collect()
}

fn render_tab(tab: &TabInfo, style: &TabStyle<'_>) -> LinePart {
    let target = TabTarget::Tab {
        id: tab.tab_id,
        position: tab.position,
    };
    let palette = style.mode.style.colors;
    let capabilities = style.mode.capabilities;
    let alternate = capabilities.arrow_fonts && tab.position % 2 == 1;
    let dimmed = session_dimmed(style.mode);
    let dragged = style.dragged_tab_id == Some(tab.tab_id);
    let declaration = if dimmed {
        palette.ribbon_unselected
    } else if tab.active {
        palette.ribbon_selected
    } else if style.hovered == Some(target) || alternate {
        palette.ribbon_hover_style()
    } else {
        palette.ribbon_unselected
    };
    let background = declaration.background;
    let foreground = if tab.is_flashing_bell && !dimmed {
        declaration.emphasis_3
    } else {
        declaration.base
    };
    let base = style!(foreground, background);
    let mut text_style = if dimmed { base } else { base.bold() };
    if dragged || dimmed {
        text_style = text_style.italic();
    }

    let mut name = if tab.active && style.mode.mode == InputMode::RenameTab && tab.name.is_empty() {
        "Enter name...".to_owned()
    } else {
        tab.name.clone()
    };
    if tab.is_fullscreen_active {
        name.push_str(" (FULLSCREEN)");
    } else if tab.is_sync_panes_active {
        name.push_str(" (SYNC)");
    }

    let separator = tab_separator(capabilities);
    let index = style.show_indices.then(|| (tab.position + 1).to_string());
    let index_width = index.as_ref().map_or(0, |index| index.len() + 3);
    let marker = TabMarker::for_tab(tab, capabilities.arrow_fonts, base);
    let mut cursors: Vec<ANSIString> = tab
        .other_focused_client_slots
        .iter()
        .filter_map(|&slot| client_slot_to_colors(slot, palette.multiplayer_user_colors))
        .map(|(foreground, background)| style!(background, foreground).paint(" "))
        .collect();
    let cursor_width = if cursors.is_empty() {
        0
    } else {
        cursors.len() + 2
    };
    let decoration_width = 2 * display_width(separator)
        + 2
        + index_width
        + cursor_width
        + marker.as_ref().map_or(0, TabMarker::width);
    let name_width = style.max_width.saturating_sub(decoration_width);
    let name = if name_width == 0 {
        name.as_str().into()
    } else {
        truncate_end(&name, name_width, "…")
    };
    let fill = palette.text_unselected.background;
    let mut parts = vec![
        style!(fill, background).paint(separator),
        text_style.paint(" "),
    ];
    if let Some(index) = index {
        let index_color = if tab.active {
            palette.ribbon_selected.emphasis_0
        } else {
            palette.text_unselected.emphasis_0
        };
        let index_style = if dimmed {
            text_style
        } else {
            let accent = style!(index_color, background).bold();
            if dragged {
                accent.italic()
            } else {
                accent
            }
        };
        parts.extend([
            text_style.paint("<"),
            index_style.paint(index),
            text_style.paint("> "),
        ]);
    }
    parts.push(text_style.paint(name.as_ref()));
    parts.push(text_style.paint(" "));
    if let Some(marker) = marker {
        parts.push(marker.paint());
    }
    if !cursors.is_empty() {
        parts.push(text_style.paint("["));
        parts.append(&mut cursors);
        parts.push(text_style.paint("]"));
    }
    parts.push(style!(background, fill).paint(separator));
    LinePart {
        part: ANSIStrings(&parts).to_string(),
        len: decoration_width + display_width(&name),
        target: Some(target),
    }
}

struct TabMarker {
    symbol: &'static str,
    style: Style,
}

impl TabMarker {
    fn for_tab(tab: &TabInfo, simplified: bool, base: Style) -> Option<Self> {
        if tab.attention.muted {
            return Some(Self {
                symbol: if simplified { "-" } else { "⊘" },
                style: base.dimmed(),
            });
        }
        let status = if tab.attention.status.is_counted() {
            tab.attention.status
        } else if tab.has_bell_notification || tab.is_flashing_bell {
            AttentionStatus::NeedsYou
        } else {
            return None;
        };
        Some(Self {
            symbol: status.marker(simplified),
            style: if matches!(status, AttentionStatus::NeedsYou | AttentionStatus::Failed) {
                base.bold()
            } else {
                base
            },
        })
    }

    fn width(&self) -> usize {
        display_width(self.symbol) + 1
    }

    fn paint(&self) -> ANSIString<'static> {
        self.style.paint(format!("{} ", self.symbol))
    }
}
