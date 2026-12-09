use std::collections::BTreeMap;

use zellij_tile::prelude::actions::Action;
use zellij_tile::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TabTarget {
    Tab { id: usize, position: usize },
    Overflow(usize),
}

#[derive(Debug, Default)]
pub(crate) struct LinePart {
    pub(crate) part: String,
    pub(crate) len: usize,
    pub(crate) target: Option<TabTarget>,
}

#[derive(Default, Debug)]
pub(crate) struct TabMouse {
    pressed: Option<(isize, TabTarget)>,
    preview_position: Option<usize>,
    width: usize,
}

#[derive(Debug, PartialEq, Eq)]
enum DropAction {
    Move { id: usize, position: usize },
    Switch(u32),
}

impl TabMouse {
    pub(crate) fn cancel_drag(&mut self) {
        self.pressed = None;
        self.preview_position = None;
    }

    pub(crate) fn set_width(&mut self, cols: usize) {
        if self.width != cols {
            self.cancel_drag();
            self.width = cols;
        }
    }

    pub(crate) fn handle(&mut self, event: Mouse, line: &[LinePart], tabs: &[TabInfo]) -> bool {
        match event {
            Mouse::LeftClick(row, col) => {
                self.pressed = target_at(line, col).map(|target| (row, target));
                self.preview_position.take().is_some()
            },
            Mouse::RightClick(row, col) => {
                if let Some(TabTarget::Tab { id, .. }) = target_at(line, col) {
                    if let Some(tab) = tabs.iter().find(|tab| tab.tab_id == id) {
                        open_context_menu(
                            ContextMenuTarget::Tab(tab.position),
                            row.max(0) as usize,
                            col,
                        );
                    }
                }
                false
            },
            Mouse::Hold(row, col) => {
                let Some((start_row, TabTarget::Tab { id: source, .. })) = self.pressed else {
                    return false;
                };
                if row != start_row || !matches!(target_at(line, col), Some(TabTarget::Tab { .. }))
                {
                    return self.preview_position.take().is_some();
                }
                let Some(position) = drag_target_at(line, col, source) else {
                    return false;
                };
                let preview = tabs
                    .get(position)
                    .filter(|tab| tab.tab_id != source)
                    .map(|_| position);
                let changed = self.preview_position != preview;
                self.preview_position = preview;
                changed
            },
            Mouse::Release(row, col) => {
                let preview = self.preview_position.take();
                let Some((start_row, source)) = self.pressed.take() else {
                    return false;
                };
                if start_row != row {
                    return preview.is_some();
                }
                match drop_action_at(line, col, source, preview, tabs) {
                    Some(DropAction::Move { id, position }) => {
                        run_action(
                            Action::MoveTabToPosition {
                                id: id as u64,
                                position: position as u64,
                            },
                            BTreeMap::new(),
                        );
                        // Let TabUpdate replace the preview without flashing the old order.
                        return false;
                    },
                    Some(DropAction::Switch(index)) => switch_tab_to(index),
                    None => {},
                }
                preview.is_some()
            },
            _ => false,
        }
    }

    pub(crate) fn tabs_for_render<'a>(&self, tabs: &'a [TabInfo]) -> Vec<&'a TabInfo> {
        let mut ordered: Vec<_> = tabs.iter().collect();
        if let (Some((_, TabTarget::Tab { id: source, .. })), Some(position)) = (
            self.pressed,
            self.preview_position.filter(|&pos| pos < tabs.len()),
        ) {
            if let Some(index) = ordered.iter().position(|tab| tab.tab_id == source) {
                let tab = ordered.remove(index);
                ordered.insert(position, tab);
            }
        }
        ordered
    }

    pub(crate) fn update_preview_line(&self, line: &mut [LinePart], tabs: &mut [LinePart]) -> bool {
        if self.preview_position.is_none() {
            return false;
        }
        let mut visible = line.iter().filter_map(|part| match part.target {
            Some(TabTarget::Tab { position, .. }) => Some((position, part.len)),
            _ => None,
        });
        let Some((old_width, new_width)) =
            visible.try_fold((0, 0), |(old_width, new_width), (position, len)| {
                Some((old_width + len, new_width + tabs.get(position)?.len))
            })
        else {
            return false;
        };
        if old_width == 0
            || old_width != new_width
            || line.iter().map(|part| part.len).sum::<usize>() > self.width
        {
            return false;
        }
        // Keep the same visible slots so a preview cannot hide the dragged tab.
        for part in line {
            if let Some(TabTarget::Tab { position, .. }) = part.target {
                *part = std::mem::take(&mut tabs[position]);
            }
        }
        true
    }
}

fn target_at(line: &[LinePart], mut col: usize) -> Option<TabTarget> {
    for part in line {
        if col < part.len {
            return part.target;
        }
        col -= part.len;
    }
    None
}

fn drag_target_at(line: &[LinePart], col: usize, source: usize) -> Option<usize> {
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
    // Wait until the dragged tab would still be under the mouse after moving it.
    let reaches_left = col < source_start && col - target_start < source_width;
    let reaches_right = col >= source_end && target_end - col <= source_width;
    (reaches_left || reaches_right).then_some(target)
}

fn drop_action_at(
    line: &[LinePart],
    col: usize,
    source: TabTarget,
    preview: Option<usize>,
    tabs: &[TabInfo],
) -> Option<DropAction> {
    match (source, target_at(line, col)?) {
        (TabTarget::Tab { id, .. }, TabTarget::Tab { id: target_id, .. }) => {
            let tab = tabs.iter().find(|tab| tab.tab_id == id)?;
            match drag_target_at(line, col, id).or(preview) {
                Some(position) => (position < tabs.len() && position != tab.position)
                    .then_some(DropAction::Move { id, position }),
                None => (id == target_id && !tab.active)
                    .then_some(DropAction::Switch(tab.position as u32 + 1)),
            }
        },
        (TabTarget::Overflow(source), TabTarget::Overflow(target)) if source == target => {
            Some(DropAction::Switch(target as u32 + 1))
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_tabs() -> Vec<TabInfo> {
        [10, 20, 30]
            .into_iter()
            .enumerate()
            .map(|(position, tab_id)| TabInfo {
                tab_id,
                position,
                ..Default::default()
            })
            .collect()
    }

    fn rendered_line(mouse: &TabMouse, tabs: &[TabInfo]) -> Vec<LinePart> {
        mouse
            .tabs_for_render(tabs)
            .into_iter()
            .enumerate()
            .map(|(position, tab)| LinePart {
                len: if tab.tab_id == 20 { 12 } else { 4 },
                target: Some(TabTarget::Tab {
                    id: tab.tab_id,
                    position,
                }),
                ..Default::default()
            })
            .collect()
    }

    #[test]
    fn previews_reordering_in_both_directions_and_cancels_on_release_outside() {
        let mut mouse = TabMouse::default();
        let tabs = test_tabs();
        let order = |mouse: &TabMouse| {
            mouse
                .tabs_for_render(&tabs)
                .into_iter()
                .map(|tab| tab.tab_id)
                .collect::<Vec<_>>()
        };

        let line = rendered_line(&mouse, &tabs);
        assert!(!mouse.handle(Mouse::LeftClick(0, 1), &line, &tabs));
        assert!(!mouse.handle(Mouse::Hold(0, 7), &line, &tabs));
        assert!(mouse.handle(Mouse::Hold(0, 13), &line, &tabs));
        assert_eq!(order(&mouse), [20, 10, 30]);

        let line = rendered_line(&mouse, &tabs);
        assert!(!mouse.handle(Mouse::Hold(0, 13), &line, &tabs));
        assert!(mouse.handle(Mouse::Hold(0, 18), &line, &tabs));
        assert_eq!(order(&mouse), [20, 30, 10]);

        let line = rendered_line(&mouse, &tabs);
        assert!(mouse.handle(Mouse::Hold(0, 14), &line, &tabs));
        assert_eq!(order(&mouse), [20, 10, 30]);
        let line = rendered_line(&mouse, &tabs);
        assert!(mouse.handle(Mouse::Release(1, 14), &line, &tabs));
        assert_eq!(order(&mouse), [10, 20, 30]);
    }

    #[test]
    fn drop_uses_the_drag_threshold_at_the_final_mouse_position() {
        let mut mouse = TabMouse::default();
        let tabs = test_tabs();
        let line = rendered_line(&mouse, &tabs);
        let source = target_at(&line, 1).unwrap();
        mouse.handle(Mouse::LeftClick(0, 1), &line, &tabs);
        assert_eq!(drop_action_at(&line, 7, source, None, &tabs), None);

        assert!(mouse.handle(Mouse::Hold(0, 13), &line, &tabs));
        let line = rendered_line(&mouse, &tabs);
        let preview = mouse.preview_position;
        assert_eq!(
            drop_action_at(&line, 13, source, preview, &tabs),
            Some(DropAction::Move {
                id: 10,
                position: 1
            })
        );
        assert_eq!(
            drop_action_at(&line, 18, source, preview, &tabs),
            Some(DropAction::Move {
                id: 10,
                position: 2
            })
        );
    }

    #[test]
    fn drag_preview_keeps_the_visible_slots_and_overflow_marker() {
        let mut mouse = TabMouse::default();
        mouse.set_width(20);
        let tabs = test_tabs();
        let mut line = rendered_line(&mouse, &tabs);
        line[2].target = Some(TabTarget::Overflow(2));

        mouse.handle(Mouse::LeftClick(0, 1), &line, &tabs);
        assert!(mouse.handle(Mouse::Hold(0, 13), &line, &tabs));
        let mut preview_tabs = rendered_line(&mouse, &tabs);
        assert!(mouse.update_preview_line(&mut line, &mut preview_tabs));
        assert_eq!(
            line[0].target,
            Some(TabTarget::Tab {
                id: 20,
                position: 0
            })
        );
        assert_eq!(
            line[1].target,
            Some(TabTarget::Tab {
                id: 10,
                position: 1
            })
        );
        assert_eq!(line[2].target, Some(TabTarget::Overflow(2)));
    }

    #[test]
    fn leaving_the_tab_area_hides_the_preview_until_the_pointer_reenters() {
        let mut mouse = TabMouse::default();
        let tabs = test_tabs();
        let mut line = rendered_line(&mouse, &tabs);
        line[2].target = Some(TabTarget::Overflow(2));

        mouse.handle(Mouse::LeftClick(0, 1), &line, &tabs);
        assert!(mouse.handle(Mouse::Hold(0, 13), &line, &tabs));
        assert!(mouse.handle(Mouse::Hold(0, 17), &line, &tabs));
        assert_eq!(mouse.preview_position, None);
        assert!(mouse.handle(Mouse::Hold(0, 13), &line, &tabs));
        assert!(mouse.handle(Mouse::Hold(0, 21), &line, &tabs));
        assert_eq!(mouse.preview_position, None);
        assert!(!mouse.handle(Mouse::Release(0, 21), &line, &tabs));
        assert!(mouse.pressed.is_none());
    }

    #[test]
    fn resizing_cancels_a_drag_and_its_preview() {
        let mut mouse = TabMouse::default();
        mouse.set_width(20);
        let tabs = test_tabs();
        let line = rendered_line(&mouse, &tabs);
        mouse.handle(Mouse::LeftClick(0, 1), &line, &tabs);
        assert!(mouse.handle(Mouse::Hold(0, 13), &line, &tabs));

        mouse.set_width(20);
        assert_eq!(mouse.preview_position, Some(1));
        mouse.set_width(30);
        assert_eq!(mouse.preview_position, None);
        assert!(!mouse.handle(Mouse::Release(0, 13), &line, &tabs));
    }
}
