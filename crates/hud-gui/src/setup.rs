//! First-run setup: which folders to scan and whose AI logs to read.

use hud_application::settings::{IconPreference, InitialSetup};

/// Step of the setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    Workspaces,
    Ai,
}

/// A folder that can be chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Folder {
    /// As shown and saved; `~/` allowed.
    pub(crate) path: String,
    pub(crate) chosen: bool,
    /// Offered by hud, not picked by the user.
    pub(crate) suggested: bool,
}

/// State of the setup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Setup {
    pub(crate) step: Step,
    pub(crate) folders: Vec<Folder>,
    /// Claude Code and Codex, in this order.
    pub(crate) sources: [bool; 2],
    /// Which of them have written logs here.
    pub(crate) found: [bool; 2],
    /// The choices are being saved.
    pub(crate) saving: bool,
    /// Why saving or starting failed.
    pub(crate) error: Option<String>,
}

/// What the user does in the setup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SetupMsg {
    ToggleFolder(usize),
    /// Folders from the system dialog, `~/`-relative where possible.
    Picked(Vec<String>),
    ToggleSource(usize),
    /// Enter: next step, or finish.
    Next,
    Back,
    /// Saving or starting failed.
    Failed(String),
}

impl Setup {
    /// Codex starts switched on only where it has been used; Claude Code always.
    pub(crate) fn new(suggestions: Vec<String>, claude_found: bool, codex_found: bool) -> Self {
        Self {
            step: Step::Workspaces,
            folders: suggestions
                .into_iter()
                .map(|path| Folder {
                    path,
                    chosen: false,
                    suggested: true,
                })
                .collect(),
            sources: [true, codex_found],
            found: [claude_found, codex_found],
            saving: false,
            error: None,
        }
    }

    /// hud needs at least one folder.
    pub(crate) fn can_continue(&self) -> bool {
        !self.saving && self.folders.iter().any(|folder| folder.chosen)
    }

    /// Applies `msg`; returns the choices when the setup is finished.
    pub(crate) fn update(&mut self, msg: SetupMsg) -> Option<InitialSetup> {
        match msg {
            SetupMsg::ToggleFolder(index) => {
                if let Some(folder) = self.folders.get_mut(index) {
                    folder.chosen = !folder.chosen;
                }
            }
            SetupMsg::Picked(paths) => {
                for path in paths {
                    match self.folders.iter_mut().find(|folder| folder.path == path) {
                        Some(folder) => folder.chosen = true,
                        None => self.folders.push(Folder {
                            path,
                            chosen: true,
                            suggested: false,
                        }),
                    }
                }
            }
            SetupMsg::ToggleSource(index) => {
                if let Some(on) = self.sources.get_mut(index) {
                    *on = !*on;
                }
            }
            SetupMsg::Next if !self.can_continue() => {}
            SetupMsg::Next => match self.step {
                Step::Workspaces => self.step = Step::Ai,
                Step::Ai => {
                    self.saving = true;
                    self.error = None;
                    return Some(self.choices());
                }
            },
            SetupMsg::Back => self.step = Step::Workspaces,
            SetupMsg::Failed(reason) => {
                self.saving = false;
                self.error = Some(reason);
            }
        }
        None
    }

    fn choices(&self) -> InitialSetup {
        InitialSetup {
            workspaces: self
                .folders
                .iter()
                .filter(|folder| folder.chosen)
                .map(|folder| folder.path.clone())
                .collect(),
            // Only the terminal UI has glyph sets; Unicode is its default.
            icons: IconPreference::Unicode,
            claude: self.sources[0],
            codex: self.sources[1],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> Setup {
        Setup::new(vec!["~/workspace".into(), "~/oss".into()], true, false)
    }

    #[test]
    fn setup_needs_a_folder_before_it_continues() {
        let mut setup = setup();
        assert_eq!(setup.update(SetupMsg::Next), None);
        assert_eq!(setup.step, Step::Workspaces);
        setup.update(SetupMsg::ToggleFolder(1));
        setup.update(SetupMsg::Next);
        assert_eq!(setup.step, Step::Ai);
    }

    #[test]
    fn setup_returns_the_choices_once() {
        let mut setup = setup();
        setup.update(SetupMsg::ToggleFolder(0));
        setup.update(SetupMsg::Picked(vec!["/Volumes/x".into(), "~/oss".into()]));
        setup.update(SetupMsg::Next);
        setup.update(SetupMsg::ToggleSource(1));
        let choices = setup.update(SetupMsg::Next);
        assert_eq!(
            choices,
            Some(InitialSetup {
                workspaces: vec!["~/workspace".into(), "~/oss".into(), "/Volumes/x".into()],
                icons: IconPreference::Unicode,
                claude: true,
                codex: true,
            })
        );
        // A second Enter while saving starts nothing.
        assert_eq!(setup.update(SetupMsg::Next), None);
    }

    #[test]
    fn setup_can_be_repeated_after_a_failure() {
        let mut setup = setup();
        setup.update(SetupMsg::ToggleFolder(0));
        setup.update(SetupMsg::Next);
        assert!(setup.update(SetupMsg::Next).is_some());
        setup.update(SetupMsg::Failed("read-only".into()));
        assert!(setup.update(SetupMsg::Next).is_some());
    }
}
