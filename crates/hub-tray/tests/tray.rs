use hub_tray::{
    Language, TrayCommand, TrayController, TrayMenu, TrayMenuItem, TrayProfile, TrayState,
    MAX_LISTED_PROFILES,
};

fn profile(id: &str, name: &str) -> TrayProfile {
    TrayProfile {
        id: id.to_string(),
        name: name.to_string(),
    }
}

fn state() -> TrayState {
    TrayState {
        console_port: Some(17890),
        modules_detected: 3,
        profiles: vec![profile("default", "一般"), profile("game", "遊戲")],
        active_profile_id: "game".to_string(),
        ..TrayState::default()
    }
}

/// The menu as a user would read it.
fn read(items: &[TrayMenuItem]) -> Vec<String> {
    items
        .iter()
        .flat_map(|item| match item {
            TrayMenuItem::Status { label } => vec![format!("({label})")],
            TrayMenuItem::Command {
                label,
                is_checked,
                is_enabled,
                ..
            } => {
                let check = if *is_checked { "✓ " } else { "" };
                let grey = if *is_enabled { "" } else { " [grey]" };
                vec![format!("{check}{label}{grey}")]
            }
            TrayMenuItem::Submenu { label, items } => std::iter::once(format!("{label} >"))
                .chain(read(items).into_iter().map(|line| format!("  {line}")))
                .collect(),
            TrayMenuItem::Separator => vec!["---".to_string()],
        })
        .collect()
}

fn commands(menu: &TrayMenu) -> Vec<TrayCommand> {
    fn collect(items: &[TrayMenuItem], found: &mut Vec<TrayCommand>) {
        for item in items {
            match item {
                TrayMenuItem::Command { command, .. } => found.push(command.clone()),
                TrayMenuItem::Submenu { items, .. } => collect(items, found),
                TrayMenuItem::Status { .. } | TrayMenuItem::Separator => {}
            }
        }
    }
    let mut found = vec![];
    collect(&menu.items, &mut found);
    found
}

fn select(id: &str) -> TrayCommand {
    TrayCommand::SelectProfile { id: id.to_string() }
}

fn open(port: u16) -> TrayCommand {
    TrayCommand::OpenConsole {
        url: format!("http://127.0.0.1:{port}"),
    }
}

#[test]
fn the_everyday_menu_in_both_languages() {
    let mut controller = TrayController::new(state());
    let menu = controller.view().menu;
    assert_eq!(
        read(&menu.items),
        [
            "(運作中，找到 3 個模組)",
            "---",
            "開啟控制台",
            "切換設定檔 >",
            "  一般",
            "  ✓ 遊戲",
            "暫停控制",
            "---",
            "結束",
        ]
    );
    let expected = [
        open(17890),
        select("default"),
        select("game"),
        TrayCommand::Pause,
        TrayCommand::Shutdown,
    ];
    assert_eq!(commands(&menu), expected);

    let english = controller
        .update(TrayState {
            language: Language::English,
            modules_detected: 1,
            paused: true,
            official_software_running: true,
            ..state()
        })
        .unwrap();
    assert_eq!(
        read(&english.menu.items),
        [
            "(Paused, 1 module found)",
            "(The official software is also running, so keys may act twice)",
            "---",
            "Open control panel",
            "Switch profile >",
            "  一般",
            "  ✓ 遊戲",
            "Resume control",
            "---",
            "Quit",
        ]
    );
}

#[test]
fn a_starting_engine_has_a_short_menu() {
    let menu = TrayController::new(TrayState::default()).view().menu;
    assert_eq!(
        read(&menu.items),
        [
            "(還沒找到模組，請檢查連接線)",
            "---",
            "開啟控制台 [grey]",
            "暫停控制",
            "---",
            "結束",
        ]
    );
}

#[test]
fn only_visible_changes_lead_to_an_update() {
    let mut controller = TrayController::new(state());
    assert_eq!(controller.update(state()), None);

    // An id nobody sees, for a profile that is not active and not listed.
    let many = |last: &str| TrayState {
        profiles: (0..20)
            .map(|i| profile(&i.to_string(), "x"))
            .chain([profile(last, "x")])
            .collect(),
        active_profile_id: "0".to_string(),
        ..state()
    };
    assert!(controller.update(many("a")).is_some());
    assert_eq!(controller.update(many("b")), None);

    let changes: [fn(&mut TrayState); 6] = [
        |state| state.modules_detected = 4,
        |state| state.official_software_running = true,
        |state| state.paused = true,
        |state| state.active_profile_id = "default".to_string(),
        |state| state.console_port = None,
        |state| state.language = Language::English,
    ];
    for change in changes {
        let mut controller = TrayController::new(state());
        let mut changed = state();
        change(&mut changed);
        let update = controller.update(changed).unwrap();
        assert_eq!(update, controller.view());
    }
}

#[test]
fn clicks_from_an_outdated_menu_are_checked_again() {
    let mut controller = TrayController::new(state());
    let old_menu = commands(&controller.view().menu);
    controller.update(TrayState {
        console_port: Some(18000),
        paused: true,
        profiles: vec![profile("game", "遊戲")],
        ..state()
    });
    let results: Vec<_> = old_menu
        .iter()
        .map(|command| controller.activate(command))
        .collect();
    assert_eq!(
        results,
        [
            Some(open(18000)),
            None, // the profile was deleted
            None, // already active
            None, // already paused
            Some(TrayCommand::Shutdown),
        ]
    );
}

#[test]
fn a_command_leaves_the_menu_alone_until_the_engine_confirms() {
    let mut controller = TrayController::new(state());
    let before = controller.view();
    assert_eq!(
        controller.activate(&select("default")),
        Some(select("default"))
    );
    assert_eq!(
        controller.activate(&TrayCommand::Pause),
        Some(TrayCommand::Pause)
    );
    assert_eq!(controller.activate(&TrayCommand::Resume), None);
    assert_eq!(controller.view(), before);

    controller.update(TrayState {
        paused: true,
        console_port: None,
        ..state()
    });
    assert_eq!(
        controller.activate(&TrayCommand::Resume),
        Some(TrayCommand::Resume)
    );
    assert_eq!(controller.activate(&open(17890)), None);
}

#[test]
fn nothing_but_the_goodbye_is_left_after_shutdown() {
    let mut controller = TrayController::new(state());
    let all = commands(&controller.view().menu);
    assert_eq!(
        controller.activate(&TrayCommand::Shutdown),
        Some(TrayCommand::Shutdown)
    );
    assert_eq!(read(&controller.view().menu.items), ["(正在結束…)"]);
    for command in &all {
        assert_eq!(controller.activate(command), None);
    }
    // The engine letting go of its devices must not bring the menu back.
    let last = TrayState {
        modules_detected: 0,
        ..state()
    };
    let view = controller.update(last).unwrap();
    assert_eq!(read(&view.menu.items), ["(正在結束…)"]);
}

#[test]
fn long_profile_lists_keep_the_active_one_in_reach() {
    let listed = |count: usize, active: usize| {
        let state = TrayState {
            profiles: (1..=count)
                .map(|i| profile(&i.to_string(), &format!("P{i}")))
                .collect(),
            active_profile_id: active.to_string(),
            ..state()
        };
        let menu = TrayController::new(state).view().menu;
        let lines = read(&menu.items);
        let inside = lines.into_iter().filter(|line| line.starts_with("  "));
        inside.map(|line| line[2..].to_string()).collect::<Vec<_>>()
    };
    let max = MAX_LISTED_PROFILES;
    assert_eq!(listed(max, 1).len(), max);

    let long = listed(max + 3, max + 2);
    assert_eq!(long.len(), max + 1);
    assert_eq!(long[0], "P1");
    assert_eq!(long[max - 1], format!("✓ P{}", max + 2));
    assert_eq!(long[max], "(還有 3 個，請到控制台選擇)");

    // An unknown active id is not guessed.
    assert!(!listed(2, 9).iter().any(|line| line.contains('✓')));
}

#[test]
fn unnamed_profiles_can_still_be_told_apart() {
    let mut state = state();
    state.profiles[1].name = " \t".to_string();
    let menu = TrayController::new(state).view().menu;
    assert!(read(&menu.items).contains(&"  ✓ 未命名設定檔 2".to_string()));
}

#[test]
fn the_summary_says_what_matters_and_nothing_private() {
    let mut state = state();
    state.profiles.push(profile("secret-id", "Secret name"));
    let mut controller = TrayController::new(state.clone());
    let summary = controller.view().summary;
    assert_eq!(summary.profile_count, 3);
    assert_eq!(summary.to_string(), "masterhub-rs: 運作中，找到 3 個模組");

    state.official_software_running = true;
    state.paused = true;
    let paused = controller.update(state.clone()).unwrap().summary;
    assert_eq!(
        paused.to_string(),
        "masterhub-rs: 已暫停，找到 3 個模組，官方軟體也在執行"
    );
    let shown = format!(
        "{summary:?} {paused:?} {state:?} {controller:?} {:?}",
        state.profiles
    );
    for private in ["secret-id", "Secret name", "遊戲", "17890"] {
        assert!(!shown.contains(private), "{shown}");
    }
}

#[test]
fn every_summary_fits_a_windows_tooltip() {
    for language in [Language::TraditionalChinese, Language::English] {
        for modules_detected in [0, 1, usize::MAX] {
            for paused in [false, true] {
                let state = TrayState {
                    language,
                    modules_detected,
                    paused,
                    official_software_running: true,
                    ..TrayState::default()
                };
                let mut controller = TrayController::new(state);
                for _ in 0..2 {
                    let text = controller.view().summary.to_string();
                    assert!(text.encode_utf16().count() <= 127, "{text}");
                    controller.activate(&TrayCommand::Shutdown);
                }
            }
        }
    }
}
