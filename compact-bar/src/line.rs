use zellij_tile::graphemes::display_width;
use zellij_tile::prelude::*;
use zellij_tile_utils::style;

use crate::bar_line::{dim_style, displayed_session_name, line_width, BarKind, BarStyle};
use crate::session_indicator::SessionIndicator;
use crate::tab_mouse::{LinePart, TabTarget};

pub(crate) struct TabLineStyle<'a> {
    pub(crate) mode: &'a ModeInfo,
    pub(crate) session_indicator: &'a SessionIndicator,
    pub(crate) tooltip_key: Option<&'a str>,
    pub(crate) tooltip_active: bool,
    pub(crate) hovered: Option<TabTarget>,
}

pub(crate) fn tab_line(
    all_tabs: Vec<LinePart>,
    active_tab_index: usize,
    cols: usize,
    style: TabLineStyle<'_>,
) -> Vec<LinePart> {
    let bar = BarStyle::new(BarKind::Compact, style.mode, cols);
    let build_prefix = |name: Option<&str>, budget: usize| {
        let mut prefix = bar.session_prefix(name, budget, style.hovered);
        let mode = mode_label(style.mode, bar.dimmed);
        if line_width(&prefix) + mode.len <= budget {
            prefix.push(mode);
        }
        prefix
    };
    let active_width = all_tabs[active_tab_index].len;
    let mut prefix = build_prefix(displayed_session_name(style.mode), cols);
    if line_width(&prefix) + active_width > cols {
        prefix = build_prefix(None, cols.saturating_sub(active_width));
    }
    let tab_budget = cols.saturating_sub(line_width(&prefix));
    if active_width > tab_budget {
        return prefix;
    }
    let tabs = bar.visible_tabs(all_tabs, active_tab_index, tab_budget);
    let right = right_elements(&style, cols, tab_budget - line_width(&tabs), bar.dimmed);
    bar.center_tabs(prefix, tabs, None, right)
}

fn mode_label(mode: &ModeInfo, dimmed: bool) -> LinePart {
    let colors = mode.style.colors.text_unselected;
    let text = format!(" {} ", format!("{:?}", mode.mode).to_uppercase());
    let style = if dimmed {
        style!(colors.base, colors.background).italic()
    } else {
        let color = match mode.mode {
            InputMode::Locked => colors.emphasis_3,
            InputMode::Normal => colors.emphasis_2,
            _ => colors.emphasis_0,
        };
        style!(color, colors.background).bold()
    };
    let base_mode = mode.base_mode.unwrap_or(InputMode::Normal);
    LinePart::styled(
        &text,
        style,
        (mode.mode != base_mode).then_some(TabTarget::Mode(base_mode)),
    )
}

fn right_elements(
    style: &TabLineStyle<'_>,
    cols: usize,
    available: usize,
    dimmed: bool,
) -> Vec<LinePart> {
    if dimmed {
        return nested_hint(style.mode, available).into_iter().collect();
    }
    let mut parts = Vec::new();
    if let Some(key) = style.tooltip_key {
        let len = display_width(key) + display_width("Tooltip") + 6;
        if len <= available {
            let key = Text::from(key).color_all(3).opaque();
            let ribbon = Text::from("Tooltip");
            let ribbon = if style.tooltip_active {
                ribbon.selected()
            } else {
                ribbon
            };
            parts.push(LinePart {
                part: format!("{} {}", serialize_text(&key), serialize_ribbon(&ribbon)),
                len,
                target: None,
            });
        }
    }
    parts.extend(style.session_indicator.render(
        cols,
        available - line_width(&parts),
        style.mode.capabilities.arrow_fonts,
        style.hovered == Some(TabTarget::SessionIndicator),
    ));
    parts
}

fn nested_hint(mode: &ModeInfo, budget: usize) -> Option<LinePart> {
    let (title, keys, compact) = if mode.session_dimmed == Some(true) {
        ("Ascend", &mode.nested_ascend_keys, " nested session")
    } else {
        ("Descend", &mode.nested_descend_keys, " host session")
    };
    let colors = mode.style.colors.text_unselected;
    let hint_style = dim_style(colors.background).italic();
    let prefix = format!(" {title}: ");
    let keys_text: Vec<_> = if keys.is_empty() {
        vec!["<unbound>".to_owned()]
    } else {
        keys.iter().map(|key| format!("<{key}>")).collect()
    };
    let len = display_width(&prefix)
        + keys_text
            .iter()
            .map(|key| display_width(key))
            .sum::<usize>()
        + 3 * (keys_text.len() - 1);
    if len > budget {
        return (display_width(compact) <= budget)
            .then(|| LinePart::styled(compact, hint_style, None));
    }
    let key_style = if keys.is_empty() {
        hint_style
    } else {
        style!(colors.emphasis_0, colors.background).bold()
    };
    let separator = style!(colors.base, colors.background)
        .paint(" + ")
        .to_string();
    let keys = keys_text
        .iter()
        .map(|key| key_style.paint(key).to_string())
        .collect::<Vec<_>>()
        .join(&separator);
    Some(LinePart {
        part: format!("{}{keys}", hint_style.paint(&prefix)),
        len,
        target: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_hint_highlights_bound_keys_and_fits_the_short_fallback() {
        let mut mode = ModeInfo {
            session_dimmed: Some(true),
            nested_ascend_keys: vec!["Ctrl a".parse().unwrap(), "d".parse().unwrap()],
            ..Default::default()
        };
        let colors = mode.style.colors.text_unselected;
        let key_style = style!(colors.emphasis_0, colors.background).bold();
        let hint = nested_hint(&mode, 80).unwrap();
        for key in &mode.nested_ascend_keys {
            assert!(hint
                .part
                .contains(&key_style.paint(format!("<{key}>")).to_string()));
        }
        assert!(hint.part.contains(
            &style!(colors.base, colors.background)
                .paint(" + ")
                .to_string()
        ));
        let short = " nested session";
        assert_eq!(nested_hint(&mode, short.len()).unwrap().len, short.len());
        assert!(nested_hint(&mode, short.len() - 1).is_none());

        mode.session_dimmed = None;
        mode.session_ascended = Some(true);
        let hint = nested_hint(&mode, 80).unwrap();
        assert!(hint.part.contains("Descend: "));
        assert!(hint.part.contains(
            &dim_style(colors.background)
                .italic()
                .paint("<unbound>")
                .to_string()
        ));
    }
}
