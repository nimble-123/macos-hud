//! Workspaces tab: which rows the list shows and which one is selected.
//!
//! The selection is a workspace or repository, not a line number, so it stays
//! on the same entry when rows appear or disappear with a new report.

use std::path::PathBuf;

use crossterm::event::{KeyCode, KeyEvent};
use hud_application::usecases::workspaces::RepoReport;
use hud_application::{Command, WorkspaceCommand};
use hud_display::Status;
pub(crate) use hud_display::repos::{Group, RepoList, Row};
use hud_display::repos::{Leave, Repos};

use crate::Model;

fn read<'a, T>(model: &'a Model, read: impl FnOnce(&Repos<'a, '_>) -> T) -> T {
    read(&Repos {
        workspaces: &model.workspaces,
        list: &model.workspaces_tab,
        is_recent: &|repo| model.is_recent_ok(repo),
        label: &|repo| model.repo_label(repo),
    })
}

/// Status of a repository as the list shows it.
pub(crate) fn status(model: &Model, report: &RepoReport) -> Status {
    read(model, |repos| repos.status(report))
}

/// Number of `reports` per deviating status, most severe first.
pub(crate) fn deviations<'r>(
    model: &Model,
    reports: impl IntoIterator<Item = &'r RepoReport>,
) -> Vec<(Status, usize)> {
    read(model, |repos| repos.deviations(reports))
}

/// Rows in display order.
#[expect(
    clippy::redundant_closure_for_method_calls,
    reason = "the method is not general over the borrow of its own state"
)]
pub(crate) fn rows(model: &Model) -> Vec<Row<'_>> {
    read(model, |repos| repos.rows())
}

/// Index of the selected row.
pub(crate) fn selected_index(model: &Model, rows: &[Row<'_>]) -> Option<usize> {
    read(model, |repos| repos.selected_index(rows))
}

/// Handles a key on the Workspaces tab; `None` leaves it to the global keys.
pub(crate) fn on_key(model: &mut Model, key: KeyEvent) -> Option<Vec<Command>> {
    if model.workspaces_tab.searching {
        on_search_key(&mut model.workspaces_tab, key);
        return Some(Vec::new());
    }
    match key.code {
        KeyCode::Char('/') => model.workspaces_tab.searching = true,
        KeyCode::Esc if !model.workspaces_tab.query.is_empty() => {
            model.workspaces_tab.query.clear();
        }
        KeyCode::Down | KeyCode::Char('j') => move_selection(model, 1),
        KeyCode::Up | KeyCode::Char('k') => move_selection(model, -1),
        KeyCode::Char('v') => model.workspaces_tab.all = !model.workspaces_tab.all,
        KeyCode::Char('s') => model.workspaces_tab.by_status = !model.workspaces_tab.by_status,
        KeyCode::Left | KeyCode::Char('h') => close_or_leave(model),
        KeyCode::Right | KeyCode::Char('l') => open(model),
        // Enter does what the row offers: a heading opens or closes, a repo
        // is fast-forwarded, still guarded by the permit rules.
        KeyCode::Enter if toggle_workspace(model) => {}
        KeyCode::Char('f') | KeyCode::Enter => return Some(fast_forward_selected(model)),
        _ => return None,
    }
    Some(Vec::new())
}

/// The search filters while typing; Enter keeps the text, Esc drops it.
fn on_search_key(tab: &mut RepoList, key: KeyEvent) {
    match key.code {
        KeyCode::Char(c) => tab.query.push(c),
        KeyCode::Backspace => {
            tab.query.pop();
        }
        KeyCode::Enter => tab.searching = false,
        KeyCode::Esc => {
            tab.query.clear();
            tab.searching = false;
        }
        _ => {}
    }
}

/// Requests a manual fast-forward of the selected repo; the footer reports
/// at once that it runs and then what came of it.
fn fast_forward_selected(model: &mut Model) -> Vec<Command> {
    let Some(report) = selected_repo(model) else {
        return Vec::new();
    };
    let repo = report.repo.clone();
    model.ff_notice = Some(crate::model::FfNotice {
        repo: repo.clone(),
        result: None,
        at: None,
    });
    vec![Command::Workspaces(WorkspaceCommand::FastForward(repo))]
}

/// The selected repository, as the list shows it; `None` on a workspace heading.
pub(crate) fn selected_repo(model: &Model) -> Option<&RepoReport> {
    let rows = rows(model);
    let index = selected_index(model, &rows)?;
    rows.get(index).and_then(Row::repo)
}

/// Moves the selection by `delta` rows that can be selected, wrapping at both ends.
pub(crate) fn move_selection(model: &mut Model, delta: isize) {
    model.workspaces_tab.selected = read(model, |repos| repos.stepped(delta));
}

/// `←`: closes the selected group, else moves to the row it belongs to.
#[expect(
    clippy::redundant_closure_for_method_calls,
    reason = "the method is not general over the borrow of its own state"
)]
pub(crate) fn close_or_leave(model: &mut Model) {
    match read(model, |repos| repos.leave()) {
        Some(Leave::Close(path)) => {
            model.workspaces_tab.open.insert(path, false);
        }
        Some(Leave::Select(selection)) => model.workspaces_tab.selected = Some(selection),
        None => {}
    }
}

/// `→`: opens the selected group.
pub(crate) fn open(model: &mut Model) {
    if let Some((path, false)) = selected_group(model) {
        model.workspaces_tab.open.insert(path, true);
    }
}

/// `Enter` on a workspace heading opens or closes it; `false` when a
/// repository is selected, so Enter keeps meaning fast-forward there.
pub(crate) fn toggle_workspace(model: &mut Model) -> bool {
    let rows = rows(model);
    let Some(Row::Workspace { report, open, .. }) =
        selected_index(model, &rows).and_then(|index| rows.get(index))
    else {
        return false;
    };
    let path = report.workspace.as_path().to_path_buf();
    let open = *open;
    model.workspaces_tab.open.insert(path, !open);
    true
}

/// Folder and state of the selected workspace or repository group.
fn selected_group(model: &Model) -> Option<(PathBuf, bool)> {
    let rows = rows(model);
    let (path, open) = rows.get(selected_index(model, &rows)?)?.fold()?;
    Some((path.to_path_buf(), open))
}

/// A click on row `index`: the first selects it, a second on the selected
/// row is `true` and acts like Enter.
pub(crate) fn click(model: &mut Model, index: usize) -> bool {
    let rows = rows(model);
    let Some(selection) = rows.get(index).and_then(Row::selection) else {
        return false;
    };
    if selected_index(model, &rows) == Some(index) {
        return true;
    }
    model.workspaces_tab.selected = Some(selection);
    false
}

#[cfg(test)]
mod tests {
    use hud_application::usecases::workspaces::{RepoState, WorkspaceReport};
    use hud_application::{AppEvent, ReportSource};
    use hud_display::repos::Selection;
    use hud_domain::WorkspacePath;
    use hud_domain::git::{RepoPath, SkipReason};

    use crossterm::event::KeyModifiers;

    use super::*;
    use crate::{Msg, Tab, update};

    fn repo(path: &str) -> RepoPath {
        RepoPath::try_from(PathBuf::from(path)).expect("BUG: absolute")
    }

    fn report(path: &str, state: RepoState) -> RepoReport {
        RepoReport {
            repo: repo(path),
            status: None,
            state,
        }
    }

    fn workspace(repos: Vec<RepoReport>) -> AppEvent {
        AppEvent::Workspaces {
            reports: vec![WorkspaceReport {
                workspace: WorkspacePath::try_from(PathBuf::from("/ws")).expect("BUG: absolute"),
                auto_fast_forward: true,
                repos: Some(repos),
                unavailable: None,
            }],
            source: ReportSource::Sync,
        }
    }

    fn model(repos: Vec<RepoReport>) -> Model {
        let mut model = Model {
            tab: Tab::Workspaces,
            ..Model::default()
        };
        update(&mut model, Msg::App(workspace(repos)));
        model
    }

    fn shown(model: &Model) -> Vec<String> {
        rows(model)
            .iter()
            .map(|row| match row {
                Row::Workspace { report, open, .. } => format!("{} open: {open}", report.workspace),
                Row::Repo { report, group, .. } => match group {
                    Some(group) => format!("{} open: {}", report.repo, group.open),
                    None => report.repo.to_string(),
                },
                Row::UpToDate { count, every } => format!("{count} up to date, every: {every}"),
                Row::Empty => "empty".into(),
            })
            .collect()
    }

    #[test]
    fn up_to_date_repositories_are_summed_up() {
        let model = model(vec![
            report("/ws/a", RepoState::UpToDate),
            report("/ws/b", RepoState::Behind(1)),
            report("/ws/c", RepoState::UpToDate),
        ]);
        assert_eq!(
            shown(&model),
            ["/ws open: true", "/ws/b", "2 up to date, every: false"]
        );
    }

    #[test]
    fn a_repository_holding_one_that_needs_attention_stays_for_context() {
        let model = model(vec![
            report("/ws/a", RepoState::UpToDate),
            report("/ws/a/inner", RepoState::Error("x".into())),
            report("/ws/a/other", RepoState::UpToDate),
        ]);
        assert_eq!(
            shown(&model),
            [
                "/ws open: true",
                "/ws/a open: true",
                "/ws/a/inner",
                "1 up to date, every: false"
            ]
        );
    }

    #[test]
    fn a_workspace_without_deviations_starts_closed_unless_all_are_shown() {
        let mut model = model(vec![
            report("/ws/a", RepoState::UpToDate),
            report("/ws/b", RepoState::UpToDate),
        ]);
        assert_eq!(shown(&model), ["/ws open: false"]);
        model.workspaces_tab.all = true;
        assert_eq!(shown(&model), ["/ws open: true", "/ws/a", "/ws/b"]);
    }

    #[test]
    fn the_selection_stays_on_its_repository_when_rows_above_disappear() {
        let mut model = model(vec![
            report("/ws/a", RepoState::Behind(1)),
            report("/ws/b", RepoState::Behind(1)),
        ]);
        model.workspaces_tab.selected = Some(Selection::Repo(repo("/ws/b")));
        update(
            &mut model,
            Msg::App(workspace(vec![
                report("/ws/a", RepoState::UpToDate),
                report("/ws/b", RepoState::Behind(1)),
            ])),
        );
        assert_eq!(
            selected_repo(&model).map(|r| r.repo.to_string()),
            Some("/ws/b".to_owned())
        );
    }

    #[test]
    fn a_hidden_selection_falls_back_to_the_first_repository() {
        let mut model = model(vec![
            report("/ws/a", RepoState::UpToDate),
            report("/ws/b", RepoState::Behind(1)),
        ]);
        model.workspaces_tab.selected = Some(Selection::Repo(repo("/ws/a")));
        assert_eq!(
            selected_repo(&model).map(|r| r.repo.to_string()),
            Some("/ws/b".to_owned())
        );
    }

    fn group_model() -> Model {
        let mut model = model(vec![
            report("/ws/a", RepoState::UpToDate),
            report("/ws/a/one", RepoState::UpToDate),
            report("/ws/a/two", RepoState::UpToDate),
            report("/ws/b", RepoState::Behind(1)),
        ]);
        model.workspaces_tab.all = true;
        model
    }

    #[test]
    fn left_closes_a_group_and_right_opens_it_again() {
        let mut model = group_model();
        model.workspaces_tab.selected = Some(Selection::Repo(repo("/ws/a")));
        close_or_leave(&mut model);
        assert_eq!(
            shown(&model),
            ["/ws open: true", "/ws/a open: false", "/ws/b"]
        );
        open(&mut model);
        assert_eq!(shown(&model).len(), 5);
    }

    #[test]
    fn a_closed_group_counts_its_nested_deviations() {
        let mut model = model(vec![
            report("/ws/a", RepoState::UpToDate),
            report("/ws/a/one", RepoState::Error("x".into())),
            report("/ws/a/two", RepoState::Behind(1)),
        ]);
        model
            .workspaces_tab
            .open
            .insert(PathBuf::from("/ws/a"), false);
        let rows = rows(&model);
        let Some(Row::Repo {
            group: Some(group), ..
        }) = rows.get(1)
        else {
            panic!("expected the group row, got {rows:?}")
        };
        assert_eq!(group.nested, 2);
        assert_eq!(
            group.deviations,
            [(Status::Warning, 1), (Status::Advisory, 1)]
        );
    }

    #[test]
    fn left_on_a_nested_repository_moves_to_its_parent_then_to_the_workspace() {
        let mut model = group_model();
        model.workspaces_tab.selected = Some(Selection::Repo(repo("/ws/a/one")));
        close_or_leave(&mut model);
        assert_eq!(
            model.workspaces_tab.selected,
            Some(Selection::Repo(repo("/ws/a")))
        );
        model.workspaces_tab.selected = Some(Selection::Repo(repo("/ws/b")));
        close_or_leave(&mut model);
        assert!(matches!(
            model.workspaces_tab.selected,
            Some(Selection::Workspace(_))
        ));
    }

    #[test]
    fn enter_on_a_workspace_heading_closes_and_opens_it() {
        let mut model = group_model();
        model.workspaces_tab.selected = Some(Selection::Workspace(
            WorkspacePath::try_from(PathBuf::from("/ws")).expect("BUG"),
        ));
        assert!(toggle_workspace(&mut model));
        assert_eq!(shown(&model), ["/ws open: false"]);
        assert!(toggle_workspace(&mut model));
        assert_eq!(shown(&model).len(), 5);
    }

    #[test]
    fn enter_on_a_repository_is_left_to_the_fast_forward() {
        let mut model = group_model();
        model.workspaces_tab.selected = Some(Selection::Repo(repo("/ws/b")));
        assert!(!toggle_workspace(&mut model));
    }

    #[test]
    fn sorting_by_status_puts_the_most_urgent_first_and_keeps_nesting() {
        let mut model = model(vec![
            report("/ws/a", RepoState::Behind(1)),
            report("/ws/a/one", RepoState::UpToDate),
            report("/ws/a/two", RepoState::Error("x".into())),
            report("/ws/b", RepoState::Error("x".into())),
            report("/ws/c", RepoState::Skipped(SkipReason::TrackedChanges)),
        ]);
        model.workspaces_tab.all = true;
        model.workspaces_tab.by_status = true;
        assert_eq!(
            shown(&model),
            [
                "/ws open: true",
                "/ws/b",
                "/ws/c",
                "/ws/a open: true",
                "/ws/a/two",
                "/ws/a/one"
            ]
        );
    }

    #[test]
    fn a_search_shows_matching_repositories_with_their_parents() {
        let mut model = model(vec![
            report("/ws/a", RepoState::UpToDate),
            report("/ws/a/portal", RepoState::UpToDate),
            report("/ws/a/orders", RepoState::Behind(1)),
            report("/ws/b", RepoState::Behind(1)),
        ]);
        for key in [KeyCode::Char('/'), KeyCode::Char('P'), KeyCode::Char('o')] {
            update(&mut model, Msg::Key(KeyEvent::new(key, KeyModifiers::NONE)));
        }
        assert_eq!(
            shown(&model),
            ["/ws open: true", "/ws/a open: true", "/ws/a/portal"]
        );
    }

    #[test]
    fn escape_ends_the_search_and_shows_the_list_again() {
        let mut model = model(vec![report("/ws/b", RepoState::Behind(1))]);
        for key in [KeyCode::Char('/'), KeyCode::Char('x'), KeyCode::Enter] {
            update(&mut model, Msg::Key(KeyEvent::new(key, KeyModifiers::NONE)));
        }
        assert_eq!(shown(&model), ["/ws open: false"], "nothing matches");
        update(
            &mut model,
            Msg::Key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)),
        );
        assert_eq!(shown(&model), ["/ws open: true", "/ws/b"]);
    }

    #[test]
    fn keys_go_into_the_search_while_it_is_open() {
        let mut model = model(vec![report("/ws/b", RepoState::Behind(1))]);
        for key in [KeyCode::Char('/'), KeyCode::Char('q'), KeyCode::Char('r')] {
            let commands = update(&mut model, Msg::Key(KeyEvent::new(key, KeyModifiers::NONE)));
            assert_eq!(commands, Vec::new());
        }
        assert!(!model.should_quit());
        assert_eq!(model.workspaces_tab.query, "qr");
    }
}
