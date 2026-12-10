use std::collections::BTreeMap;

use zellij_tile::graphemes::display_width;
use zellij_tile::prelude::*;
use zellij_tile_utils::style;

use crate::bar_line::{append_padding, displayed_session_name, line_width, BarKind, BarStyle};
use crate::session_indicator::SessionIndicator;
use crate::tab_mouse::{LinePart, TabTarget};

pub(crate) struct TabLineStyle<'a> {
    pub(crate) mode: &'a ModeInfo,
    pub(crate) session_indicator: &'a SessionIndicator,
    pub(crate) scroll: Option<(usize, usize)>,
    pub(crate) hints: &'a BTreeMap<usize, StyledText>,
    pub(crate) hovered: Option<TabTarget>,
    pub(crate) dragging: bool,
}

pub(crate) fn tab_line(
    all_tabs: Vec<LinePart>,
    active_tab_index: usize,
    pane_cols: usize,
    style: TabLineStyle<'_>,
    status_width: &mut usize,
) -> Vec<LinePart> {
    let bar = BarStyle::new(BarKind::Standard, style.mode, pane_cols);
    let cols = bar.available_cols();
    let active_width = all_tabs[active_tab_index].len;
    let prefix = bar.session_prefix(
        displayed_session_name(style.mode),
        cols.saturating_sub(active_width),
        style.hovered,
    );
    let prefix_width = line_width(&prefix);
    if prefix_width + active_width > cols {
        return prefix;
    }
    let palette = style.mode.style.colors;
    let budget = cols - prefix_width - active_width;
    let budget = if style.dragging {
        budget.min(*status_width)
    } else {
        budget
    };
    let indicators = right_elements(&style, cols, budget, bar.dimmed);
    let width = line_width(&indicators);
    let mut right = Vec::new();
    if style.dragging {
        // A dismissed hint must not move the tabs underneath a held pointer.
        append_padding(
            &mut right,
            palette.text_unselected.background,
            budget - width,
        );
    } else {
        *status_width = width;
    }
    right.extend(indicators);
    let highlight_button = style.hovered == Some(TabTarget::NewTab)
        || (style.mode.capabilities.arrow_fonts && all_tabs.len() % 2 == 1);
    let colors = if highlight_button && !bar.dimmed {
        palette.ribbon_hover_style()
    } else {
        palette.ribbon_unselected
    };
    let button = bar.ribbon(" + ", colors, TabTarget::NewTab);
    let tabs = bar.visible_tabs(
        all_tabs,
        active_tab_index,
        cols - prefix_width - line_width(&right),
    );
    bar.center_tabs(prefix, tabs, Some(button), right)
}

fn right_elements(
    style: &TabLineStyle<'_>,
    cols: usize,
    budget: usize,
    dimmed: bool,
) -> Vec<LinePart> {
    if style.mode.pane_frame_style != Some(PaneFrameStyle::Full) {
        if let Some((_, hint)) = style.hints.range(..=budget).next_back() {
            let len = display_width(&hint.text);
            if len <= budget {
                let text = Text::from(hint.clone());
                let text = if dimmed { text.disabled() } else { text };
                return vec![LinePart {
                    part: serialize_text(&text),
                    len,
                    target: None,
                }];
            }
        }
    }
    let palette = style.mode.style.colors;
    let scroll =
        style
            .scroll
            .filter(|&(position, _)| position > 0)
            .and_then(|(position, length)| {
                let text = format!("[ SCROLL {position}/{length} ]");
                let len = display_width(&text);
                let base = style!(
                    palette.text_unselected.base,
                    palette.text_unselected.background
                );
                let text_style = if dimmed { base.italic() } else { base.bold() };
                (len <= budget).then(|| LinePart {
                    part: text_style.paint(text).to_string(),
                    len,
                    target: None,
                })
            });
    let indicator = |available| {
        style.session_indicator.render(
            cols,
            available,
            style.mode.capabilities.arrow_fonts,
            style.hovered == Some(TabTarget::SessionIndicator),
        )
    };
    if let Some(scroll) = scroll {
        if let Some(indicator) = indicator(budget.saturating_sub(scroll.len + 1)) {
            let mut right = vec![scroll];
            append_padding(&mut right, palette.text_unselected.background, 1);
            right.push(indicator);
            return right;
        }
        return vec![indicator(budget).unwrap_or(scroll)];
    }
    indicator(budget).into_iter().collect()
}
