//! The list of repositories over the state of the window.

use hud_application::usecases::workspaces::RepoReport;
use hud_display::repos::Repos;
pub(crate) use hud_display::repos::{
    Group, Leave, RepoList, Row, Selection, branch, current_status,
};

use crate::model::Model;
use crate::status::Status;

fn read<'a, T>(model: &'a Model, read: impl FnOnce(&Repos<'a, '_>) -> T) -> T {
    read(&Repos {
        workspaces: &model.workspaces,
        list: &model.repos,
        is_recent: &|repo| model.recent_ok.contains_key(repo),
        label: &|repo| model.repo_label(repo),
    })
}

pub(crate) fn status(model: &Model, report: &RepoReport) -> Status {
    read(model, |repos| repos.status(report))
}

pub(crate) fn deviations<'r>(
    model: &Model,
    reports: impl IntoIterator<Item = &'r RepoReport>,
) -> Vec<(Status, usize)> {
    read(model, |repos| repos.deviations(reports))
}

#[expect(
    clippy::redundant_closure_for_method_calls,
    reason = "the method is not general over the borrow of its own state"
)]
pub(crate) fn rows(model: &Model) -> Vec<Row<'_>> {
    read(model, |repos| repos.rows())
}

pub(crate) fn selected_index(model: &Model, rows: &[Row<'_>]) -> Option<usize> {
    read(model, |repos| repos.selected_index(rows))
}

pub(crate) fn stepped(model: &Model, step: isize) -> Option<Selection> {
    read(model, |repos| repos.stepped(step))
}

#[expect(
    clippy::redundant_closure_for_method_calls,
    reason = "the method is not general over the borrow of its own state"
)]
pub(crate) fn leave(model: &Model) -> Option<Leave> {
    read(model, |repos| repos.leave())
}
