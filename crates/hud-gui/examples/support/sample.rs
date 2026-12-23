//! Made-up state of a busy machine, for the preview and the render tests.

use std::path::PathBuf;

use hud_application::ports::system::{SystemSample, Volume};
use hud_application::ports::telemetry::{ClaudeTelemetry, ReceiverState, telemetry_entries};
use hud_application::ports::updates::{Availability, SourceCheck};
use hud_application::settings::{ProviderSettings, Settings, WorkspaceSettings};
use hud_application::usecases::telemetry::TelemetryStatus;
use hud_application::usecases::updates::SourceReport;
use hud_application::usecases::usage::{
    ModelUsage, PeriodKpis, PeriodUsage, SourceState, SourceUsage, UsageReport,
};
use hud_application::usecases::workspaces::{RepoReport, RepoState, WorkspaceReport};
use hud_application::{AppEvent, ReportSource};
use hud_domain::WorkspacePath;
use hud_domain::action::{ActionId, ActionKind, ActionRecord, Outcome, Trigger};
use hud_domain::activity::ActivityCalendar;
use hud_domain::git::{BranchName, CommitId, Head, RepoPath, RepoStatus, SkipReason, Upstream};
use hud_domain::update::{PackageKind, PackageName, SourceId, UpdateCandidate, Version};
use hud_domain::usage::{
    Accuracy, CostEstimate, Measured, ModelId, PRICES_AS_OF, Period, PlanUsage, PlanWindow,
    Provider, TelemetryTotals, TokenUsage,
};
use jiff::{SignedDuration, Timestamp, ToSpan};

pub const HOME: &str = "/Users/sample";

type Error = Box<dyn std::error::Error>;

fn workspace(path: &str) -> Result<WorkspacePath, Error> {
    Ok(WorkspacePath::try_from(PathBuf::from(path))?)
}

const PROJECTS: &str = "/Users/sample/workspace/projects";
const OSS: &str = "/Users/sample/oss";
const EXTERNAL: &str = "/Volumes/extern";

pub fn settings() -> Result<Settings, Error> {
    let workspaces = [(PROJECTS, true), (OSS, true), (EXTERNAL, false)]
        .into_iter()
        .map(|(path, auto_fast_forward)| {
            Ok(WorkspaceSettings {
                path: workspace(path)?,
                auto_fast_forward,
            })
        })
        .collect::<Result<_, Error>>()?;
    let defaults = Settings::default();
    Ok(Settings {
        workspaces,
        codex: ProviderSettings {
            enabled: true,
            ..defaults.codex
        },
        ..defaults
    })
}

fn repo(
    path: &str,
    branch: &str,
    ahead: u32,
    behind: u32,
    state: RepoState,
) -> Result<RepoReport, Error> {
    let changes = u32::from(state == RepoState::Skipped(SkipReason::TrackedChanges)) * 4;
    let upstream = state != RepoState::Skipped(SkipReason::NoUpstream);
    Ok(RepoReport {
        repo: RepoPath::try_from(PathBuf::from(path))?,
        status: Some(RepoStatus {
            head: Head::Branch(BranchName::try_from(branch.to_owned())?),
            head_oid: Some(CommitId::try_from(
                "3cc9707aa1b2c3d4e5f60718293a4b5c6d7e8f90",
            )?),
            upstream: if upstream {
                Some(Upstream {
                    name: format!("origin/{branch}"),
                    oid: CommitId::try_from("6d0346200112233445566778899aabbccddeeff0")?,
                })
            } else {
                None
            },
            ahead,
            behind,
            tracked_changes: changes,
            untracked: 2,
            operation: None,
        }),
        state,
    })
}

fn workspaces() -> Result<Vec<WorkspaceReport>, Error> {
    use RepoState::{Behind, Skipped, UpToDate};
    let mut repos = Vec::new();
    for (name, branch, ahead, behind, state) in [
        ("NETZbau", "main", 0, 0, UpToDate),
        ("NETZbau/netzplan", "main", 0, 0, UpToDate),
        ("NETZbau/tarife", "main", 0, 2, Behind(2)),
        (
            "dotfiles",
            "main",
            0,
            1,
            Skipped(SkipReason::TrackedChanges),
        ),
        ("macos-hud", "main", 0, 3, Behind(3)),
        ("notizen", "entwurf", 0, 0, Skipped(SkipReason::NoUpstream)),
        ("skills-hub", "main", 2, 0, Skipped(SkipReason::Ahead(2))),
        (
            "takt",
            "feature/x",
            1,
            2,
            Skipped(SkipReason::Diverged {
                ahead: 1,
                behind: 2,
            }),
        ),
        ("website", "main", 0, 1, Behind(1)),
    ] {
        repos.push(repo(
            &format!("{PROJECTS}/{name}"),
            branch,
            ahead,
            behind,
            state,
        )?);
    }
    for index in 0..55 {
        let path = format!("{PROJECTS}/service-{index:02}");
        repos.push(repo(&path, "main", 0, 0, UpToDate)?);
    }
    repos.sort_by(|a, b| a.repo.cmp(&b.repo));
    let oss = [
        "bat", "fd", "gitui", "helix", "ratatui", "ripgrep", "tokio", "zoxide",
    ]
    .into_iter()
    .map(|name| repo(&format!("{OSS}/{name}"), "main", 0, 0, UpToDate))
    .collect::<Result<_, Error>>()?;
    let report = |path, repos, unavailable: Option<&str>| -> Result<_, Error> {
        Ok(WorkspaceReport {
            workspace: workspace(path)?,
            auto_fast_forward: path != EXTERNAL,
            repos,
            unavailable: unavailable.map(str::to_owned),
        })
    };
    Ok(vec![
        report(PROJECTS, Some(repos), None)?,
        report(OSS, Some(oss), None)?,
        report(EXTERNAL, None, Some("No such file or directory"))?,
    ])
}

fn candidate(
    kind: PackageKind,
    name: &str,
    current: &str,
    latest: &str,
) -> Result<UpdateCandidate, Error> {
    Ok(UpdateCandidate {
        source: match kind {
            PackageKind::Formula | PackageKind::Cask => SourceId::Homebrew,
            PackageKind::NpmGlobal => SourceId::Npm,
            PackageKind::Skill => SourceId::Skills,
        },
        kind,
        name: PackageName::try_from(name.to_owned())?,
        current: Version::new(current),
        latest: Version::new(latest),
        pinned: name == "node@20",
    })
}

fn updates() -> Result<Vec<SourceReport>, Error> {
    use PackageKind::{Cask, Formula, NpmGlobal};
    let source = |source, version: &str, candidates| SourceReport {
        source,
        availability: Availability::Available(version.to_owned()),
        check: Some(Ok(SourceCheck {
            candidates,
            installed: Vec::new(),
            updates_known: true,
        })),
    };
    Ok(vec![
        source(
            SourceId::Homebrew,
            "7.0.9",
            vec![
                candidate(Cask, "firefox", "118.0", "119.0")?,
                candidate(Formula, "ripgrep", "15.1.0", "15.2.0")?,
                candidate(Formula, "wget", "1.21.4", "1.24.5")?,
                candidate(Cask, "zoom", "6.5.1", "6.6.0")?,
                candidate(Formula, "node@20", "20.11.0", "20.18.1")?,
            ],
        ),
        source(
            SourceId::Npm,
            "11.4.2",
            vec![
                candidate(NpmGlobal, "npm-check-updates", "18.0.1", "18.3.0")?,
                candidate(NpmGlobal, "pnpm", "10.12.1", "10.14.0")?,
                candidate(NpmGlobal, "typescript", "5.9.3", "6.0.2")?,
                candidate(NpmGlobal, "wrangler", "4.81.0", "4.151.1")?,
            ],
        ),
        SourceReport {
            source: SourceId::Skills,
            availability: Availability::Available("1.7.2".to_owned()),
            check: Some(Ok(SourceCheck {
                candidates: Vec::new(),
                installed: vec![String::new(); 72],
                updates_known: false,
            })),
        },
    ])
}

fn cost(micro_usd: u64) -> CostEstimate {
    CostEstimate {
        micro_usd,
        prices_as_of: PRICES_AS_OF,
    }
}

fn tokens(input: u64, output: u64, write: u64, read: u64, reasoning: Option<u64>) -> TokenUsage {
    TokenUsage {
        input,
        output,
        cache_write_5m: write,
        cache_write_1h: 0,
        cache_read: read,
        reasoning,
    }
}

type ModelRow = (&'static str, u16, u64, TokenUsage, u64);

fn usage(
    provider: Provider,
    rows: &[ModelRow],
    activity: &[u64],
    now: Timestamp,
) -> Result<SourceUsage, Error> {
    let mut models = Vec::new();
    let mut shares = Vec::new();
    let mut total = TokenUsage::default();
    for (name, share, responses, tokens, micro_usd) in rows {
        let model = ModelId::try_from((*name).to_owned())?;
        shares.push((model.clone(), *share));
        total += *tokens;
        models.push(ModelUsage {
            provider,
            model,
            responses: *responses,
            sessions: 3,
            tokens: *tokens,
            cost: Some(cost(*micro_usd)),
        });
    }
    let claude = provider == Provider::Claude;
    let kpis = PeriodKpis {
        cache_hit: Some(if claude { 940 } else { 880 }),
        models: shares,
        subagents: claude.then_some(310),
        thinking: Some(if claude { 370 } else { 630 }),
        activity: activity.to_vec(),
        responses: rows.iter().map(|row| row.2).sum(),
        tool_calls: if claude { 837 } else { 212 },
        projects: [("macos-hud", 340), ("takt", 140), ("skills-hub", 70)]
            .map(|(name, share)| (name.to_owned(), share))
            .to_vec(),
    };
    let telemetry = if claude {
        TelemetryTotals {
            cost_micro_usd: 131_200_000,
            active_user_ms: 4_320_000,
            active_cli_ms: 13_200_000,
            lines_added: 1204,
            lines_removed: 388,
            commits: 9,
            pull_requests: 2,
            sessions: 5,
        }
    } else {
        TelemetryTotals::default()
    };
    let periods = Period::ALL
        .map(|period| PeriodUsage {
            period,
            models: models.clone(),
            sessions: Measured {
                value: 5,
                accuracy: Accuracy::Exact,
            },
            tokens: Measured {
                value: total,
                accuracy: Accuracy::Exact,
            },
            cost: Measured {
                value: cost(rows.iter().map(|row| row.4).sum()),
                accuracy: Accuracy::Estimated,
            },
            telemetry: Measured {
                value: telemetry,
                accuracy: Accuracy::Partial,
            },
            kpis: kpis.clone(),
        })
        .to_vec();
    let window = |minutes, used_permille, hours| PlanWindow {
        minutes: Some(minutes),
        used_permille,
        resets_at: now + SignedDuration::from_hours(hours),
    };
    Ok(SourceUsage {
        state: SourceState {
            provider,
            error: None,
            unreadable: 0,
            files: if claude { 474 } else { 165 },
            read_ms: 40,
        },
        periods,
        plan: (!claude).then(|| PlanUsage {
            at: now - SignedDuration::from_mins(3),
            plan: Some("plus".to_owned()),
            primary: Some(window(300, 860, 2)),
            secondary: Some(window(10_080, 410, 140)),
        }),
    })
}

/// Busy on weekdays, quiet on weekends; no randomness, so pictures compare.
fn calendar(now: Timestamp, peak: u64) -> ActivityCalendar {
    let today = now.to_zoned(jiff::tz::TimeZone::UTC).date();
    let weekday = i64::from(today.weekday().to_monday_zero_offset());
    let first_day = today
        .checked_sub((52 * 7 + weekday).days())
        .unwrap_or(today);
    let days = (0..=u64::try_from(52 * 7 + weekday).unwrap_or(0))
        .map(|day| {
            let noise = (day * 7919 + day * day * 31) % peak;
            if day % 7 >= 5 && !day.is_multiple_of(4) {
                0
            } else {
                noise
            }
        })
        .collect();
    ActivityCalendar { first_day, days }
}

const NPM_ERROR: &str = "npm error code EACCES\nnpm error syscall mkdir\nnpm error path /usr/local/lib/node_modules/wrangler\nnpm error Your user does not have permission to write to this folder.";

fn actions(now: Timestamp) -> Vec<ActionRecord> {
    use ActionKind::{FastForward, Fetch, Install};
    let failed = |text: &str| Some(Outcome::Failed(text.to_owned()));
    let done = || Some(Outcome::Succeeded);
    let rows = [
        (
            20,
            14_000,
            Install,
            "wrangler",
            Trigger::Manual,
            failed(NPM_ERROR),
        ),
        (
            24,
            3_000,
            Install,
            "zoom",
            Trigger::Manual,
            Some(Outcome::Skipped("needs a password".to_owned())),
        ),
        (
            46,
            400,
            FastForward,
            "/Users/sample/workspace/projects/takt-docs",
            Trigger::Auto,
            done(),
        ),
        (
            240,
            600,
            FastForward,
            "/Users/sample/workspace/projects/NETZbau",
            Trigger::Auto,
            done(),
        ),
        (1_130, 8_000, Install, "pnpm", Trigger::Manual, done()),
        (
            1_500,
            60_000,
            Fetch,
            "/Users/sample/workspace/projects/website",
            Trigger::Auto,
            Some(Outcome::TimedOut),
        ),
        (
            1_700,
            1_100,
            FastForward,
            "/Users/sample/oss/ratatui",
            Trigger::Auto,
            done(),
        ),
        (
            1_900,
            2_000,
            Install,
            "jq",
            Trigger::Manual,
            Some(Outcome::Cancelled),
        ),
    ];
    let mut id = 1000;
    (0..12)
        .flat_map(|round| rows.clone().map(|row| (round, row)))
        .map(|(round, (minutes, ms, kind, target, trigger, outcome))| {
            id -= 1;
            let started_at = now - SignedDuration::from_mins(minutes + round * 2_880);
            ActionRecord {
                id: ActionId(id),
                started_at,
                finished_at: Some(started_at + SignedDuration::from_millis(ms)),
                kind,
                target: target.to_owned(),
                trigger,
                summary: match kind {
                    Install => Some(format!("{target} 4.81.0 → 4.151.1")),
                    FastForward => Some("3 commits".to_owned()),
                    Fetch => None,
                },
                outcome,
            }
        })
        .collect()
}

/// Everything the agents would have reported a while after the start.
pub fn events(now: Timestamp) -> Result<Vec<AppEvent>, Error> {
    let claude = usage(
        Provider::Claude,
        &[
            (
                "claude-opus-5-5",
                709,
                1102,
                tokens(70_200, 163_800, 8_800_000, 128_000_000, None),
                104_120_000,
            ),
            (
                "claude-sonnet-5-5",
                287,
                611,
                tokens(27_100, 63_400, 3_500_000, 50_600_000, None),
                33_310_000,
            ),
            (
                "claude-haiku-4-5",
                4,
                38,
                tokens(1_800, 3_500, 100_000, 1_600_000, None),
                240_000,
            ),
        ],
        &[
            0, 0, 0, 0, 0, 0, 0, 12, 58, 91, 140, 122, 76, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
        now,
    )?;
    let codex = usage(
        Provider::Codex,
        &[(
            "gpt-5.6-luna",
            1000,
            214,
            tokens(1_200_000, 14_700, 0, 8_800_000, Some(25_000)),
            4_120_000,
        )],
        &[
            0, 0, 0, 0, 0, 0, 0, 0, 10, 42, 30, 55, 24, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
        now,
    )?;
    let volume = |name: &str, mount: &str, available| Volume {
        name: name.to_owned(),
        mount: PathBuf::from(mount),
        available,
        total: 494_000_000_000,
    };
    let mut events = vec![
        AppEvent::Workspaces {
            reports: workspaces()?,
            source: ReportSource::Sync,
        },
        AppEvent::Updates(updates()?),
        AppEvent::Usage(Box::new(UsageReport {
            sources: vec![claude, codex],
            calendar: calendar(now, 900),
            at: now,
        })),
        AppEvent::Telemetry(Box::new(TelemetryStatus {
            receiver: ReceiverState::Listening(4318),
            claude: ClaudeTelemetry::Disabled,
            entries: telemetry_entries(4318)
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value))
                .collect(),
        })),
        AppEvent::GitActivity(calendar(now, 23)),
        AppEvent::Volumes(vec![volume("Macintosh HD", "/", 8_600_000_000)]),
        AppEvent::Actions(actions(now)),
    ];
    events.extend((0..60_u64).map(|index| {
        let peak = if (30..39).contains(&index) { 34 } else { 0 };
        AppEvent::System(SystemSample {
            cpu_percent: u8::try_from(14 + index * 7 % 11 + peak).unwrap_or(100),
            memory_used: 11_500_000_000 + index % 3 * 90_000_000,
            memory_total: 17_179_869_184,
            processes: 512,
        })
    }));
    Ok(events)
}
