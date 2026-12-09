mod line;
mod tab;
#[path = "../../shared/tab_mouse.rs"]
mod tab_mouse;

use std::cmp::{max, min};
use std::collections::BTreeMap;

use tab_mouse::{LinePart, TabMouse, TabTarget};
use zellij_tile::prelude::*;

use crate::line::tab_line;
use crate::tab::tab_style;

impl LinePart {
    fn append(&mut self, to_append: &LinePart) {
        self.part.push_str(&to_append.part);
        self.len += to_append.len;
    }
}

#[derive(Default, Debug)]
struct State {
    tabs: Vec<TabInfo>,
    active_tab_idx: usize,
    tab_mouse: TabMouse,
    mode_info: ModeInfo,
    tab_line: Vec<LinePart>,
    hide_swap_layout_indication: bool,
    show_tab_indices: bool,
    cached_keybinds: KeybindsVec,
}

static ARROW_SEPARATOR: &str = "";

register_plugin!(State);

impl ZellijPlugin for State {
    fn load(&mut self, configuration: BTreeMap<String, String>) {
        self.hide_swap_layout_indication = configuration
            .get("hide_swap_layout_indication")
            .map(|s| s == "true")
            .unwrap_or(false);
        self.show_tab_indices = configuration
            .get("show_tab_indices")
            .map(|s| s == "true")
            .unwrap_or(false);
        // Request the permissions needed to display, switch, and reorder tabs.
        // NOTE: Don't call set_selectable(false) here - we need to remain selectable
        // so the user can focus this pane and grant permission
        request_permission(&[
            PermissionType::ReadApplicationState,
            PermissionType::ChangeApplicationState,
            PermissionType::RunActionsAsUser,
        ]);
        subscribe(&[
            EventType::TabUpdate,
            EventType::ModeUpdate,
            EventType::Mouse,
            EventType::PermissionRequestResult,
            EventType::InitialKeybinds,
        ]);
    }

    fn update(&mut self, event: Event) -> bool {
        let is_mouse_event = matches!(&event, Event::Mouse(_));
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
                if self.mode_info != mode_info {
                    should_render = true;
                }
                self.mode_info = mode_info;
            },
            Event::TabUpdate(tabs) => {
                if let Some(active_tab_index) = tabs.iter().position(|t| t.active) {
                    // tabs are indexed starting from 1 so we need to add 1
                    let active_tab_idx = active_tab_index + 1;

                    if self.active_tab_idx != active_tab_idx || self.tabs != tabs {
                        should_render = true;
                    }
                    self.active_tab_idx = active_tab_idx;
                    self.tabs = tabs;
                } else {
                    eprintln!("Could not find active tab.");
                }
            },
            Event::Mouse(me) => match me {
                Mouse::ScrollUp(_) => {
                    switch_tab_to(min(self.active_tab_idx + 1, self.tabs.len()) as u32);
                },
                Mouse::ScrollDown(_) => {
                    switch_tab_to(max(self.active_tab_idx.saturating_sub(1), 1) as u32);
                },
                event => should_render = self.tab_mouse.handle(event, &self.tab_line, &self.tabs),
            },
            Event::PermissionRequestResult(PermissionStatus::Granted) => {
                // Now that permission is granted, make pane non-selectable (normal tab-bar behavior)
                set_selectable(false);
                // Re-subscribe to events after permission is granted
                subscribe(&[
                    EventType::TabUpdate,
                    EventType::ModeUpdate,
                    EventType::Mouse,
                    EventType::InitialKeybinds,
                ]);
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
        if self.tabs.is_empty() {
            // no need to render if we have no tabs, this can sometimes happen on startup before we
            // get the tab update and then we definitely don't want to render
            should_render = false;
        }
        if should_render && !is_mouse_event {
            self.tab_mouse.cancel_drag();
        }
        should_render
    }

    fn render(&mut self, _rows: usize, cols: usize) {
        if self.tabs.is_empty() {
            return;
        }
        self.tab_mouse.set_width(cols.saturating_sub(1));
        let mut all_tabs: Vec<LinePart> = vec![];
        let mut active_tab_index = 0;
        let mut is_alternate_tab = false;
        for (position, t) in self
            .tab_mouse
            .tabs_for_render(&self.tabs)
            .into_iter()
            .enumerate()
        {
            let mut tabname = t.name.clone();
            if t.active {
                if self.mode_info.mode == InputMode::RenameTab && tabname.is_empty() {
                    tabname = String::from("Enter name...");
                }
                active_tab_index = position;
            }
            let tab_index = if self.show_tab_indices {
                Some(position + 1)
            } else {
                None
            };
            let tab = tab_style(
                tabname,
                t,
                is_alternate_tab,
                self.mode_info.style.colors,
                self.mode_info.capabilities,
                tab_index,
            );
            is_alternate_tab = !is_alternate_tab;
            all_tabs.push(LinePart {
                target: Some(TabTarget::Tab {
                    id: t.tab_id,
                    position,
                }),
                ..tab
            });
        }

        let background = self.mode_info.style.colors.text_unselected.background;

        if !self
            .tab_mouse
            .update_preview_line(&mut self.tab_line, &mut all_tabs)
        {
            self.tab_line = tab_line(
                self.mode_info.session_name.as_deref(),
                all_tabs,
                active_tab_index,
                cols,
                self.mode_info.style.colors,
                self.mode_info.capabilities,
                self.mode_info.style.hide_session_name,
                self.tabs.iter().find(|t| t.active),
                &self.mode_info,
                self.hide_swap_layout_indication,
                &background,
            );
        }

        let output = self
            .tab_line
            .iter()
            .fold(String::new(), |output, part| output + &part.part);

        match background {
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
