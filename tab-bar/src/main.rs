#[path = "../../shared/bar_line.rs"]
mod bar_line;
mod line;
#[path = "../../shared/session_indicator.rs"]
mod session_indicator;
#[path = "../../shared/tab.rs"]
mod tab;
#[path = "../../shared/tab_mouse.rs"]
mod tab_mouse;

use std::collections::BTreeMap;

use session_indicator::SessionIndicator;
use tab_mouse::{LinePart, TabMouse};
use zellij_tile::graphemes::display_width;
use zellij_tile::prelude::*;

use crate::bar_line::PREFIX_TEXT;
use crate::line::{tab_line, TabLineStyle};
use crate::tab::{render_tabs, TabStyle};

#[derive(Default, Debug)]
struct State {
    tabs: Vec<TabInfo>,
    active_tab_number: usize,
    tab_mouse: TabMouse,
    mode_info: ModeInfo,
    has_mode_info: bool,
    tab_line: Vec<LinePart>,
    status_width: usize,
    session_indicator: SessionIndicator,
    active_pane_scroll: Option<(usize, usize)>,
    hints: BTreeMap<usize, StyledText>,
    hint_timeouts: usize,
    show_tab_indices: bool,
    cached_keybinds: KeybindsVec,
}

const BAR_EVENTS: &[EventType] = &[
    EventType::TabUpdate,
    EventType::ModeUpdate,
    EventType::Mouse,
    EventType::ActionComplete,
    EventType::PermissionRequestResult,
    EventType::InitialKeybinds,
    EventType::SessionCountsUpdate,
    EventType::GlobalAttentionUpdate,
    EventType::ActivePaneScroll,
    EventType::HintText,
    EventType::Timer,
    EventType::InputReceived,
];

register_plugin!(State);

impl ZellijPlugin for State {
    fn load(&mut self, configuration: BTreeMap<String, String>) {
        self.show_tab_indices = configuration
            .get("show_tab_indices")
            .map(|s| s == "true")
            .unwrap_or(false);
        self.tab_mouse = TabMouse::from_configuration(&configuration);
        // Request the permissions needed to display, switch, and reorder tabs.
        // NOTE: Don't call set_selectable(false) here - we need to remain selectable
        // so the user can focus this pane and grant permission
        request_permission(&[
            PermissionType::ReadApplicationState,
            PermissionType::ChangeApplicationState,
            PermissionType::RunActionsAsUser,
        ]);
        subscribe(BAR_EVENTS);
    }

    fn update(&mut self, event: Event) -> bool {
        let mut should_render = false;
        match event {
            Event::InitialKeybinds(keybinds) => {
                self.cached_keybinds = keybinds;
                if !self.cached_keybinds.is_empty() {
                    self.mode_info.keybinds = self.cached_keybinds.clone();
                }
                should_render = true;
            },
            Event::ModeUpdate(mut mode_info) => {
                if mode_info.keybinds.is_empty() && !self.cached_keybinds.is_empty() {
                    mode_info.keybinds = self.cached_keybinds.clone();
                } else if !mode_info.keybinds.is_empty() {
                    self.cached_keybinds = mode_info.keybinds.clone();
                }
                should_render = !self.has_mode_info || self.mode_info != mode_info;
                self.has_mode_info = true;
                self.mode_info = mode_info;
            },
            Event::TabUpdate(tabs) => {
                if let Some(active_tab_index) = tabs.iter().position(|t| t.active) {
                    let active_tab_number = active_tab_index + 1;

                    if self.active_tab_number != active_tab_number || self.tabs != tabs {
                        should_render = true;
                    }
                    self.active_tab_number = active_tab_number;
                    self.tabs = tabs;
                    should_render |= self.tab_mouse.tabs_updated(&self.tabs);
                } else {
                    eprintln!("Could not find active tab.");
                }
            },
            Event::ActionComplete(action, _, context) => {
                should_render = self.tab_mouse.action_completed(action, context, &self.tabs);
            },
            Event::Mouse(mouse_event) => {
                should_render = self.tab_mouse.handle(
                    mouse_event,
                    &self.tab_line,
                    &self.tabs,
                    self.active_tab_number,
                );
            },
            event @ (Event::SessionCountsUpdate(_) | Event::GlobalAttentionUpdate(_)) => {
                should_render = self.session_indicator.update(event);
            },
            Event::ActivePaneScroll(scroll) => {
                should_render = std::mem::replace(&mut self.active_pane_scroll, scroll) != scroll;
            },
            Event::HintText(hints) => {
                should_render = self.hints != hints;
                self.hints = hints;
                if !self.hints.is_empty() {
                    self.hint_timeouts += 1;
                    set_timeout(5.0);
                }
            },
            Event::Timer(_) => {
                self.hint_timeouts = self.hint_timeouts.saturating_sub(1);
                if self.hint_timeouts == 0 && !self.hints.is_empty() {
                    self.hints.clear();
                    should_render = true;
                }
            },
            Event::InputReceived => {
                should_render = !self.hints.is_empty();
                self.hints.clear();
            },
            Event::PermissionRequestResult(PermissionStatus::Granted) => {
                // Now that permission is granted, make pane non-selectable (normal tab-bar behavior)
                set_selectable(false);
                // Re-subscribe to events after permission is granted
                subscribe(BAR_EVENTS);
                should_render = true;
            },
            Event::PermissionRequestResult(PermissionStatus::Denied) => {
                eprintln!(
                    "Tab bar requires all requested permissions. Grant them in a new session to enable the bar."
                );
            },
            _ => {
                eprintln!("Got unrecognized event: {:?}", event);
            },
        }
        should_render && self.has_mode_info && !self.tabs.is_empty()
    }

    fn pipe(&mut self, message: PipeMessage) -> bool {
        self.session_indicator.handle_pipe(&message)
    }

    fn render(&mut self, _rows: usize, cols: usize) {
        if !self.has_mode_info || self.tabs.is_empty() {
            return;
        }
        let active = self.tabs.iter().position(|tab| tab.active).unwrap_or(0);
        let max_width = cols.saturating_sub(1 + display_width(PREFIX_TEXT));
        self.tab_line = self
            .tab_mouse
            .layout(cols, &self.tabs, |hovered, dragged_tab_id| {
                let tabs = render_tabs(
                    &self.tabs,
                    TabStyle {
                        mode: &self.mode_info,
                        max_width,
                        show_indices: self.show_tab_indices,
                        hovered,
                        dragged_tab_id,
                    },
                );
                tab_line(
                    tabs,
                    active,
                    cols,
                    TabLineStyle {
                        mode: &self.mode_info,
                        session_indicator: &self.session_indicator,
                        scroll: self.active_pane_scroll,
                        hints: &self.hints,
                        hovered,
                        dragging: dragged_tab_id.is_some(),
                    },
                    &mut self.status_width,
                )
            });

        let output = self
            .tab_line
            .iter()
            .fold(String::new(), |output, part| output + &part.part);

        match self.mode_info.style.colors.text_unselected.background {
            PaletteColor::Rgb((r, g, b)) => {
                print!("{}\u{1b}[48;2;{};{};{}m\u{1b}[0K", output, r, g, b);
            },
            PaletteColor::EightBit(color) => {
                print!("{}\u{1b}[48;5;{}m\u{1b}[0K", output, color);
            },
        }
    }
}

#[cfg(test)]
#[path = "../../shared/tab_layout_tests.rs"]
mod tab_layout_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tab_mouse::TabTarget;

    #[test]
    fn dismissing_a_hint_keeps_the_tabs_in_place_until_release() {
        let mut state = State {
            has_mode_info: true,
            show_tab_indices: true,
            ..Default::default()
        };
        state.mode_info.capabilities.arrow_fonts = true;
        let tabs = ["Alpha", "LongMiddleLabel", "Gamma"]
            .into_iter()
            .enumerate()
            .map(|(position, name)| TabInfo {
                position,
                tab_id: position,
                name: name.into(),
                active: position == 2,
                ..Default::default()
            })
            .collect();
        state.update(Event::TabUpdate(tabs));
        let first_tab_col = |line: &[LinePart]| {
            line.iter()
                .take_while(|part| !matches!(part.target, Some(TabTarget::Tab { .. })))
                .map(|part| part.len)
                .sum::<usize>()
        };
        state.render(1, 120);
        let centered = first_tab_col(&state.tab_line);
        state.update(Event::HintText(BTreeMap::from([(
            48,
            "x".repeat(48).into(),
        )])));
        state.render(1, 120);
        let with_hint = first_tab_col(&state.tab_line);
        assert!(with_hint < centered);

        state.update(Event::Mouse(Mouse::LeftClick(0, with_hint + 1)));
        state.update(Event::InputReceived);
        state.render(1, 120);
        assert_eq!(first_tab_col(&state.tab_line), with_hint);
        assert!(state.hints.is_empty());

        state.update(Event::Mouse(Mouse::Release(1, 0)));
        state.render(1, 120);
        assert_eq!(first_tab_col(&state.tab_line), centered);
    }
}
