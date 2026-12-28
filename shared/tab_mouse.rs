use std::cmp::{max, min};
use std::collections::BTreeMap;

#[cfg(test)]
use tests::{switch_tab_to, write_focus_command};
use zellij_tile::prelude::actions::Action;
use zellij_tile::prelude::plugin_api::plugin_command::ProtobufPluginCommand;
use zellij_tile::prelude::*;
#[cfg(not(test))]
use zellij_tile::shim::object_to_stdout as write_focus_command;

const TAB_DRAG_CONTEXT_KEY: &str = "bars_tab_drag";

pub(crate) type TabId = usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TabTarget {
    Tab {
        id: TabId,
        position: usize,
    },
    Overflow(usize),
    #[allow(dead_code, reason = "The compact bar has no new-tab button")]
    NewTab,
    #[allow(dead_code, reason = "Only the compact bar shows a mode label")]
    Mode(InputMode),
    Breadcrumb,
    SessionIndicator,
}

impl TabTarget {
    fn position(self) -> Option<usize> {
        match self {
            Self::Tab { position, .. } | Self::Overflow(position) => Some(position),
            Self::NewTab | Self::Mode(_) | Self::Breadcrumb | Self::SessionIndicator => None,
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct LinePart {
    pub(crate) part: String,
    pub(crate) len: usize,
    pub(crate) target: Option<TabTarget>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClickTarget {
    Tab { position: usize },
    Empty,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PendingMove {
    tab_id: TabId,
    target_position: usize,
    request_id: u64,
}

#[derive(Debug, Default)]
enum DragMotion {
    #[default]
    Ready,
    Moving(PendingMove),
    AwaitingLayout,
}

#[derive(Debug, Default)]
struct TabDrag {
    tab_id: TabId,
    motion: DragMotion,
}

#[derive(Default, Debug)]
pub(crate) struct TabMouse {
    drag: Option<TabDrag>,
    focus_when_settled: Option<PendingMove>,
    next_move_request: u64,
    cols: usize,
    hover_col: Option<usize>,
    hovered: Option<TabTarget>,
    last_left_click: Option<ClickTarget>,
    disable_double_click_tab: bool,
    disable_double_click_empty: bool,
}

impl TabMouse {
    pub(crate) fn from_configuration(configuration: &BTreeMap<String, String>) -> Self {
        Self {
            disable_double_click_tab: configuration
                .get("double_click_tab")
                .is_some_and(|value| value.trim() == "none"),
            disable_double_click_empty: configuration
                .get("double_click_empty")
                .is_some_and(|value| value.trim() == "none"),
            ..Self::default()
        }
    }

    pub(crate) fn layout(
        &mut self,
        cols: usize,
        tabs: &[TabInfo],
        mut compose: impl FnMut(Option<TabTarget>, Option<TabId>) -> Vec<LinePart>,
    ) -> Vec<LinePart> {
        self.cols = cols;
        self.hover_col = self.hover_col.filter(|col| *col < cols);
        let previous = self.hover_col.and(self.hovered);
        let dragged_tab_id = self.drag.as_ref().map(|drag| drag.tab_id);
        let line = compose(previous, dragged_tab_id);
        self.hovered = self.hover_target(&line, tabs);
        if let Some(drag) = self.drag.as_mut() {
            if matches!(drag.motion, DragMotion::AwaitingLayout) {
                drag.motion = DragMotion::Ready;
            }
        }
        if self.hovered == previous {
            line
        } else {
            compose(self.hovered, dragged_tab_id)
        }
    }

    pub(crate) fn tabs_updated(&mut self, tabs: &[TabInfo]) -> bool {
        self.settle_move(tabs, |pending| {
            tabs.iter()
                .find(|tab| tab.tab_id == pending.tab_id)
                .is_none_or(|tab| tab.position == pending.target_position)
        })
    }

    pub(crate) fn action_completed(
        &mut self,
        action: Action,
        context: BTreeMap<String, String>,
        tabs: &[TabInfo],
    ) -> bool {
        let Action::MoveTabToPosition { id, position } = action else {
            return false;
        };
        let request_id = context
            .get(TAB_DRAG_CONTEXT_KEY)
            .and_then(|id| id.parse::<u64>().ok());
        self.settle_move(tabs, |pending| {
            request_id == Some(pending.request_id)
                && (id, position) == (pending.tab_id as u64, pending.target_position as u64)
        })
    }

    pub(crate) fn handle(
        &mut self,
        event: Mouse,
        line: &[LinePart],
        tabs: &[TabInfo],
        active_tab_number: usize,
    ) -> bool {
        match event {
            Mouse::LeftClick(_, col) => {
                let hover_changed = self.update_hover(line, tabs, col);
                let was_dragging = self.drag.take().is_some();
                self.focus_when_settled = None;
                self.last_left_click = Some(click_target(line, col));
                match part_at(line, col).and_then(|part| part.target) {
                    Some(TabTarget::Tab { id, .. }) => {
                        self.drag = Some(TabDrag {
                            tab_id: id,
                            motion: DragMotion::Ready,
                        });
                    },
                    Some(TabTarget::Overflow(position)) => switch_tab_to(position as u32 + 1),
                    Some(TabTarget::NewTab) => open_new_tab(),
                    Some(TabTarget::Mode(base)) => switch_to_input_mode(&base),
                    Some(TabTarget::Breadcrumb) => focus_host_session(),
                    Some(TabTarget::SessionIndicator) => {
                        run_action(Action::ToggleSessionCard, BTreeMap::new());
                    },
                    None => {},
                }
                hover_changed || was_dragging || self.drag.is_some()
            },
            Mouse::Hold(_, col) => {
                self.record_hover(col);
                self.move_dragged_tab(line, col);
                false
            },
            Mouse::Release(_, col) => {
                let hover_changed = self.update_hover(line, tabs, col);
                let Some(drag) = self.drag.take() else {
                    return hover_changed;
                };
                // Let the in-flight reorder settle before switching tabs.
                if let DragMotion::Moving(pending) = drag.motion {
                    self.focus_when_settled = Some(pending);
                } else {
                    focus_tab(tabs, drag.tab_id);
                }
                true
            },
            Mouse::Hover(_, col) => self.update_hover(line, tabs, col),
            Mouse::DoubleClick(_, col) => {
                let was_dragging = self.drag.take().is_some();
                self.focus_when_settled = None;
                self.double_click(line, col, tabs);
                was_dragging
            },
            Mouse::RightClick(row, col) => {
                let target = part_at(line, col)
                    .and_then(|part| part.target?.position())
                    .map_or(ContextMenuTarget::Bar, ContextMenuTarget::Tab);
                open_context_menu(target, row.max(0) as usize, col);
                false
            },
            Mouse::ScrollUp(_) => {
                switch_tab_to(max(active_tab_number.saturating_sub(1), 1) as u32);
                false
            },
            Mouse::ScrollDown(_) => {
                switch_tab_to(min(active_tab_number + 1, tabs.len()) as u32);
                false
            },
            _ => false,
        }
    }

    fn record_hover(&mut self, col: usize) {
        self.hover_col = (col < self.cols).then_some(col);
    }

    fn hover_target(&self, line: &[LinePart], tabs: &[TabInfo]) -> Option<TabTarget> {
        let target = part_at(line, self.hover_col?)?.target?;
        match target {
            TabTarget::Tab { id, .. } if tabs.iter().any(|tab| tab.tab_id == id && tab.active) => {
                None
            },
            TabTarget::Overflow(_) => None,
            _ => Some(target),
        }
    }

    fn update_hover(&mut self, line: &[LinePart], tabs: &[TabInfo], col: usize) -> bool {
        self.record_hover(col);
        let target = self.hover_target(line, tabs);
        std::mem::replace(&mut self.hovered, target) != target
    }

    fn move_dragged_tab(&mut self, line: &[LinePart], col: usize) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        if !matches!(drag.motion, DragMotion::Ready) {
            return;
        }
        let Some(position) = drag_target_at(line, col, drag.tab_id) else {
            return;
        };
        self.next_move_request += 1;
        drag.motion = DragMotion::Moving(PendingMove {
            tab_id: drag.tab_id,
            target_position: position,
            request_id: self.next_move_request,
        });
        run_action(
            Action::MoveTabToPosition {
                id: drag.tab_id as u64,
                position: position as u64,
            },
            BTreeMap::from([(
                TAB_DRAG_CONTEXT_KEY.to_owned(),
                self.next_move_request.to_string(),
            )]),
        );
    }

    fn settle_move(&mut self, tabs: &[TabInfo], settled: impl Fn(PendingMove) -> bool) -> bool {
        if let Some(pending) = self.focus_when_settled.filter(|pending| settled(*pending)) {
            self.focus_when_settled = None;
            focus_tab(tabs, pending.tab_id);
        }
        if let Some(drag) = self.drag.as_mut() {
            if matches!(drag.motion, DragMotion::Moving(pending) if settled(pending)) {
                drag.motion = DragMotion::AwaitingLayout;
                return true;
            }
        }
        false
    }

    fn double_click(&mut self, line: &[LinePart], col: usize, tabs: &[TabInfo]) {
        let target = click_target(line, col);
        if self.last_left_click.take() != Some(target) {
            return;
        }
        match target {
            ClickTarget::Tab { position } if !self.disable_double_click_tab => {
                if let Some(tab) = tabs.iter().find(|tab| tab.position == position) {
                    if !tab.active {
                        switch_tab_to(position as u32 + 1);
                    }
                    run_action(
                        Action::StartRenameTabByTabId {
                            id: tab.tab_id as u64,
                        },
                        BTreeMap::new(),
                    );
                }
            },
            ClickTarget::Empty if !self.disable_double_click_empty => open_new_tab(),
            _ => {},
        }
    }
}

fn focus_tab(tabs: &[TabInfo], id: TabId) {
    if tabs.iter().any(|tab| tab.tab_id == id && !tab.active) {
        // Zellij 0.46 exposes SwitchTabToId on the plugin wire, without a tile shim.
        let command = ProtobufPluginCommand::try_from(PluginCommand::SwitchTabToId(id as u64))
            .expect("SwitchTabToId is supported by the Zellij plugin protocol");
        write_focus_command(&command.encode_to_vec());
        #[cfg(target_arch = "wasm32")]
        unsafe {
            host_run_plugin_command();
        }
    }
}

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "zellij")]
extern "C" {
    fn host_run_plugin_command();
}

fn open_new_tab() {
    run_action(
        Action::NewTab {
            tiled_layout: None,
            floating_layouts: vec![],
            swap_tiled_layouts: None,
            swap_floating_layouts: None,
            tab_name: None,
            should_change_focus_to_new_tab: true,
            cwd: None,
            initial_panes: None,
            first_pane_unblock_condition: None,
        },
        BTreeMap::new(),
    );
}

fn part_at(line: &[LinePart], mut col: usize) -> Option<&LinePart> {
    for part in line {
        if col < part.len {
            return Some(part);
        }
        col -= part.len;
    }
    None
}

fn click_target(line: &[LinePart], col: usize) -> ClickTarget {
    match part_at(line, col) {
        None => ClickTarget::Empty,
        Some(part) => match part.target {
            Some(target) => target
                .position()
                .map_or(ClickTarget::Other, |position| ClickTarget::Tab { position }),
            None if is_blank(&part.part) => ClickTarget::Empty,
            None => ClickTarget::Other,
        },
    }
}

fn is_blank(text: &str) -> bool {
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.next_if_eq(&'[').is_some() {
            while let Some(next) = chars.next() {
                if ('\x40'..='\x7e').contains(&next) {
                    break;
                }
            }
        } else if !c.is_whitespace() {
            return false;
        }
    }
    true
}

fn drag_target_at(line: &[LinePart], col: usize, source: TabId) -> Option<usize> {
    let mut start = 0;
    let mut source_span = None;
    let mut hovered = None;
    for part in line {
        let end = start + part.len;
        if let Some(TabTarget::Tab { id, position }) = part.target {
            if id == source {
                source_span = Some((start, end));
            }
            if (start..end).contains(&col) {
                hovered = Some((position, start, end));
            }
        }
        start = end;
    }

    let (source_start, source_end) = source_span?;
    let (target, target_start, target_end) = hovered?;
    let source_width = source_end - source_start;
    // Match Zellij's threshold: move once the dragged tab would still be under the mouse.
    let reaches_left = col < source_start && col - target_start < source_width;
    let reaches_right = col >= source_end && target_end - col <= source_width;
    (reaches_left || reaches_right).then_some(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    thread_local! {
        static FOCUS_COMMANDS: RefCell<Vec<PluginCommand>> = const { RefCell::new(Vec::new()) };
    }

    pub(super) fn switch_tab_to(number: u32) {
        FOCUS_COMMANDS
            .with_borrow_mut(|commands| commands.push(PluginCommand::SwitchTabTo(number)));
    }

    pub(super) fn write_focus_command(bytes: &[u8]) {
        let command = ProtobufPluginCommand::decode(bytes)
            .unwrap()
            .try_into()
            .unwrap();
        FOCUS_COMMANDS.with_borrow_mut(|commands| commands.push(command));
    }

    fn tabs(ids: &[usize]) -> Vec<TabInfo> {
        ids.iter()
            .enumerate()
            .map(|(position, &tab_id)| TabInfo {
                tab_id,
                position,
                active: tab_id == 30,
                ..Default::default()
            })
            .collect()
    }

    fn line(tabs: &[TabInfo]) -> Vec<LinePart> {
        let padding = LinePart {
            part: "\x1b[48;5;0m   \x1b[0m".into(),
            len: 3,
            ..Default::default()
        };
        std::iter::once(padding)
            .chain(tabs.iter().map(|tab| LinePart {
                len: if tab.tab_id == 20 { 12 } else { 4 },
                target: Some(TabTarget::Tab {
                    id: tab.tab_id,
                    position: tab.position,
                }),
                ..Default::default()
            }))
            .collect()
    }

    fn pending(mouse: &TabMouse) -> Option<PendingMove> {
        match mouse.drag.as_ref()?.motion {
            DragMotion::Moving(pending) => Some(pending),
            _ => None,
        }
    }

    fn complete(mouse: &mut TabMouse, pending: PendingMove, tabs: &[TabInfo]) -> bool {
        mouse.action_completed(
            Action::MoveTabToPosition {
                id: pending.tab_id as u64,
                position: pending.target_position as u64,
            },
            BTreeMap::from([(
                TAB_DRAG_CONTEXT_KEY.to_owned(),
                pending.request_id.to_string(),
            )]),
            tabs,
        )
    }

    #[test]
    fn wheel_switches_left_on_up_and_right_on_down_without_wrapping() {
        let mut mouse = TabMouse::default();
        let tabs = tabs(&[10, 30, 20]);
        for (event, active, expected) in [
            (Mouse::ScrollUp(1), 2, 1),
            (Mouse::ScrollDown(1), 2, 3),
            (Mouse::ScrollUp(1), 1, 1),
            (Mouse::ScrollDown(1), 3, 3),
        ] {
            mouse.handle(event, &[], &tabs, active);
            let commands = FOCUS_COMMANDS.take();
            assert!(
                matches!(commands.as_slice(), [PluginCommand::SwitchTabTo(n)] if *n == expected),
                "expected tab {expected}, got {commands:?}"
            );
        }
    }

    #[test]
    fn moves_on_hold_and_waits_for_the_updated_layout_before_moving_again() {
        let mut mouse = TabMouse::default();
        let initial_tabs = tabs(&[10, 20, 30]);
        let initial_line = mouse.layout(24, &initial_tabs, |_, _| line(&initial_tabs));
        mouse.handle(Mouse::LeftClick(0, 4), &initial_line, &initial_tabs, 3);
        assert!(!mouse.handle(Mouse::Hold(0, 14), &initial_line, &initial_tabs, 3));
        assert_eq!(
            mouse.hovered,
            Some(TabTarget::Tab {
                id: 10,
                position: 0
            })
        );
        assert!(pending(&mouse).is_none());
        assert!(!mouse.handle(Mouse::Hold(0, 15), &initial_line, &initial_tabs, 3));
        let first_move = pending(&mouse).unwrap();
        assert_eq!(first_move.target_position, 1);
        mouse.handle(Mouse::Hold(0, 21), &initial_line, &initial_tabs, 3);
        assert_eq!(pending(&mouse), Some(first_move));

        let updated_tabs = tabs(&[20, 10, 30]);
        assert!(mouse.tabs_updated(&updated_tabs));
        mouse.handle(Mouse::Hold(0, 21), &initial_line, &updated_tabs, 3);
        assert!(pending(&mouse).is_none());

        let updated_line = mouse.layout(24, &updated_tabs, |_, _| line(&updated_tabs));
        mouse.handle(Mouse::Hold(0, 15), &updated_line, &updated_tabs, 3);
        assert!(pending(&mouse).is_none());
        mouse.handle(Mouse::Hold(0, 21), &updated_line, &updated_tabs, 3);
        assert_eq!(pending(&mouse).unwrap().target_position, 2);
    }

    #[test]
    fn release_before_tab_update_focuses_the_dragged_id_when_the_move_completes() {
        let mut mouse = TabMouse::default();
        let initial_tabs = tabs(&[10, 20, 30]);
        let line = mouse.layout(24, &initial_tabs, |_, _| line(&initial_tabs));
        mouse.handle(Mouse::LeftClick(0, 4), &line, &initial_tabs, 3);
        mouse.handle(Mouse::Hold(0, 15), &line, &initial_tabs, 3);
        let first_move = pending(&mouse).unwrap();
        mouse.handle(Mouse::Release(1, 1), &line, &initial_tabs, 3);
        assert!(mouse.drag.is_none());
        assert_eq!(mouse.focus_when_settled, Some(first_move));
        assert!(FOCUS_COMMANDS.take().is_empty());
        assert!(!complete(&mut mouse, first_move, &initial_tabs));
        assert!(mouse.focus_when_settled.is_none());
        let commands = FOCUS_COMMANDS.take();
        assert!(
            matches!(commands.as_slice(), [PluginCommand::SwitchTabToId(10)]),
            "{commands:?}"
        );
        assert!(!mouse.tabs_updated(&tabs(&[20, 10, 30])));
        assert!(FOCUS_COMMANDS.take().is_empty());
    }

    #[test]
    fn a_new_drag_ignores_an_old_request_for_the_same_move() {
        let mut mouse = TabMouse::default();
        let tabs = tabs(&[10, 20, 30]);
        let line = mouse.layout(24, &tabs, |_, _| line(&tabs));
        mouse.handle(Mouse::LeftClick(0, 4), &line, &tabs, 3);
        mouse.handle(Mouse::Hold(0, 15), &line, &tabs, 3);
        let old = pending(&mouse).unwrap();
        mouse.handle(Mouse::Release(0, 15), &line, &tabs, 3);
        mouse.handle(Mouse::LeftClick(0, 4), &line, &tabs, 3);
        mouse.handle(Mouse::Hold(0, 15), &line, &tabs, 3);
        let new = pending(&mouse).unwrap();

        assert_ne!(old.request_id, new.request_id);
        assert!(mouse.focus_when_settled.is_none());
        assert!(!complete(&mut mouse, old, &tabs));
        assert_eq!(pending(&mouse), Some(new));
        assert!(complete(&mut mouse, new, &tabs));
        assert!(pending(&mouse).is_none());
    }

    #[test]
    fn leaving_the_bar_clears_hover_before_a_resize() {
        let mut mouse = TabMouse::default();
        let narrow_tabs = tabs(&[10]);
        let narrow_line = mouse.layout(8, &narrow_tabs, |_, _| line(&narrow_tabs));
        assert!(mouse.handle(Mouse::Hover(0, 4), &narrow_line, &narrow_tabs, 1));
        assert!(mouse.handle(Mouse::Hover(0, 8), &narrow_line, &narrow_tabs, 1));
        assert_eq!(mouse.hover_col, None);

        let wide_tabs = tabs(&[10, 20, 30]);
        let wide_line = mouse.layout(24, &wide_tabs, |_, _| line(&wide_tabs));
        assert_eq!(mouse.hovered, None);
        assert!(!mouse.handle(Mouse::Hover(0, 21), &wide_line, &wide_tabs, 3));
        assert_eq!(mouse.hovered, None);
    }

    #[test]
    fn centered_padding_and_overflow_are_not_drag_targets() {
        let tabs = tabs(&[10, 20, 30]);
        let mut line = line(&tabs);
        line[3].target = Some(TabTarget::Overflow(2));
        assert_eq!(drag_target_at(&line, 1, 10), None);
        assert_eq!(drag_target_at(&line, 20, 10), None);
        assert_eq!(drag_target_at(&line, 4, 20), Some(0));
        assert_eq!(click_target(&line, 1), ClickTarget::Empty);
        assert_eq!(click_target(&line, 20), ClickTarget::Tab { position: 2 });
    }
}
