use super::*;
use crate::tab_mouse::TabTarget;

fn active_tab() -> TabInfo {
    TabInfo {
        name: "Work".into(),
        active: true,
        ..Default::default()
    }
}

#[test]
fn waits_for_the_first_mode_update_even_when_it_matches_the_default() {
    let mut state = State::default();
    state.update(Event::TabUpdate(vec![active_tab()]));
    state.render(1, 80);
    assert!(state.tab_line.is_empty());

    assert!(state.update(Event::ModeUpdate(ModeInfo::default())));
    state.render(1, 80);
    assert!(!state.tab_line.is_empty());
    assert!(!state.update(Event::ModeUpdate(ModeInfo::default())));
}

#[test]
fn panel_messages_redraw_both_bars_when_visibility_changes() {
    let mut state = State::default();
    let mut message = PipeMessage::new(
        PipeSource::Plugin(1),
        "session_panel_size",
        &Some("card".into()),
        &None,
        false,
    );
    assert!(state.pipe(message.clone()));
    assert!(!state.pipe(message.clone()));
    message.payload = None;
    assert!(state.pipe(message));
}

#[test]
fn always_keeps_the_zellij_prefix_on_tiny_panes() {
    let mut state = State::default();
    let mut mode = ModeInfo::default();
    mode.session_name = Some("session".into());
    state.update(Event::ModeUpdate(mode));
    state.update(Event::TabUpdate(vec![active_tab()]));
    for cols in [12, 8, 7, 5, 1] {
        state.render(1, cols);
        let visible_prefix = &PREFIX_TEXT[..cols.min(PREFIX_TEXT.len())];
        assert!(
            state
                .tab_line
                .first()
                .is_some_and(|p| p.part.contains(visible_prefix) && p.len == visible_prefix.len()),
            "{cols} columns"
        );
        assert!(state.tab_line.iter().all(|p| !p.part.contains("(session)")));
        if cols <= PREFIX_TEXT.len() {
            assert_eq!(state.tab_line.len(), 1, "{cols} columns");
            assert_eq!(state.tab_line[0].target, None);
        }
    }
}

#[test]
fn shows_fullscreen_ancestry_and_releases_its_columns_after_resize() {
    let mut state = State::default();
    let mut mode = ModeInfo::default();
    mode.session_name = Some("inner".into());
    mode.session_ancestry = vec!["外层".into(), "middle".into()];
    mode.host_fullscreen = Some(true);
    state.update(Event::ModeUpdate(mode.clone()));
    state.update(Event::TabUpdate(vec![active_tab()]));
    state.render(1, 100);
    let ancestor = &state.tab_line[1];
    assert!(ancestor.part.contains("(外层 ▸ middle ▸ "));
    assert_eq!(
        ancestor.len,
        zellij_tile::graphemes::display_width("(外层 ▸ middle ▸ ")
    );
    assert_eq!(ancestor.target, Some(TabTarget::Breadcrumb));
    assert_eq!(state.tab_line[2].target, None);
    let end = state.tab_line[0].len + ancestor.len;
    assert!(state.update(Event::Mouse(Mouse::Hover(0, end - 1))));
    state.render(1, 100);
    let hovered_name = state.tab_line[2].part.clone();
    assert!(state.update(Event::Mouse(Mouse::Hover(0, end))));
    state.render(1, 100);
    assert_ne!(state.tab_line[2].part, hovered_name);

    state.render(1, 22);
    assert!(state.tab_line.iter().all(|p| !p.part.contains("middle")));
    assert!(state
        .tab_line
        .iter()
        .all(|p| p.target != Some(TabTarget::Breadcrumb)));
    mode.style.hide_session_name = true;
    state.update(Event::ModeUpdate(mode.clone()));
    state.render(1, 100);
    assert!(state
        .tab_line
        .iter()
        .all(|p| p.target != Some(TabTarget::Breadcrumb)));
    mode.host_fullscreen = Some(false);
    mode.style.hide_session_name = false;
    state.update(Event::ModeUpdate(mode));
    state.render(1, 100);
    assert!(state.tab_line.iter().any(|p| p.part.contains("(inner)")));
    assert!(state.tab_line.iter().all(|p| !p.part.contains("middle")));
}

#[test]
fn centers_tabs_at_full_width_and_preserves_narrow_overflow() {
    let mut state = State {
        has_mode_info: true,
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

#[test]
fn fits_a_numbered_grapheme_label_before_the_session_prefix() {
    let family = "👩‍👩‍👧‍👦";
    let mut state = State {
        has_mode_info: true,
        tabs: vec![TabInfo {
            name: format!("{family}很长的标签名称需要截断"),
            active: true,
            ..Default::default()
        }],
        show_tab_indices: true,
        ..Default::default()
    };
    state.mode_info.capabilities.arrow_fonts = true;
    state.mode_info.session_name = Some("hide this session name before the active tab".into());
    state.render(1, 24);

    let tab = state
        .tab_line
        .iter()
        .find(|part| matches!(part.target, Some(TabTarget::Tab { position: 0, .. })))
        .unwrap();
    assert!(tab.part.contains(family));
    assert!(tab.part.contains("…"));
    assert!(tab.part.contains('1'));
    assert!(state
        .tab_line
        .iter()
        .all(|part| !part.part.contains("hide this")));
    assert!(state.tab_line.iter().map(|part| part.len).sum::<usize>() <= 24);
}

#[test]
fn shows_native_attention_and_mute_markers() {
    let mut state = State {
        has_mode_info: true,
        tabs: vec![
            TabInfo {
                name: "Muted".into(),
                active: true,
                attention: TabAttention {
                    muted: true,
                    status: AttentionStatus::Failed,
                    ..Default::default()
                },
                ..Default::default()
            },
            TabInfo {
                name: "Bell".into(),
                tab_id: 1,
                position: 1,
                has_bell_notification: true,
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    state.mode_info.capabilities.arrow_fonts = true;
    state.render(1, 80);
    let mut tabs = state
        .tab_line
        .iter()
        .filter(|part| matches!(part.target, Some(TabTarget::Tab { .. })));
    assert!(tabs.next().unwrap().part.contains("- "));
    assert!(tabs.next().unwrap().part.contains("! "));
}

#[test]
fn dims_nested_tabs_and_uses_multiplayer_display_slots() {
    let mut state = State {
        has_mode_info: true,
        tabs: vec![TabInfo {
            name: "Work".into(),
            active: true,
            other_focused_clients: vec![2, 3],
            other_focused_client_slots: vec![1],
            ..Default::default()
        }],
        ..Default::default()
    };
    state.mode_info.capabilities.arrow_fonts = true;
    state.mode_info.session_ascended = Some(true);
    state.mode_info.style.colors.ribbon_unselected.background = PaletteColor::EightBit(37);
    state.mode_info.style.colors.ribbon_selected.background = PaletteColor::EightBit(71);
    state.render(1, 80);

    let tab = state
        .tab_line
        .iter()
        .find(|part| matches!(part.target, Some(TabTarget::Tab { .. })))
        .unwrap();
    assert_eq!(tab.len, " Work [ ]".len());
    assert!(tab.part.contains("\x1b[3;"));
    assert!(tab.part.contains("48;5;37"));
    assert!(!tab.part.contains("48;5;71"));
}

#[test]
fn preserves_the_label_when_no_name_columns_are_available() {
    let mode = ModeInfo::default();
    for show_indices in [false, true] {
        let tabs = render_tabs(
            &[active_tab()],
            TabStyle {
                mode: &mode,
                max_width: 1,
                show_indices,
                hovered: None,
                dragged_tab_id: None,
            },
        );
        assert!(tabs[0].part.contains("Work"));
    }
}

#[test]
fn nested_prefix_uses_each_bars_native_style_and_session_spacing() {
    use crate::bar_line::{dim_style, BarKind, BarStyle};
    use zellij_tile_utils::style;

    let mode = ModeInfo {
        session_ascended: Some(true),
        ..Default::default()
    };
    let colors = mode.style.colors.text_unselected;
    let standard =
        BarStyle::new(BarKind::Standard, &mode, 80).session_prefix(Some("work"), 80, None);
    let dim = dim_style(colors.background);
    assert_eq!(standard[0].part, dim.paint(" Zellij ").to_string());
    assert_eq!(standard[1].part, dim.paint("(work) ").to_string());

    let compact = BarStyle::new(BarKind::Compact, &mode, 80).session_prefix(Some("work"), 80, None);
    let italic = style!(colors.base, colors.background).italic();
    assert_eq!(compact[0].part, italic.paint(" Zellij ").to_string());
    assert_eq!(compact[1].part, italic.paint("(work)").to_string());
}
