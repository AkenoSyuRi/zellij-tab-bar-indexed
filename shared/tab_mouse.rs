use std::collections::BTreeMap;

use zellij_tile::prelude::actions::Action;
use zellij_tile::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TabTarget {
    Tab(usize),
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
}

impl TabMouse {
    pub(crate) fn handle(&mut self, event: Mouse, line: &[LinePart], tabs: &[TabInfo]) {
        match event {
            Mouse::LeftClick(row, col) => {
                self.pressed = target_at(line, col).map(|target| (row, target));
            },
            Mouse::Release(row, col) => {
                let Some((start_row, source)) = self.pressed.take() else {
                    return;
                };
                if let Some(target) = target_at(line, col).filter(|_| start_row == row) {
                    drop_on(source, target, tabs);
                }
            },
            _ => {},
        }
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

fn drop_on(source: TabTarget, target: TabTarget, tabs: &[TabInfo]) {
    match (source, target) {
        (TabTarget::Tab(source_id), TabTarget::Tab(target_id)) => {
            let Some(source_tab) = tabs.iter().find(|tab| tab.tab_id == source_id) else {
                return;
            };
            if source_id == target_id {
                if !source_tab.active {
                    switch_tab_to(source_tab.position as u32 + 1);
                }
            } else if let Some(target_tab) = tabs.iter().find(|tab| tab.tab_id == target_id) {
                run_action(
                    Action::MoveTabToPosition {
                        id: source_id as u64,
                        position: target_tab.position as u64,
                    },
                    BTreeMap::new(),
                );
            }
        },
        (TabTarget::Overflow(source), TabTarget::Overflow(target)) if source == target => {
            switch_tab_to(target as u32 + 1);
        },
        _ => {},
    }
}
