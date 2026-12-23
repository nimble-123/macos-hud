//! Menu bar and its shortcuts with ⌘.

use gpui::{App, KeyBinding, Menu, MenuItem, actions};

use crate::i18n::{Language, Texts as _};
use crate::model::Section;

actions!(
    hud,
    [
        /// Asks before it cancels running installations.
        Quit,
        CloseWindow,
        Refresh,
        Find,
        Paste,
        ShowKeys,
        ShowOverview,
        ShowWorkspaces,
        ShowUpdates,
        ShowAi,
        ShowLog,
        ShowSettings,
    ]
);

/// `cmd` is ⌘ on macOS; elsewhere, for development, the Super key.
pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
        KeyBinding::new("cmd-r", Refresh, None),
        KeyBinding::new("cmd-f", Find, None),
        KeyBinding::new("cmd-v", Paste, None),
        KeyBinding::new("cmd-1", ShowOverview, None),
        KeyBinding::new("cmd-2", ShowWorkspaces, None),
        KeyBinding::new("cmd-3", ShowUpdates, None),
        KeyBinding::new("cmd-4", ShowAi, None),
        KeyBinding::new("cmd-5", ShowLog, None),
        KeyBinding::new("cmd-6", ShowSettings, None),
        KeyBinding::new("cmd-,", ShowSettings, None),
    ]);
}

/// Menu bar in `language`.
pub(crate) fn set_menus(language: Language, cx: &mut App) {
    let t = |key: &str| language.t(key);
    let section = |section: Section| t(section.title());
    cx.set_menus([
        Menu::new("hud").items([
            MenuItem::action(t("menu-settings"), ShowSettings),
            MenuItem::separator(),
            MenuItem::action(t("menu-quit"), Quit),
        ]),
        Menu::new(t("menu-edit")).items([
            MenuItem::action(t("menu-paste"), Paste),
            MenuItem::separator(),
            MenuItem::action(t("menu-find"), Find),
        ]),
        Menu::new(t("menu-view")).items([
            MenuItem::action(section(Section::Overview), ShowOverview),
            MenuItem::action(section(Section::Workspaces), ShowWorkspaces),
            MenuItem::action(section(Section::Updates), ShowUpdates),
            MenuItem::action(section(Section::Ai), ShowAi),
            MenuItem::action(section(Section::Log), ShowLog),
            MenuItem::separator(),
            MenuItem::action(t("menu-refresh"), Refresh),
        ]),
        Menu::new(t("menu-window")).items([MenuItem::action(t("menu-close"), CloseWindow)]),
        Menu::new(t("menu-help")).items([MenuItem::action(t("help-title"), ShowKeys)]),
    ]);
}
