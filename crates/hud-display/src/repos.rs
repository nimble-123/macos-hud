//! Which rows the list of repositories shows and which one is selected.
//!
//! The selection is a workspace or repository, not a row number, so it stays
//! on the same entry when rows appear or disappear with a new report.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use hud_application::usecases::workspaces::{RepoReport, RepoState, WorkspaceReport};
use hud_domain::WorkspacePath;
use hud_domain::git::{Head, RepoPath, RepoStatus, SkipReason};

use crate::{Status, wrap_step};

/// Branch and counts as they are now. A fast-forwarded repository still
/// carries what git said before it moved to its upstream.
#[must_use]
pub fn current_status(report: &RepoReport) -> Option<RepoStatus> {
    let mut status = report.status.clone()?;
    if matches!(report.state, RepoState::FastForwarded(_)) {
        status.behind = 0;
        if let Some(upstream) = &status.upstream {
            status.head_oid = Some(upstream.oid.clone());
        }
    }
    Some(status)
}

/// What the user chose to see.
#[derive(Debug, Default)]
pub struct RepoList {
    /// Selected entry; `None` or one that is not shown means the first repository.
    pub selected: Option<Selection>,
    /// Every repository instead of only those that need attention.
    pub all: bool,
    /// Most urgent repositories first instead of by name.
    pub by_status: bool,
    /// Matches name and branch; empty shows everything.
    pub query: String,
    /// The search field takes the keys.
    pub searching: bool,
    /// Groups the user opened (`true`) or closed (`false`), by folder; the
    /// others open when something in them deviates.
    pub open: HashMap<PathBuf, bool>,
}

/// What can be selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    /// A workspace heading.
    Workspace(WorkspacePath),
    /// A repository.
    Repo(RepoPath),
}

/// A repository with others nested in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// Whether the nested repositories are shown.
    pub open: bool,
    /// Number of nested repositories, at any depth.
    pub nested: usize,
    /// Nested repositories per deviating status, most severe first.
    pub deviations: Vec<(Status, usize)>,
}

/// One row of the list.
#[derive(Debug)]
pub enum Row<'a> {
    /// Heading of a workspace.
    Workspace {
        /// The workspace.
        report: &'a WorkspaceReport,
        /// Its repositories are shown.
        open: bool,
        /// Repositories that match the search, if there is one.
        hits: Option<usize>,
    },
    /// A repository below its workspace or nested in another repository.
    Repo {
        /// The repository.
        report: &'a RepoReport,
        /// The name is shown relative to this folder.
        base: &'a Path,
        /// Number of repositories it is nested in.
        level: usize,
        /// Set when other repositories are nested in it.
        group: Option<Group>,
    },
    /// Up-to-date repositories that are left out; `every` when that is all of them.
    UpToDate {
        /// How many.
        count: usize,
        /// The workspace has no others.
        every: bool,
    },
    /// The workspace holds no repositories, or the scan has not found any yet.
    Empty,
}

impl<'a> Row<'a> {
    /// The repository a row shows, if it shows one.
    #[must_use]
    pub fn repo(&self) -> Option<&'a RepoReport> {
        match self {
            Self::Repo { report, .. } => Some(report),
            Self::Workspace { .. } | Self::UpToDate { .. } | Self::Empty => None,
        }
    }

    /// What selecting this row selects; `None` for rows that cannot be selected.
    #[must_use]
    pub fn selection(&self) -> Option<Selection> {
        match self {
            Self::Workspace { report, .. } => Some(Selection::Workspace(report.workspace.clone())),
            Self::Repo { report, .. } => Some(Selection::Repo(report.repo.clone())),
            Self::UpToDate { .. } | Self::Empty => None,
        }
    }

    /// Folder and state of a row that opens and closes.
    #[must_use]
    pub fn fold(&self) -> Option<(&'a Path, bool)> {
        match self {
            Self::Workspace { report, open, .. } => Some((report.workspace.as_path(), *open)),
            Self::Repo {
                report,
                group: Some(group),
                ..
            } => Some((report.repo.as_path(), group.open)),
            Self::Repo { group: None, .. } | Self::UpToDate { .. } | Self::Empty => None,
        }
    }
}

/// The checked-out branch; `None` for a detached `HEAD` or an unread status.
#[must_use]
pub fn branch(report: &RepoReport) -> Option<&str> {
    match &report.status.as_ref()?.head {
        Head::Branch(name) => Some(name.as_str()),
        Head::Detached => None,
    }
}

/// What `←` does on the selected row.
#[derive(Debug, PartialEq, Eq)]
pub enum Leave {
    /// Closes this open group.
    Close(PathBuf),
    /// Selects the row it belongs to.
    Select(Selection),
}

/// The workspaces as the user chose to see them.
pub struct Repos<'a, 'f> {
    /// All workspaces with what is known about them.
    pub workspaces: &'a [WorkspaceReport],
    /// What the user chose to see.
    pub list: &'f RepoList,
    /// Whether a fast-forward of the repository is still highlighted.
    pub is_recent: &'f dyn Fn(&RepoPath) -> bool,
    /// The name of a repository as the list shows it.
    pub label: &'f dyn Fn(&RepoPath) -> String,
}

impl<'a> Repos<'a, '_> {
    /// Status of a repository as the list shows it.
    #[must_use]
    pub fn status(&self, report: &RepoReport) -> Status {
        Status::of_repo(&report.state, (self.is_recent)(&report.repo))
    }

    /// Number of `repos` per deviating status, most severe first.
    pub fn deviations<'r>(
        &self,
        repos: impl IntoIterator<Item = &'r RepoReport>,
    ) -> Vec<(Status, usize)> {
        let statuses: Vec<Status> = repos
            .into_iter()
            .map(|report| self.status(report))
            .collect();
        Status::DEVIATIONS
            .into_iter()
            .map(|wanted| (wanted, statuses.iter().filter(|s| **s == wanted).count()))
            .filter(|(_, count)| *count > 0)
            .collect()
    }

    fn is_open(&self, path: &Path, deviates: bool) -> bool {
        self.list
            .open
            .get(path)
            .copied()
            .unwrap_or(self.list.all || deviates)
    }

    /// Rows in display order. Unless every repository is wanted, a repository is
    /// shown when it needs attention or holds one that does, so nested rows keep
    /// their context; a closed group hides what is nested in it.
    #[must_use]
    pub fn rows(&self) -> Vec<Row<'a>> {
        let mut rows = Vec::new();
        for workspace in self.workspaces {
            self.workspace_rows(workspace, &mut rows);
        }
        rows
    }

    fn workspace_rows(&self, workspace: &'a WorkspaceReport, rows: &mut Vec<Row<'a>>) {
        let repos = workspace.repos.as_deref().unwrap_or_default();
        let attention: Vec<&Path> = repos
            .iter()
            .filter(|report| self.status(report) != Status::Neutral)
            .map(|report| report.repo.as_path())
            .collect();
        let hits = self.hits(repos);
        let open = match &hits {
            Some(hits) => !hits.is_empty(),
            None => self.is_open(workspace.workspace.as_path(), !attention.is_empty()),
        };
        rows.push(Row::Workspace {
            report: workspace,
            open,
            hits: hits.as_ref().map(Vec::len),
        });
        if workspace.repos.is_none() || !open {
            return;
        }
        if repos.is_empty() {
            rows.push(Row::Empty);
            return;
        }
        let ordered = self.ordered(repos);
        let mut hidden = 0;
        let mut closed: Option<&Path> = None;
        // Every repository comes right before the ones nested inside it.
        let mut outer: Vec<&Path> = Vec::new();
        for (index, report) in ordered.iter().copied().enumerate() {
            let path = report.repo.as_path();
            while outer.last().is_some_and(|parent| !path.starts_with(parent)) {
                outer.pop();
            }
            let base = outer
                .last()
                .copied()
                .unwrap_or(workspace.workspace.as_path());
            let level = outer.len();
            outer.push(path);
            if closed.is_some_and(|group| path.starts_with(group)) {
                continue;
            }
            closed = None;
            let holds = |repos: &[&Path]| repos.iter().any(|repo| repo.starts_with(path));
            let shown = match &hits {
                Some(hits) => holds(hits),
                None => self.list.all || holds(&attention),
            };
            if !shown {
                // A search hides what does not match without summing it up.
                hidden += usize::from(hits.is_none());
                continue;
            }
            let nested: Vec<&RepoReport> = ordered[index + 1..]
                .iter()
                .copied()
                .take_while(|inner| inner.repo.as_path().starts_with(path))
                .collect();
            let group = (!nested.is_empty()).then(|| {
                let deviations = self.deviations(nested.iter().copied());
                let open = hits.is_some() || self.is_open(path, !deviations.is_empty());
                if !open {
                    closed = Some(path);
                }
                Group {
                    open,
                    nested: nested.len(),
                    deviations,
                }
            });
            rows.push(Row::Repo {
                report,
                base,
                level,
                group,
            });
        }
        if hidden > 0 {
            rows.push(Row::UpToDate {
                count: hidden,
                every: hidden == repos.len(),
            });
        }
    }

    /// Paths of `repos` whose name or branch contains the search text, ignoring
    /// case; `None` without a search.
    fn hits<'r>(&self, repos: &'r [RepoReport]) -> Option<Vec<&'r Path>> {
        let query = self.list.query.to_lowercase();
        if query.is_empty() {
            return None;
        }
        let found = repos
            .iter()
            .filter(|report| {
                let in_branch = branch(report).is_some_and(|b| b.to_lowercase().contains(&query));
                let name = (self.label)(&report.repo).to_lowercase();
                in_branch || name.contains(&query)
            })
            .map(|report| report.repo.as_path())
            .collect();
        Some(found)
    }

    /// `repos` (sorted by path) in display order: by name, or most urgent first
    /// among siblings; nested repositories always follow the one they are in.
    fn ordered<'r>(&self, repos: &'r [RepoReport]) -> Vec<&'r RepoReport> {
        let all: Vec<&RepoReport> = repos.iter().collect();
        if !self.list.by_status {
            return all;
        }
        let mut ordered = Vec::with_capacity(all.len());
        self.sort_siblings(&all, &mut ordered);
        ordered
    }

    /// Splits `repos` into siblings with what is nested in each, sorts the
    /// siblings by urgency and does the same inside each of them.
    fn sort_siblings<'r>(&self, repos: &[&'r RepoReport], out: &mut Vec<&'r RepoReport>) {
        let mut siblings: Vec<&[&RepoReport]> = Vec::new();
        let mut start = 0;
        while start < repos.len() {
            let path = repos[start].repo.as_path();
            let len = 1 + repos[start + 1..]
                .iter()
                .take_while(|inner| inner.repo.as_path().starts_with(path))
                .count();
            siblings.push(&repos[start..start + len]);
            start += len;
        }
        // Stable, so equally urgent siblings keep their order by name.
        siblings.sort_by_key(|family| self.urgency(family[0]));
        for family in siblings {
            out.push(family[0]);
            self.sort_siblings(&family[1..], out);
        }
    }

    /// Rank when sorting by status: errors, diverged, other skips, behind, fresh
    /// fast-forwards, up to date.
    fn urgency(&self, report: &RepoReport) -> u8 {
        match &report.state {
            RepoState::Error(_) => 0,
            RepoState::Skipped(SkipReason::Diverged { .. }) => 1,
            RepoState::Skipped(_) => 2,
            RepoState::Behind(_) => 3,
            RepoState::FastForwarded(_) if self.status(report) == Status::Ok => 4,
            RepoState::FastForwarded(_) | RepoState::UpToDate => 5,
        }
    }

    /// Index of the selected row: the selected entry, else the first repository,
    /// else the first workspace.
    #[must_use]
    pub fn selected_index(&self, rows: &[Row<'_>]) -> Option<usize> {
        let wanted = self.list.selected.as_ref();
        wanted
            .and_then(|wanted| {
                rows.iter()
                    .position(|row| row.selection().as_ref() == Some(wanted))
            })
            .or_else(|| rows.iter().position(|row| row.repo().is_some()))
            .or_else(|| rows.iter().position(|row| row.selection().is_some()))
    }

    /// The selection after moving by `step` rows that can be selected, wrapping
    /// at both ends.
    #[must_use]
    pub fn stepped(&self, step: isize) -> Option<Selection> {
        let rows = self.rows();
        let selectable: Vec<usize> = (0..rows.len())
            .filter(|index| rows[*index].selection().is_some())
            .collect();
        let current = self
            .selected_index(&rows)
            .and_then(|index| selectable.iter().position(|row| *row == index))
            .unwrap_or(0);
        let next = selectable.get(wrap_step(current, step, selectable.len()))?;
        rows[*next].selection()
    }

    /// Closes the selected group, else moves to the row it belongs to.
    #[must_use]
    pub fn leave(&self) -> Option<Leave> {
        let rows = self.rows();
        let row = rows.get(self.selected_index(&rows)?)?;
        if let Some((path, true)) = row.fold() {
            return Some(Leave::Close(path.to_path_buf()));
        }
        let Row::Repo { base, level, .. } = row else {
            return None;
        };
        let folder = base.to_path_buf();
        let parent = if *level > 0 {
            Selection::Repo(RepoPath::try_from(folder).ok()?)
        } else {
            Selection::Workspace(WorkspacePath::try_from(folder).ok()?)
        };
        Some(Leave::Select(parent))
    }
}
