use super::*;

#[test]
fn centers_tabs_at_full_width_and_preserves_narrow_overflow() {
    let mut state = State {
        tabs: ["Work", "Test", "Docs"]
            .into_iter()
            .enumerate()
            .map(|(position, name)| TabInfo {
                position,
                name: name.into(),
                tab_id: position,
                active: position == 0,
                ..Default::default()
            })
            .collect(),
        show_tab_indices: true,
        ..Default::default()
    };
    state.mode_info.mode = InputMode::Normal;
    state.mode_info.capabilities.arrow_fonts = true;

    state.render(1, 100);
    let start: usize = state
        .tab_line
        .iter()
        .take_while(|part| part.target.is_none())
        .map(|part| part.len)
        .sum();
    let tabs_width: usize = state
        .tab_line
        .iter()
        .filter(|part| matches!(part.target, Some(TabTarget::Tab { .. })))
        .map(|part| part.len)
        .sum();
    assert_eq!(tabs_width, 30);
    assert_eq!(2 * start + tabs_width, 100);

    state.render(1, 34);
    assert!(state
        .tab_line
        .iter()
        .any(|part| part.target == Some(TabTarget::Overflow(1))));
}
