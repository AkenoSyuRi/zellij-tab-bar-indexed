use std::ops::Range;

use zellij_tile::graphemes::display_width;
use zellij_tile::prelude::*;

use crate::tab_mouse::{LinePart, TabTarget};

const DROPDOWN_CHROME_WIDTH: usize = 6;

#[derive(Debug, Default)]
pub(crate) struct SessionIndicator {
    global: Option<GlobalAttention>,
    counts_ready: bool,
    panel_open: bool,
    manager_plugin_id: Option<u32>,
}

impl SessionIndicator {
    pub(crate) fn update(&mut self, event: Event) -> bool {
        match event {
            Event::GlobalAttentionUpdate(global) => {
                let changed = self.global.as_ref() != Some(&global);
                self.global = Some(global);
                changed && self.counts_ready
            },
            Event::SessionCountsUpdate(_) => !std::mem::replace(&mut self.counts_ready, true),
            _ => false,
        }
    }

    pub(crate) fn handle_pipe(&mut self, message: &PipeMessage) -> bool {
        if message.name != "session_panel_size" {
            return false;
        }
        let open = matches!(message.payload.as_deref(), Some("card" | "manager"));
        let plugin_id = message.args.get("plugin_id").and_then(|id| id.parse().ok());
        if !open
            && plugin_id.is_some()
            && self.manager_plugin_id.is_some()
            && plugin_id != self.manager_plugin_id
        {
            return false;
        }
        self.manager_plugin_id = if open { plugin_id } else { None };
        std::mem::replace(&mut self.panel_open, open) != open
    }

    pub(crate) fn render(
        &self,
        cols: usize,
        available: usize,
        simplified: bool,
        hovered: bool,
    ) -> Option<LinePart> {
        let global = self.global.as_ref().filter(|_| self.counts_ready)?;
        let running = global.running();
        let mut variants = vec![
            IndicatorText::plain(format!("{running} running")),
            IndicatorText::plain(running.to_string()),
        ];
        if !global.attention_disabled {
            let watch_results = global
                .items
                .iter()
                .filter(|item| item.item.attention.from_watch && !item.is_muted())
                .count();
            if watch_results > 0 {
                variants = watch_variants(watch_results, running, simplified);
            } else if let Some((status, count)) = global.top() {
                variants = attention_variants(status, count, running, simplified);
            }
        }
        let indicator = variants
            .into_iter()
            .find(|text| text.width() <= available)?;
        let len = indicator.width();
        let value = indicator.styled();
        let arrow = match (self.panel_open, simplified) {
            (false, false) => "▾",
            (true, false) => "▴",
            (false, true) => "v",
            (true, true) => "^",
        };
        let dropdown = Dropdown::new("", vec![indicator.text])
            .accent_brackets()
            .arrow(arrow)
            .styled_value(value)
            .hover_emphasis()
            .bold_value();
        let mut dropdown = if hovered {
            dropdown.hovered()
        } else {
            dropdown
        };
        Some(LinePart {
            part: dropdown.serialize(cols - len, 0, len),
            len,
            target: Some(TabTarget::SessionIndicator),
        })
    }
}

#[derive(Clone, Copy)]
enum IndicatorColor {
    Level(usize),
    Error,
    Success,
}

struct IndicatorText {
    text: String,
    emphasis: Option<(IndicatorColor, Range<usize>)>,
}

impl IndicatorText {
    fn plain(text: String) -> Self {
        Self {
            text,
            emphasis: None,
        }
    }

    fn width(&self) -> usize {
        display_width(&self.text) + DROPDOWN_CHROME_WIDTH
    }

    fn styled(&self) -> Text {
        let value = Text::from(&self.text);
        match &self.emphasis {
            Some((IndicatorColor::Level(level), range)) => value.color_range(*level, range.clone()),
            Some((IndicatorColor::Error, range)) => value.error_color_range(range.clone()),
            Some((IndicatorColor::Success, range)) => value.success_color_range(range.clone()),
            None => value,
        }
    }
}

fn watch_variants(count: usize, running: usize, simplified: bool) -> Vec<IndicatorText> {
    let symbol = if simplified { "@" } else { "◉" };
    let head = format!("{symbol} {count}");
    let head_len = head.chars().count();
    let words = if count == 1 {
        "watch alert"
    } else {
        "watch alerts"
    };
    let words_len = head_len + 1 + words.chars().count();
    let colored = |text, end| IndicatorText {
        text,
        emphasis: Some((IndicatorColor::Level(1), 0..end)),
    };
    vec![
        colored(format!("{head} {words} · {running} running"), words_len),
        colored(format!("{head} {words}"), words_len),
        colored(format!("{head} · {running}"), head_len),
        colored(head, head_len),
        colored(symbol.to_owned(), symbol.chars().count()),
    ]
}

fn attention_variants(
    status: AttentionStatus,
    count: usize,
    running: usize,
    simplified: bool,
) -> Vec<IndicatorText> {
    let (words, color) = match status {
        AttentionStatus::NeedsYou => ("need you", IndicatorColor::Level(0)),
        AttentionStatus::Failed => ("failed", IndicatorColor::Error),
        AttentionStatus::Done => ("done", IndicatorColor::Success),
        AttentionStatus::Working => ("working", IndicatorColor::Level(1)),
        _ => ("", IndicatorColor::Level(1)),
    };
    let symbol = status.marker(simplified);
    let head = format!("{symbol} {count}");
    let head_len = head.chars().count();
    let colored = |text, end| IndicatorText {
        text,
        emphasis: Some((color, 0..end)),
    };
    vec![
        colored(
            format!("{head} {words} · {running} running"),
            head_len + 1 + words.chars().count(),
        ),
        colored(format!("{head} · {running}"), head_len),
        colored(head, head_len),
        colored(symbol.to_owned(), symbol.chars().count()),
    ]
}
