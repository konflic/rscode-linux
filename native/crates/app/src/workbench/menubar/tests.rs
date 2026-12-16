use std::path::Path;

use exthost::scan::scan_extension;
use gpui::TestAppContext;

use super::*;
use crate::host_sync::HostSync;
use crate::languages::Languages;
use crate::theme::load_theme;

fn workbench<'a>(file: Option<&Path>, cx: &'a mut TestAppContext) -> (gpui::Entity<Workbench>, &'a mut gpui::VisualTestContext) {
    workbench_with_settings(file, "{}", cx)
}

fn workbench_with_settings<'a>(file: Option<&Path>, settings_json: &str, cx: &'a mut TestAppContext) -> (gpui::Entity<Workbench>, &'a mut gpui::VisualTestContext) {
    let app_root = Path::new(env!("VSCODE_SRC")).to_path_buf();
    let themes = scan_extension(&app_root.join("extensions/theme-defaults"), true).unwrap();
    let theme = load_theme(&[themes], "Dark Modern").unwrap();
    let keybindings = std::env::temp_dir().join(format!("code-gpui-menubar-{}.json", std::process::id()));
    // A fresh writable User folder, so commands that toggle a setting can write it.
    let user = std::env::temp_dir().join(format!("code-gpui-menubar-user-{}-{:?}", std::process::id(), std::thread::current().id()));
    let _ = std::fs::remove_dir_all(&user);
    std::fs::create_dir_all(&user).unwrap();
    std::fs::write(user.join("settings.json"), settings_json).unwrap();
    let settings = std::sync::Arc::new(std::sync::Mutex::new(config::service::Settings::load(config::registry::Registry::with_extensions(&[]), user, None)));
    cx.add_window_view(|window, cx| {
        let mut workbench = Workbench::new(theme, app_root.clone(), None, Languages::new(&[]), settings, HostSync::new(std::sync::mpsc::channel().0), cx);
        workbench.load_keybindings(crate::keybindings::default_keybindings(&[]), keybindings);
        if let Some(file) = file {
            workbench.open_file(file.to_path_buf(), true, window, cx);
        }
        workbench
    })
}

fn command<'a>(menubar: &'a Menubar, menu: &str, id: &str) -> &'a MenuAction {
    let (_, actions) = menubar.menus.iter().find(|(title, _)| title == menu).unwrap();
    actions.iter().find(|action| matches!(action, MenuAction::Command { id: found, .. } if found == id)).unwrap()
}

/// The Preferences menu is a top-level menu on macOS only, for the app menu; elsewhere it is in File.
fn main_menu_titles() -> Vec<&'static str> {
    let mut titles = vec!["File", "Edit", "Selection", "View", "Go", "Help"];
    if matches!(crate::keybindings::OS, crate::keybindings::Os::Macintosh) {
        titles.push("Preferences");
    }
    titles
}

fn enabled(action: &MenuAction) -> bool {
    matches!(action, MenuAction::Command { enabled: true, .. })
}

#[gpui::test]
fn a_menu_click_runs_its_command_with_from_menu_in_the_active_window(cx: &mut TestAppContext) {
    let (workbench, cx) = workbench(None, cx);
    let runs = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    workbench.update(cx, |workbench, _| {
        let runs = runs.clone();
        workbench.commands.register("port.menu", move |_, args, _, _| {
            runs.borrow_mut().push(args);
            crate::commands::Outcome::Ready(Ok(serde_json::Value::Null))
        });
    });
    cx.update(|_, cx| install(cx));
    cx.dispatch_action(RunMenuCommand { id: "port.menu".into() });
    cx.run_until_parked();
    assert_eq!(*runs.borrow(), [vec![json!({ "from": "menu" })]]);
}

#[gpui::test]
fn menus_follow_the_reference_order_and_enablement(cx: &mut TestAppContext) {
    let (workbench, cx) = workbench(None, cx);
    let menubar = cx.update(|window, cx| workbench.read(cx).menubar(window));
    let titles: Vec<&str> = menubar.menus.iter().map(|(title, _)| title.as_str()).collect();
    assert_eq!(titles, main_menu_titles());
    // The empty window of the reference capture: Save, Save All and Revert File are disabled.
    for id in ["workbench.action.files.save", "saveAll", "workbench.action.files.revert"] {
        assert!(!enabled(command(&menubar, "File", id)), "{id}");
    }
    assert!(enabled(command(&menubar, "Edit", "undo")));
    let (_, edit) = menubar.menus.iter().find(|(title, _)| title == "Edit").unwrap();
    assert_eq!(edit.iter().filter(|action| **action == MenuAction::Separator).count(), 4);
    assert!(enabled(command(&menubar, "Edit", "editor.action.commentLine")));
}

#[gpui::test]
fn help_only_offers_registered_actions_without_tours_or_release_notes(cx: &mut TestAppContext) {
    let (workbench, cx) = workbench(None, cx);
    let menubar = cx.update(|window, cx| workbench.read(cx).menubar(window));
    let (_, help) = menubar.menus.iter().find(|(title, _)| title == "Help").unwrap();
    let commands = help.iter().filter_map(|action| match action {
        MenuAction::Command { id, .. } => Some(id.as_str()),
        _ => None,
    }).collect::<Vec<_>>();
    assert!(commands.contains(&"workbench.action.openProcessExplorer"));
    assert!(!commands.contains(&"update.showCurrentReleaseNotes"));
    workbench.read_with(cx, |workbench, _| {
        for id in commands {
            assert!(workbench.commands.get(id).is_some(), "unregistered Help action {id}");
        }
        for id in ["workbench.action.openWalkthrough", "welcome.showAllWalkthroughs", "workbench.action.showInteractivePlayground", "resetGettingStartedProgress"] {
            assert!(workbench.commands.get(id).is_none(), "{id}");
        }
    });
}

#[gpui::test]
fn an_open_file_enables_save_and_revert(cx: &mut TestAppContext) {
    let file = std::env::temp_dir().join(format!("code-gpui-menubar-{}.txt", std::process::id()));
    std::fs::write(&file, "a").unwrap();
    let (workbench, cx) = workbench(Some(&file), cx);
    let menubar = cx.update(|window, cx| workbench.read(cx).menubar(window));
    assert!(enabled(command(&menubar, "File", "workbench.action.files.save")));
    assert!(enabled(command(&menubar, "File", "workbench.action.files.revert")));
    assert!(!enabled(command(&menubar, "File", "saveAll")));
    std::fs::remove_file(&file).unwrap();
}

#[gpui::test]
fn the_selection_menu_names_the_multi_cursor_modifier_it_switches_to(cx: &mut TestAppContext) {
    let (workbench, cx) = workbench(None, cx);
    let title = |cx: &mut gpui::VisualTestContext| {
        let menubar = cx.update(|window, cx| workbench.read(cx).menubar(window));
        let MenuAction::Command { title, .. } = command(&menubar, "Selection", "workbench.action.toggleMultiCursorModifier") else { unreachable!() };
        title.clone()
    };
    assert_eq!(title(cx), "Switch to Ctrl+Click for Multi-Cursor");
    cx.update(|window, cx| workbench.update(cx, |workbench, cx| workbench.execute_command("workbench.action.toggleMultiCursorModifier", Vec::new(), window, cx)));
    assert_eq!(workbench.read_with(cx, |workbench, _| workbench.setting("editor.multiCursorModifier")), json!("ctrlCmd"));
    assert_eq!(title(cx), "Switch to Alt+Click for Multi-Cursor");
    workbench.read_with(cx, |workbench, _| {
        assert!(workbench.terminal_link_modifier(gpui::Modifiers::alt()));
        assert!(!workbench.terminal_link_modifier(gpui::Modifiers::control()));
    });
}

// The macOS app menu holds Preferences and the Cmd key equivalents.

/// menubar.ts `getUpdateMenuItems`: the app menu's item after About follows the update state.
#[gpui::test]
fn the_app_menu_shows_the_update_state_after_about(cx: &mut TestAppContext) {
    let (workbench, cx) = workbench(None, cx);
    let item = |state: crate::update::State, cx: &mut gpui::VisualTestContext| {
        workbench.update(cx, |workbench, _| workbench.update_state = state);
        let menubar = cx.update(|window, cx| workbench.read(cx).menubar(window));
        let (menus, _) = cx.update(|_, cx| native_menus(&menubar, cx));
        match &menus[0].items[1] {
            MenuItem::Action { name, .. } => name.to_string(),
            _ => "-".into(),
        }
    };
    assert_eq!(item(crate::update::State::Idle { error: None, not_available: false }, cx), "Check for Updates…");
    assert_eq!(item(crate::update::State::CheckingForUpdates { explicit: true }, cx), "Checking for Updates…");
    assert_eq!(item(crate::update::State::Uninitialized, cx), "-", "no update item: a separator before Preferences");
}

#[test]
fn the_custom_menu_bar_visibility_defaults_to_classic() {
    for (setting, visibility) in [(json!("compact"), "compact"), (json!("hidden"), "hidden"), (json!("toggle"), "toggle"), (json!("visible"), "visible"), (json!("default"), "classic"), (Value::Null, "classic")] {
        assert_eq!(menubar_visibility(&setting), visibility, "{setting}");
    }
}

/// menubarControl.ts `insertActionsBefore`: Windows' Help menu has the update item and a separator before About.
#[gpui::test]
fn the_custom_help_menu_shows_the_update_state_before_about(cx: &mut TestAppContext) {
    let (workbench, cx) = workbench(None, cx);
    workbench.update(cx, |workbench, _| workbench.update_state = crate::update::State::Idle { error: None, not_available: false });
    let menubar = cx.update(|window, cx| workbench.read(cx).menubar(window));
    let about = MenuAction::Command { id: "workbench.action.showAboutDialog".into(), title: "&&About".into(), enabled: true, checked: false, alt: None };
    let help = custom_menu_actions(&menubar, &[MenuAction::Separator, about.clone()]);
    let check = MenuAction::Command { id: "update.checkForUpdate".into(), title: "Check for Updates...".into(), enabled: true, checked: false, alt: None };
    assert_eq!(help, [MenuAction::Separator, check, MenuAction::Separator, about]);
}

/// A title of the custom menu bar opens its menu as a context menu below it; `compact` lists the menus.
#[gpui::test]
fn a_custom_menu_bar_title_opens_its_menu(cx: &mut TestAppContext) {
    let (workbench, cx) = workbench(None, cx);
    let anchor = gpui::bounds(gpui::point(px(0.), px(0.)), gpui::size(px(30.), px(30.)));
    let shown = |index, cx: &mut gpui::VisualTestContext| {
        workbench.update_in(cx, |workbench, window, cx| {
            workbench.show_custom_menu(index, anchor, window, cx);
            let actions = workbench.context_menu.as_ref().unwrap().levels[0].actions.clone();
            workbench.hide_context_menu(window, cx);
            actions
        })
    };
    let menubar = cx.update(|window, cx| workbench.read(cx).menubar(window));
    assert_eq!(shown(Some(1), cx), menubar.menus[1].1);
    let titles: Vec<String> = shown(None, cx).into_iter().map(|action| match action {
        MenuAction::Submenu { title, .. } => title,
        _ => "-".into(),
    }).collect();
    assert_eq!(titles, main_menu_titles());
}

/// menubar.ts `setMacWindowMenu`: Always on Top, checked from the window level, then Switch Window.
#[gpui::test]
fn the_window_menu_has_always_on_top_and_switch_window(cx: &mut TestAppContext) {
    let (workbench, cx) = workbench(None, cx);
    let mut menubar = cx.update(|window, cx| workbench.read(cx).menubar(window));
    menubar.always_on_top = true;
    let (menus, _) = cx.update(|_, cx| native_menus(&menubar, cx));
    let window_menu = menus.iter().find(|menu| menu.name.as_ref() == "Window").unwrap();
    let items: Vec<(String, bool)> = window_menu
        .items
        .iter()
        .map(|item| match item {
            MenuItem::Action { name, checked, .. } => (name.to_string(), *checked),
            _ => ("-".into(), false),
        })
        .collect();
    assert_eq!(items, vec![("Always on Top".into(), true), ("-".into(), false), ("Switch Window…".into(), false)]);
}

#[gpui::test]
fn open_recent_lists_folders_then_files_before_more(cx: &mut TestAppContext) {
    let (workbench, cx) = workbench(None, cx);
    let menubar = cx.update(|window, cx| {
        workbench.update(cx, |workbench, _| {
            let mut storage = workbench.shared_storage.lock().unwrap();
            let entries = vec![
                crate::recently_opened::entry(crate::recently_opened::Kind::Folder, Path::new("/tmp/a&b"), None),
                crate::recently_opened::entry(crate::recently_opened::Kind::File, Path::new("/tmp/one.txt"), None),
            ];
            crate::recently_opened::add(&mut storage, entries);
            drop(storage);
            workbench.recently_opened = crate::recently_opened::load(&mut workbench.shared_storage.lock().unwrap());
        });
        workbench.read(cx).menubar(window)
    });
    let (folder, file) = (crate::uri::Uri::file("/tmp/a&b").fs_path(), crate::uri::Uri::file("/tmp/one.txt").fs_path());
    assert_eq!(menubar.recent.iter().map(|(label, _)| label.as_str()).collect::<Vec<_>>(), [folder.as_str(), file.as_str()]);
    assert_eq!(menubar.recent_workspaces, 1);
    let (menus, _) = cx.update(|_, cx| native_menus(&menubar, cx));
    let MenuItem::Submenu(recent) = menus[1].items.iter().find(|item| matches!(item, MenuItem::Submenu(menu) if menu.name.as_ref() == "Open Recent")).unwrap() else { unreachable!() };
    let names: Vec<String> = recent.items.iter().map(|item| match item {
        MenuItem::Action { name, .. } => name.to_string(),
        MenuItem::Separator => "-".into(),
        _ => "?".into(),
    }).collect();
    assert_eq!(names[..7], ["Reopen Closed Editor", "-", folder.as_str(), "-", file.as_str(), "-", "More…"]);
}

#[test]
fn truncate_middle_keeps_both_ends() {
    assert_eq!(truncate_middle("abcdefghij", 5), "ab…ij");
    assert_eq!(truncate_middle("abc", 5), "abc");
}

// The references are macOS captures.

#[gpui::test]
fn a_frame_updates_the_menu_bar_200_ms_later(cx: &mut TestAppContext) {
    let (workbench, cx) = workbench(None, cx);
    let draw = |cx: &mut gpui::VisualTestContext| cx.update(|window, cx| window.draw(cx).clear(cx));
    let checking = |cx: &mut gpui::VisualTestContext| workbench.read_with(cx, |workbench, _| workbench.installed_menubar.as_ref().unwrap().update_item.as_ref().is_some_and(|(_, id, _)| *id == "update.checking"));
    draw(cx);
    assert!(!checking(cx));
    workbench.update(cx, |workbench, _| workbench.update_state = crate::update::State::CheckingForUpdates { explicit: true });
    draw(cx);
    cx.run_until_parked();
    assert!(!checking(cx));
    cx.executor().advance_clock(std::time::Duration::from_millis(200));
    cx.run_until_parked();
    assert!(checking(cx));
}

fn menubar_state(workbench: &gpui::Entity<Workbench>, cx: &mut gpui::VisualTestContext) -> (MenubarState, Option<usize>, bool) {
    workbench.read_with(cx, |workbench, _| (workbench.menubar_focus.state, workbench.menubar_focus.focused, workbench.menubar_focus.show_mnemonics))
}

/// The open menu bar menu's root items, and the item its keyboard focus is on.
fn open_menu(workbench: &gpui::Entity<Workbench>, cx: &mut gpui::VisualTestContext) -> Option<(Vec<MenuAction>, Option<usize>, usize)> {
    workbench.read_with(cx, |workbench, _| workbench.context_menu.as_ref().filter(|menu| menu.menubar).map(|menu| (menu.levels[0].actions.clone(), menu.levels[0].focused, menu.levels.len())))
}

fn press_alt(cx: &mut gpui::VisualTestContext) {
    cx.simulate_modifiers_change(gpui::Modifiers::alt());
    cx.simulate_modifiers_change(gpui::Modifiers::none());
    cx.run_until_parked();
}

/// menubar.ts: Alt alone focuses the first title with its mnemonics shown; Left and Right move between titles and
/// switch an open menu, Down opens one with its first item focused, Escape closes it back to its title and then
/// leaves the bar; Alt+mnemonic opens a menu whose items take their own mnemonics.
#[gpui::test]
fn alt_arrows_and_mnemonics_drive_the_custom_menu_bar(cx: &mut TestAppContext) {
    let (workbench, cx) = workbench(None, cx);
    cx.run_until_parked();
    press_alt(cx);
    assert_eq!(menubar_state(&workbench, cx), (MenubarState::Focused, Some(0), true));
    cx.simulate_keystrokes("right");
    assert_eq!(menubar_state(&workbench, cx), (MenubarState::Focused, Some(1), true));
    cx.simulate_keystrokes("down");
    let menubar = cx.update(|window, cx| workbench.read(cx).menubar(window));
    let (actions, focused, _) = open_menu(&workbench, cx).expect("the Edit menu opens");
    assert_eq!(actions, custom_menu_actions(&menubar, &menubar.menus[1].1));
    assert_eq!(focused, Some(0), "the first item has the focus");
    cx.simulate_keystrokes("right");
    assert_eq!(menubar_state(&workbench, cx).1, Some(2));
    assert_eq!(open_menu(&workbench, cx).unwrap().0, custom_menu_actions(&menubar, &menubar.menus[2].1));
    cx.simulate_keystrokes("escape");
    assert_eq!(menubar_state(&workbench, cx).0, MenubarState::Focused);
    assert!(open_menu(&workbench, cx).is_none());
    cx.simulate_keystrokes("escape");
    assert_eq!(menubar_state(&workbench, cx), (MenubarState::Visible, None, false));

    cx.simulate_keystrokes("alt-f");
    assert_eq!(menubar_state(&workbench, cx).0, MenubarState::Open);
    assert_eq!(menubar_state(&workbench, cx).1, Some(0));
    assert!(workbench.read_with(cx, |workbench, _| workbench.context_menu.as_ref().unwrap().mnemonics));
    // File > Open &&Recent opens its submenu.
    cx.simulate_keystrokes("r");
    assert_eq!(open_menu(&workbench, cx).unwrap().2, 2);
    cx.simulate_modifiers_change(gpui::Modifiers::none());
    cx.update(|window, cx| workbench.update(cx, |workbench, cx| workbench.hide_context_menu(window, cx)));
    assert_eq!(menubar_state(&workbench, cx).0, MenubarState::Visible, "a hidden menu leaves the bar");
}

/// menubar.ts `MOUSE_ENTER`: with a menu open the pointer over another title opens that one, nothing focused.
#[gpui::test]
fn the_pointer_switches_between_open_menus(cx: &mut TestAppContext) {
    let (workbench, cx) = workbench(None, cx);
    cx.update(|window, cx| workbench.update(cx, |workbench, cx| workbench.menubar_title_mouse_down(0, window, cx)));
    assert_eq!(open_menu(&workbench, cx).unwrap().1, None);
    cx.update(|window, cx| workbench.update(cx, |workbench, cx| workbench.menubar_title_hover(3, window, cx)));
    assert_eq!(menubar_state(&workbench, cx), (MenubarState::Open, Some(3), false));
    let menubar = cx.update(|window, cx| workbench.read(cx).menubar(window));
    assert_eq!(open_menu(&workbench, cx).unwrap().0, custom_menu_actions(&menubar, &menubar.menus[3].1));
    cx.update(|window, cx| workbench.update(cx, |workbench, cx| workbench.menubar_title_mouse_down(3, window, cx)));
    assert_eq!(menubar_state(&workbench, cx).0, MenubarState::Visible, "a press on the open title closes it");
    assert!(open_menu(&workbench, cx).is_none());
}

/// `window.menuBarVisibility: toggle`: the bar draws only while Alt has focused it.
#[gpui::test]
fn a_toggle_menu_bar_shows_on_alt(cx: &mut TestAppContext) {
    let (workbench, cx) = workbench_with_settings(None, r#"{ "window.menuBarVisibility": "toggle" }"#, cx);
    let drawn = |cx: &mut gpui::VisualTestContext| cx.update(|window, cx| workbench.update(cx, |workbench, cx| workbench.custom_menubar(gpui::rgba(0xffffffff), None, window, cx).is_some()));
    assert!(!drawn(cx));
    press_alt(cx);
    assert!(drawn(cx));
    cx.simulate_keystrokes("escape");
    assert_eq!(menubar_state(&workbench, cx).0, MenubarState::Hidden);
    assert!(!drawn(cx));
}

/// menubarControl.ts `insertActionsBefore` in the custom menu: the recent entries before Open Recent's More....
#[gpui::test]
fn the_custom_open_recent_menu_lists_the_entries(cx: &mut TestAppContext) {
    let (workbench, cx) = workbench(None, cx);
    let mut menubar = cx.update(|window, cx| workbench.read(cx).menubar(window));
    menubar.recent = vec![("/a".into(), Value::Null), ("/b.txt".into(), Value::Null)];
    menubar.recent_workspaces = 1;
    let more = MenuAction::Command { id: "workbench.action.openRecent".into(), title: "&&More...".into(), enabled: true, checked: false, alt: None };
    let file = custom_menu_actions(&menubar, &[MenuAction::Submenu { title: "Open &&Recent".into(), actions: vec![more.clone()], checked: false }]);
    let entry = |index: usize, title: &str| MenuAction::Command { id: format!("{OPEN_RECENT_ENTRY}{index}"), title: title.into(), enabled: true, checked: false, alt: None };
    let recent = vec![entry(0, "/a"), MenuAction::Separator, entry(1, "/b.txt"), MenuAction::Separator, more];
    assert_eq!(file, [MenuAction::Submenu { title: "Open &&Recent".into(), actions: recent, checked: false }]);
}
