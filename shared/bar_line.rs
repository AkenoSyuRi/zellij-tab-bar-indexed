use std::collections::VecDeque;

use ansi_term::{ANSIStrings, Color, Style};
use zellij_tile::graphemes::{display_width, prefix_within};
use zellij_tile::prelude::*;
use zellij_tile_utils::style;

use crate::tab_mouse::{LinePart, TabTarget};

pub(crate) const PREFIX_TEXT: &str = " Zellij ";

pub(crate) fn tab_separator(capabilities: PluginCapabilities) -> &'static str {
    if capabilities.arrow_fonts {
        ""
    } else {
        ""
    }
}

pub(crate) fn session_dimmed(mode: &ModeInfo) -> bool {
    mode.session_ascended == Some(true) || mode.session_dimmed == Some(true)
}

pub(crate) fn displayed_session_name(mode: &ModeInfo) -> Option<&str> {
    if mode.mode == InputMode::RenameSession {
        Some(
            mode.session_name
                .as_deref()
                .filter(|name| !name.is_empty())
                .unwrap_or("Enter name..."),
        )
    } else if mode.style.hide_session_name {
        None
    } else {
        mode.session_name.as_deref()
    }
}

pub(crate) fn dim_style(background: PaletteColor) -> Style {
    let background = match background {
        PaletteColor::Rgb((r, g, b)) => Color::RGB(r, g, b),
        PaletteColor::EightBit(c) => Color::Fixed(c),
    };
    Style::new().on(background).dimmed()
}

impl LinePart {
    pub(crate) fn styled(text: &str, style: Style, target: Option<TabTarget>) -> Self {
        Self {
            part: style.paint(text).to_string(),
            len: display_width(text),
            target,
        }
    }
}

pub(crate) fn line_width(parts: &[LinePart]) -> usize {
    parts.iter().map(|part| part.len).sum()
}

pub(crate) fn append_padding(parts: &mut Vec<LinePart>, background: PaletteColor, len: usize) {
    if len > 0 {
        parts.push(LinePart {
            part: style!(background, background)
                .paint(" ".repeat(len))
                .to_string(),
            len,
            target: None,
        });
    }
}

#[derive(PartialEq, Eq)]
pub(crate) enum BarKind {
    Standard,
    Compact,
}

enum Side {
    Left,
    Right,
}

pub(crate) struct BarStyle<'a> {
    mode: &'a ModeInfo,
    kind: BarKind,
    pane_cols: usize,
    pub(crate) dimmed: bool,
}

impl<'a> BarStyle<'a> {
    pub(crate) fn new(kind: BarKind, mode: &'a ModeInfo, pane_cols: usize) -> Self {
        Self {
            mode,
            kind,
            pane_cols,
            dimmed: session_dimmed(mode),
        }
    }

    pub(crate) fn available_cols(&self) -> usize {
        self.pane_cols
            .saturating_sub(usize::from(self.kind == BarKind::Standard))
    }

    pub(crate) fn session_prefix(
        &self,
        name: Option<&str>,
        budget: usize,
        hovered: Option<TabTarget>,
    ) -> Vec<LinePart> {
        let colors = self.mode.style.colors.text_unselected;
        let base = style!(colors.base, colors.background);
        let prefix_style = if !self.dimmed {
            base.bold()
        } else if self.kind == BarKind::Compact {
            base.italic()
        } else {
            dim_style(colors.background)
        };
        let (label, _) = prefix_within(PREFIX_TEXT, self.pane_cols);
        let mut parts = vec![LinePart::styled(label, prefix_style, None)];
        let Some(name) = name else { return parts };
        let remaining = budget.saturating_sub(parts[0].len);
        let ancestry = &self.mode.session_ancestry;
        if self.mode.host_fullscreen != Some(true) || ancestry.is_empty() {
            let label = if self.kind == BarKind::Compact {
                format!("({name})")
            } else {
                format!("({name}) ")
            };
            if display_width(&label) <= remaining {
                parts.push(LinePart::styled(&label, prefix_style, None));
            }
            return parts;
        }

        let ancestors = format!("({} ▸ ", ancestry.join(" ▸ "));
        if display_width(&ancestors) + display_width(name) + 2 <= remaining {
            let breadcrumb_style = |style: Style| {
                if self.dimmed {
                    dim_style(colors.background)
                } else {
                    style
                }
            };
            let name_style = style!(colors.emphasis_0, colors.background).bold();
            let hover_style = |style: Style| {
                breadcrumb_style(if hovered == Some(TabTarget::Breadcrumb) {
                    style.italic()
                } else {
                    style
                })
            };
            parts.extend([
                LinePart::styled(
                    &ancestors,
                    breadcrumb_style(base.italic()),
                    Some(TabTarget::Breadcrumb),
                ),
                LinePart::styled(name, hover_style(name_style), None),
                LinePart::styled(") ", hover_style(base.bold()), None),
            ]);
        }
        parts
    }

    pub(crate) fn ribbon(
        &self,
        text: &str,
        colors: StyleDeclaration,
        target: TabTarget,
    ) -> LinePart {
        let separator = tab_separator(self.mode.capabilities);
        let fill = self.mode.style.colors.text_unselected.background;
        let base = style!(colors.base, colors.background);
        let text_style = if self.dimmed {
            base.italic()
        } else {
            base.bold()
        };
        let parts = [
            style!(fill, colors.background).paint(separator),
            text_style.paint(text),
            style!(colors.background, fill).paint(separator),
        ];
        LinePart {
            part: ANSIStrings(&parts).to_string(),
            len: display_width(text) + 2 * display_width(separator),
            target: Some(target),
        }
    }

    fn overflow(&self, side: Side, count: usize, position: usize) -> LinePart {
        if count == 0 {
            return LinePart::default();
        }
        let count = if count < 10000 {
            count.to_string()
        } else {
            "many".into()
        };
        let text = match side {
            Side::Left => format!(" ← +{count} "),
            Side::Right => format!(" +{count} → "),
        };
        let palette = self.mode.style.colors;
        let mut colors = palette.ribbon_unselected;
        if self.kind == BarKind::Compact {
            colors.background = palette.text_selected.emphasis_0;
        }
        self.ribbon(&text, colors, TabTarget::Overflow(position))
    }

    pub(crate) fn visible_tabs(
        &self,
        mut tabs: Vec<LinePart>,
        active: usize,
        cols: usize,
    ) -> Vec<LinePart> {
        let mut right = tabs.split_off(active).into_iter();
        let mut left = tabs.into_iter();
        let active = right.next().unwrap();
        let mut used = active.len;
        let mut visible = VecDeque::from([active]);
        let (mut left_width, mut right_width) = (0, 0);
        loop {
            let left_more = self.overflow(Side::Left, left.len(), left.len().saturating_sub(1));
            let right_more = self.overflow(Side::Right, right.len(), left.len() + visible.len());
            let Some(room) = cols.checked_sub(used + left_more.len + right_more.len) else {
                break;
            };
            // The last hidden tab replaces its overflow indicator.
            let left_room = room + if left.len() == 1 { left_more.len } else { 0 };
            let right_room = room + if right.len() == 1 { right_more.len } else { 0 };
            let left_fits = left
                .as_slice()
                .last()
                .is_some_and(|tab| tab.len <= left_room);
            let right_fits = right
                .as_slice()
                .first()
                .is_some_and(|tab| tab.len <= right_room);
            if left_fits && (left_width <= right_width || !right_fits) {
                let tab = left.next_back().unwrap();
                left_width += tab.len;
                used += tab.len;
                visible.push_front(tab);
            } else if right_fits {
                let tab = right.next().unwrap();
                right_width += tab.len;
                used += tab.len;
                visible.push_back(tab);
            } else {
                visible.push_front(left_more);
                visible.push_back(right_more);
                break;
            }
        }
        visible.into()
    }

    pub(crate) fn center_tabs(
        &self,
        mut prefix: Vec<LinePart>,
        tabs: Vec<LinePart>,
        new_tab_button: Option<LinePart>,
        right: Vec<LinePart>,
    ) -> Vec<LinePart> {
        let prefix_width = line_width(&prefix);
        let tabs_width = line_width(&tabs);
        let room = self
            .available_cols()
            .saturating_sub(prefix_width + tabs_width + line_width(&right));
        let button = new_tab_button.filter(|part| part.len <= room);
        let room = room - button.as_ref().map_or(0, |part| part.len);
        let center_start = self.pane_cols.saturating_sub(tabs_width) / 2;
        let left_padding = center_start.saturating_sub(prefix_width).min(room);
        let background = self.mode.style.colors.text_unselected.background;
        append_padding(&mut prefix, background, left_padding);
        prefix.extend(tabs);
        prefix.extend(button);
        if !right.is_empty() {
            append_padding(&mut prefix, background, room - left_padding);
            prefix.extend(right);
        }
        prefix
    }
}
