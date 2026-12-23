//! Homebrew formulae and casks.

use std::collections::VecDeque;
use std::time::Duration;

use futures::future::BoxFuture;
use hud_application::ports::updates::{
    Availability, InstallOutcome, InstallStep, SourceCheck, UpdateError, UpdateSource,
};
use hud_domain::update::{
    InstallPermit, InstallTarget, PackageKind, PackageName, SourceId, UpdateCandidate, Version,
};
use serde::Deserialize;
use tokio::sync::mpsc;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use super::brew_output::{BrewOutput, Step};
use crate::process::{ProcessError, ProcessOutput, ProcessRunner, ProcessSpec, TERMINAL_COLUMNS};

const TOOL: &str = "brew";
const QUICK: Duration = Duration::from_secs(30);
const INDEX_UPDATE: Duration = Duration::from_secs(120);
const OUTDATED: Duration = Duration::from_secs(120);
/// Longest time without a new line or phase, and per package in total.
const UPGRADE: Duration = Duration::from_mins(15);
/// Pieces of output that may wait to be read.
const OUTPUT_BUFFER: usize = 16;

/// Homebrew through its CLI.
#[derive(Debug, Clone)]
pub struct Brew<R> {
    runner: R,
    program: String,
    /// How long an upgrade may go without getting on before it is stopped.
    patience: Duration,
}

impl<R: ProcessRunner> Brew<R> {
    /// `program` is `brew` or an explicit path from the config.
    pub fn new(runner: R, program: impl Into<String>) -> Self {
        Self {
            runner,
            program: program.into(),
            patience: UPGRADE,
        }
    }

    fn spec(&self, args: &[&str], timeout: Duration) -> ProcessSpec {
        let mut spec = ProcessSpec::new(self.program.clone(), args, timeout);
        spec.env = [
            ("HOMEBREW_NO_AUTO_UPDATE", "1"),
            ("HOMEBREW_NO_ENV_HINTS", "1"),
            ("HOMEBREW_NO_COLOR", "1"),
            ("NONINTERACTIVE", "1"),
        ]
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
        spec
    }

    async fn run(&self, args: &[&str], timeout: Duration) -> Result<ProcessOutput, UpdateError> {
        let spec = self.spec(args, timeout);
        self.runner.run(spec).await.map_err(update_error)
    }

    /// Runs brew over several packages with a terminal as its output, the
    /// only way it shows download progress, and reports the steps it draws.
    async fn run_followed(
        &self,
        args: &[&str],
        packages: usize,
        output: &mut BrewOutput,
        steps: &mpsc::Sender<InstallStep>,
    ) -> Result<Option<i32>, UpdateError> {
        let timeout = UPGRADE * u32::try_from(packages).unwrap_or(u32::MAX);
        let mut spec = self.spec(args, timeout);
        spec.env.extend([
            // The same as `brew upgrade -y`: hud has asked already.
            ("HOMEBREW_NO_ASK".to_owned(), "1".to_owned()),
            ("TERM".to_owned(), "xterm-256color".to_owned()),
            ("COLUMNS".to_owned(), TERMINAL_COLUMNS.to_string()),
        ]);
        if std::env::var_os("SUDO_ASKPASS").is_none() {
            // Makes sudo fail at once. It would otherwise ask on hud's own
            // terminal and hold up every other package of the run.
            spec.env
                .push(("SUDO_ASKPASS".to_owned(), "/usr/bin/false".to_owned()));
        }
        let (sender, mut chunks) = mpsc::channel(OUTPUT_BUFFER);
        let run = self.runner.run_in_terminal(spec, sender);
        tokio::pin!(run);
        let mut deadline = Instant::now() + self.patience;
        let code = loop {
            tokio::select! {
                biased;
                Some(chunk) = chunks.recv() => {
                    let lines = output.lines_read();
                    let found = output.feed(&chunk);
                    if !found.is_empty() || output.lines_read() > lines {
                        deadline = Instant::now() + self.patience;
                    }
                    report(steps, found).await;
                }
                code = &mut run => break code.map_err(update_error),
                // One hanging package must not use up the time of all others.
                () = tokio::time::sleep_until(deadline) => break Err(UpdateError::TimedOut(TOOL)),
            }
        };
        while let Ok(chunk) = chunks.try_recv() {
            report(steps, output.feed(&chunk)).await;
        }
        report(steps, output.end_run()).await;
        code
    }

    async fn check_inner(&self) -> Result<SourceCheck, UpdateError> {
        // A failed index update (e.g. offline) still allows listing what is known locally.
        match self.run(&["update", "--quiet"], INDEX_UPDATE).await {
            Ok(output) if output.code == Some(0) => {}
            Ok(output) => tracing::warn!(stderr = %last_line(&output.stderr), "brew update failed"),
            Err(error) => tracing::warn!(%error, "brew update failed"),
        }
        let output = self.run(&["outdated", "--json=v2"], OUTDATED).await?;
        if output.code != Some(0) {
            return Err(UpdateError::Failed {
                tool: TOOL,
                message: last_line(&output.stderr),
            });
        }
        Ok(SourceCheck {
            candidates: parse_outdated(&output.stdout)?,
            installed: Vec::new(),
            updates_known: true,
        })
    }

    /// Downloads everything first, then installs, as `brew upgrade` does.
    ///
    /// Formulae and casks need separate runs, because one name can stand for
    /// both. With both kinds, the casks are therefore downloaded up front;
    /// the last run finds them in brew's cache.
    async fn upgrade(
        &self,
        permits: Vec<InstallPermit>,
        steps: mpsc::Sender<InstallStep>,
        stop: CancellationToken,
    ) -> Vec<Result<InstallOutcome, UpdateError>> {
        let Some(packages) = permits
            .iter()
            .map(|permit| brew_package(permit.target()))
            .collect::<Option<Vec<_>>>()
        else {
            return vec![Err(UpdateError::WrongTarget(TOOL)); permits.len()];
        };
        // Whatever has no result when brew is stopped was cancelled.
        let mut results = vec![Err(UpdateError::Cancelled(TOOL)); packages.len()];
        let mut output = BrewOutput::new(&packages);
        let of_kind = |kind| -> Vec<usize> {
            (0..packages.len())
                .filter(|index| packages[*index].kind == kind)
                .collect()
        };
        let mut runs = VecDeque::from([of_kind(PackageKind::Formula), of_kind(PackageKind::Cask)]);
        runs.retain(|run| !run.is_empty());
        if runs.len() > 1 {
            let casks = &runs[1];
            let args = brew_args(&["fetch", "--cask"], &packages, casks);
            output.begin_run(PackageKind::Cask, casks);
            match self
                .run_followed(&args, casks.len(), &mut output, &steps)
                .await
            {
                Ok(Some(0)) => {}
                Err(UpdateError::Cancelled(_)) => return results,
                // The upgrade tries again and says which cask fails and why.
                Ok(_) => tracing::warn!(error = output.run_error(), "brew fetch failed"),
                Err(error) => tracing::warn!(%error, "brew fetch failed"),
            }
        }
        let mut begun = false;
        while let Some(run) = runs.pop_front() {
            if begun && stop.is_cancelled() {
                return results;
            }
            begun = true;
            let kind = packages[run[0]].kind;
            let command: &[&str] = if kind == PackageKind::Cask {
                &["upgrade", "--cask"]
            } else {
                &["upgrade"]
            };
            let args = brew_args(command, &packages, &run);
            output.begin_run(kind, &run);
            let code = self
                .run_followed(&args, run.len(), &mut output, &steps)
                .await;
            let left_behind = match &code {
                Ok(Some(0)) => Vec::new(),
                Ok(_) | Err(UpdateError::TimedOut(_)) => self.still_outdated(&packages, &run).await,
                Err(error) => {
                    let cancelled = matches!(error, UpdateError::Cancelled(_));
                    for &index in &run {
                        results[index] = Err(error.clone());
                    }
                    if cancelled {
                        return results;
                    }
                    continue;
                }
            };
            for &index in &run {
                if run.len() > 1
                    && left_behind.contains(&index)
                    && !output.was_begun(index)
                    && output.failure(index).is_none()
                {
                    // brew gave up before its turn, because of another package.
                    runs.push_front(vec![index]);
                    continue;
                }
                results[index] = match output.failure(index) {
                    Some(failure) => failure,
                    None if !left_behind.contains(&index) => Ok(output.installed(index)),
                    None if code.is_err() && (run.len() == 1 || output.is_current(index)) => {
                        Err(UpdateError::TimedOut(TOOL))
                    }
                    None => output.run_failure(),
                };
            }
        }
        results
    }

    /// Which of the packages a failed run left behind. brew carries on after
    /// a failure, so its exit code alone does not tell.
    async fn still_outdated(&self, packages: &[&UpdateCandidate], run: &[usize]) -> Vec<usize> {
        if let [index] = run {
            return vec![*index];
        }
        let listed = match self.run(&["outdated", "--json=v2"], OUTDATED).await {
            Ok(output) if output.code == Some(0) => parse_outdated(&output.stdout),
            Ok(output) => Err(failed(last_line(&output.stderr))),
            Err(error) => Err(error),
        };
        match listed {
            Ok(listed) => run
                .iter()
                .copied()
                .filter(|index| {
                    let package = packages[*index];
                    listed
                        .iter()
                        .any(|left| left.kind == package.kind && left.name == package.name)
                })
                .collect(),
            Err(error) => {
                tracing::warn!(%error, "could not tell which upgrades failed");
                run.to_vec()
            }
        }
    }
}

fn brew_args<'a>(
    command: &[&'a str],
    packages: &[&'a UpdateCandidate],
    run: &[usize],
) -> Vec<&'a str> {
    let names = run.iter().map(|index| packages[*index].name.as_str());
    command.iter().copied().chain(names).collect()
}

pub(super) fn failed(message: String) -> UpdateError {
    UpdateError::Failed {
        tool: TOOL,
        message,
    }
}

fn brew_package(target: &InstallTarget) -> Option<&UpdateCandidate> {
    match target {
        InstallTarget::Package(candidate) => match candidate.kind {
            PackageKind::Formula | PackageKind::Cask => Some(candidate),
            PackageKind::NpmGlobal | PackageKind::Skill => None,
        },
        InstallTarget::AllSkills => None,
    }
}

async fn report(steps: &mpsc::Sender<InstallStep>, found: Vec<Step>) {
    for (index, phase) in found {
        let _ = steps.send(InstallStep { index, phase }).await;
    }
}

fn update_error(error: ProcessError) -> UpdateError {
    match error {
        ProcessError::NotFound { .. } => UpdateError::Missing(TOOL),
        ProcessError::TimedOut { .. } => UpdateError::TimedOut(TOOL),
        ProcessError::Cancelled { .. } => UpdateError::Cancelled(TOOL),
        ProcessError::Io { source, .. } => UpdateError::Failed {
            tool: TOOL,
            message: source.to_string(),
        },
    }
}

impl<R: ProcessRunner> UpdateSource for Brew<R> {
    fn id(&self) -> SourceId {
        SourceId::Homebrew
    }

    fn availability(&self) -> BoxFuture<'_, Availability> {
        Box::pin(async move {
            match self.run(&["--version"], QUICK).await {
                Ok(output) if output.code == Some(0) => Availability::Available(
                    output
                        .stdout
                        .lines()
                        .next()
                        .unwrap_or_default()
                        .trim_start_matches("Homebrew ")
                        .to_owned(),
                ),
                Ok(output) => Availability::Broken(last_line(&output.stderr)),
                Err(UpdateError::Missing(_)) => Availability::Missing,
                Err(error) => Availability::Broken(error.to_string()),
            }
        })
    }

    fn check(&self) -> BoxFuture<'_, Result<SourceCheck, UpdateError>> {
        Box::pin(self.check_inner())
    }

    fn install(&self, permit: InstallPermit) -> BoxFuture<'_, Result<InstallOutcome, UpdateError>> {
        Box::pin(async move {
            // Nobody follows the steps of this call.
            let (steps, _) = mpsc::channel(1);
            self.upgrade(vec![permit], steps, CancellationToken::new())
                .await
                .pop()
                .unwrap_or(Err(UpdateError::WrongTarget(TOOL)))
        })
    }

    fn installs_together(&self) -> bool {
        true
    }

    fn install_together(
        &self,
        permits: Vec<InstallPermit>,
        steps: mpsc::Sender<InstallStep>,
        stop: CancellationToken,
    ) -> BoxFuture<'_, Vec<Result<InstallOutcome, UpdateError>>> {
        Box::pin(self.upgrade(permits, steps, stop))
    }
}

/// `brew outdated --json=v2`; formulae and casks share one entry shape.
#[derive(Debug, Deserialize)]
struct Outdated {
    #[serde(default)]
    formulae: Vec<Entry>,
    #[serde(default)]
    casks: Vec<Entry>,
}

#[derive(Debug, Deserialize)]
struct Entry {
    name: String,
    #[serde(default)]
    installed_versions: Vec<String>,
    current_version: String,
    #[serde(default)]
    pinned: bool,
}

fn parse_outdated(stdout: &str) -> Result<Vec<UpdateCandidate>, UpdateError> {
    let outdated: Outdated =
        serde_json::from_str(stdout).map_err(|error| UpdateError::Unparsable {
            tool: TOOL,
            message: error.to_string(),
        })?;
    let formulae = outdated
        .formulae
        .into_iter()
        .map(|entry| (PackageKind::Formula, entry));
    let casks = outdated
        .casks
        .into_iter()
        .map(|entry| (PackageKind::Cask, entry));
    formulae
        .chain(casks)
        .map(|(kind, entry)| {
            let name =
                PackageName::try_from(entry.name).map_err(|error| UpdateError::Unparsable {
                    tool: TOOL,
                    message: error.to_string(),
                })?;
            Ok(UpdateCandidate {
                source: SourceId::Homebrew,
                kind,
                name,
                // Several kegs can be installed; the newest is what gets replaced.
                current: Version::new(entry.installed_versions.last().cloned().unwrap_or_default()),
                latest: Version::new(entry.current_version),
                pinned: entry.pinned,
            })
        })
        .collect()
}

/// Casks that need administrator rights fail with closed stdin like this.
pub(super) fn needs_interaction(output: &str) -> bool {
    let lower = output.to_lowercase();
    [
        "a terminal is required",
        "no tty present",
        "a password is required",
        "sudo: ",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
}

fn last_line(text: &str) -> String {
    text.lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or_default()
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use hud_application::ports::updates::{DownloadProgress, InstallPhase};
    use hud_domain::update::{
        AutoInstallPolicy, InstallDecision, InstallRequest, install_decision,
    };

    use super::*;
    use crate::updates::fake_runner::{FakeRunner, ProcessErrorKind};

    const OUTDATED_JSON: &str = r#"{
  "formulae": [
    {"name": "wget", "installed_versions": ["1.21.3", "1.21.4"], "current_version": "1.24.5", "pinned": false, "pinned_version": null},
    {"name": "node@20", "installed_versions": ["20.11.0"], "current_version": "20.18.1", "pinned": true, "pinned_version": "20.11.0"}
  ],
  "casks": [
    {"name": "firefox", "installed_versions": ["118.0"], "current_version": "119.0", "pinned": false, "pinned_version": null}
  ]
}"#;

    fn permit_for(candidate: UpdateCandidate) -> InstallPermit {
        match install_decision(
            InstallTarget::Package(candidate),
            InstallRequest::Manual { confirmed: true },
            AutoInstallPolicy::default(),
            false,
        ) {
            InstallDecision::Allowed(permit) => permit,
            InstallDecision::Denied(reason) => panic!("BUG: denied {reason:?}"),
        }
    }

    fn cask(name: &str) -> UpdateCandidate {
        UpdateCandidate {
            source: SourceId::Homebrew,
            kind: PackageKind::Cask,
            name: PackageName::try_from(name.to_owned()).expect("BUG"),
            current: Version::new("118.0"),
            latest: Version::new("119.0"),
            pinned: false,
        }
    }

    #[test]
    fn parses_formulae_and_casks_from_the_v2_json() {
        let candidates = parse_outdated(OUTDATED_JSON).expect("BUG");
        assert_eq!(candidates.len(), 3);
        assert_eq!(candidates[0].kind, PackageKind::Formula);
        assert_eq!(candidates[0].current.as_str(), "1.21.4");
        assert_eq!(candidates[0].latest.as_str(), "1.24.5");
        assert!(candidates[1].pinned);
        assert_eq!(candidates[2].kind, PackageKind::Cask);
    }

    #[test]
    fn empty_lists_mean_no_updates() {
        assert_eq!(
            parse_outdated("{\"formulae\": [], \"casks\": []}").expect("BUG"),
            Vec::new()
        );
    }

    #[tokio::test]
    async fn check_updates_the_index_then_lists_outdated_packages() {
        let runner = FakeRunner::default().answer(&["update"], 0, "", "").answer(
            &["outdated"],
            0,
            OUTDATED_JSON,
            "",
        );
        let brew = Brew::new(runner, "brew");
        let check = brew.check().await.expect("BUG");
        assert_eq!(check.candidates.len(), 3);
        assert!(check.updates_known);
        assert_eq!(
            brew.runner.args_of_calls(),
            vec![vec!["update", "--quiet"], vec!["outdated", "--json=v2"]]
        );
    }

    #[tokio::test]
    async fn failed_index_update_still_lists_known_updates() {
        let runner = FakeRunner::default()
            .answer(&["update"], 1, "", "Error: Failed to download")
            .answer(&["outdated"], 0, OUTDATED_JSON, "");
        assert_eq!(
            Brew::new(runner, "brew")
                .check()
                .await
                .expect("BUG")
                .candidates
                .len(),
            3
        );
    }

    #[tokio::test]
    async fn slow_outdated_is_reported_as_timed_out() {
        let runner = FakeRunner::default()
            .answer(&["update"], 0, "", "")
            .fail(&["outdated"], ProcessErrorKind::TimedOut);
        assert_eq!(
            Brew::new(runner, "brew").check().await,
            Err(UpdateError::TimedOut("brew"))
        );
    }

    #[tokio::test]
    async fn missing_brew_is_reported_as_missing() {
        let runner = FakeRunner::default().fail(&["--version"], ProcessErrorKind::NotFound);
        assert_eq!(
            Brew::new(runner, "brew").availability().await,
            Availability::Missing
        );
    }

    #[tokio::test]
    async fn availability_reports_the_version() {
        let runner = FakeRunner::default().answer(&["--version"], 0, "Homebrew 7.0.9\n", "");
        assert_eq!(
            Brew::new(runner, "brew").availability().await,
            Availability::Available("7.0.9".into())
        );
    }

    #[tokio::test]
    async fn successful_upgrade_reports_the_end_of_the_output() {
        let stdout = "==> Upgrading wget\n==> Pouring wget--1.24.5.arm64_sequoia.bottle.tar.gz\n🍺  /opt/homebrew/Cellar/wget/1.24.5: 92 files, 4.6MB\n";
        let runner = FakeRunner::default().answer(&["upgrade"], 0, stdout, "");
        let outcome = Brew::new(runner, "brew")
            .install(permit_for(formula("wget")))
            .await;
        let Ok(InstallOutcome::Installed { output }) = outcome else {
            panic!("expected an installation, got {outcome:?}")
        };
        assert!(output.ends_with("92 files, 4.6MB"), "{output}");
    }

    #[tokio::test]
    async fn cask_upgrade_uses_the_cask_flag_and_noninteractive_env() {
        let runner = FakeRunner::default().answer(&["upgrade"], 0, "", "");
        let brew = Brew::new(runner, "brew");
        assert_eq!(
            brew.install(permit_for(cask("firefox"))).await,
            Ok(InstallOutcome::Installed {
                output: String::new()
            })
        );
        let calls = brew.runner.calls.lock().expect("BUG").clone();
        assert_eq!(calls[0].args, vec!["upgrade", "--cask", "firefox"]);
        assert!(
            calls[0]
                .env
                .contains(&("NONINTERACTIVE".to_owned(), "1".to_owned()))
        );
    }

    #[tokio::test]
    async fn password_prompt_is_reported_as_needs_interaction() {
        let runner = FakeRunner::default().answer(
            &["upgrade"],
            1,
            "",
            "sudo: a terminal is required to read the password\n",
        );
        let outcome = Brew::new(runner, "brew")
            .install(permit_for(cask("docker")))
            .await;
        assert_eq!(outcome, Ok(InstallOutcome::NeedsInteraction));
    }

    #[tokio::test]
    async fn other_failures_carry_the_last_error_line() {
        let runner = FakeRunner::default().answer(
            &["upgrade"],
            1,
            "",
            "==> Downloading\nError: checksum mismatch\n",
        );
        let outcome = Brew::new(runner, "brew")
            .install(permit_for(cask("x")))
            .await;
        assert_eq!(
            outcome,
            Err(UpdateError::Failed {
                tool: "brew",
                message: "Error: checksum mismatch".into()
            })
        );
    }

    fn formula(name: &str) -> UpdateCandidate {
        UpdateCandidate {
            kind: PackageKind::Formula,
            ..cask(name)
        }
    }

    async fn upgrade_all(
        runner: FakeRunner,
        packages: Vec<UpdateCandidate>,
    ) -> (
        Vec<Result<InstallOutcome, UpdateError>>,
        Vec<InstallStep>,
        Vec<Vec<String>>,
    ) {
        let brew = Brew::new(runner, "brew");
        let (sender, mut receiver) = mpsc::channel(64);
        let permits = packages.into_iter().map(permit_for).collect();
        let results = brew
            .install_together(permits, sender, CancellationToken::new())
            .await;
        let mut steps = Vec::new();
        while let Some(step) = receiver.recv().await {
            steps.push(step);
        }
        (results, steps, brew.runner.args_of_calls())
    }

    #[tokio::test]
    async fn every_download_ends_before_the_first_installation() {
        let runner = FakeRunner::default()
            .answer(&["fetch"], 0, "✔︎ Cask firefox (119.0)\n", "")
            .answer(
                &["upgrade", "--cask"],
                0,
                "✔︎ Cask firefox (119.0)\n==> Upgrading firefox\n🍺  firefox was successfully upgraded.\n",
                "",
            )
            .answer(
                &["upgrade"],
                0,
                "✔︎ Bottle wget (1.25)\n==> Upgrading wget\n🍺  /opt/homebrew/Cellar/wget/1.25: 92 files, 4.6MB\n",
                "",
            );
        let (results, steps, calls) =
            upgrade_all(runner, vec![cask("firefox"), formula("wget")]).await;
        assert_eq!(
            calls,
            vec![
                vec!["fetch", "--cask", "firefox"],
                vec!["upgrade", "wget"],
                vec!["upgrade", "--cask", "firefox"],
            ]
        );
        assert!(results.iter().all(Result::is_ok), "{results:?}");
        let phases: Vec<_> = steps
            .iter()
            .map(|step| (step.index, std::mem::discriminant(&step.phase)))
            .collect();
        let downloaded = std::mem::discriminant(&InstallPhase::Downloaded);
        let installing = std::mem::discriminant(&InstallPhase::Installing);
        assert_eq!(
            phases[..3],
            [(0, downloaded), (1, downloaded), (1, installing)]
        );
    }

    /// A stand-in for brew that, like the real one, only draws progress when
    /// its output is a terminal, run through the real process runner.
    #[tokio::test]
    async fn progress_drawn_on_a_terminal_arrives_as_steps() {
        let dir = tempfile::tempdir().expect("BUG");
        let brew = script(
            dir.path(),
            r#"test -t 1 || { echo "no terminal"; exit 1; }
printf '\033[?25l\033[?2026h\r⠋ Bottle wget (1.25)  ##    Downloading   1.0MB/  4.0MB\033[K\033[0G\033[?2026l'
printf '\033[?2026h\r⠙ Bottle wget (1.25)  ####  Downloading   2.0MB/  4.0MB\033[K\033[0G\033[?2026l'
printf '\r✔︎ Bottle wget (1.25)        Downloaded    4.0MB/  4.0MB\033[K\n\033[?25h'
echo '==> Upgrading wget'
echo "🍺  /opt/homebrew/Cellar/wget/1.25: 92 files, 4.6MB, $COLUMNS columns"
"#,
        );
        let (sender, mut receiver) = mpsc::channel(64);
        let results = brew
            .install_together(
                vec![permit_for(formula("wget"))],
                sender,
                CancellationToken::new(),
            )
            .await;
        assert!(results[0].is_ok(), "{results:?}");
        let mut phases = Vec::new();
        while let Some(step) = receiver.recv().await {
            phases.push(step.phase);
        }
        let downloading = |fetched| {
            InstallPhase::Downloading(DownloadProgress {
                fetched,
                total: Some(4_000_000),
            })
        };
        assert_eq!(
            phases,
            vec![
                downloading(1_000_000),
                downloading(2_000_000),
                InstallPhase::Downloaded,
                InstallPhase::Installing,
                InstallPhase::Finished(Ok(InstallOutcome::Installed {
                    output: "🍺  /opt/homebrew/Cellar/wget/1.25: 92 files, 4.6MB, 200 columns"
                        .into()
                })),
            ]
        );
    }

    #[tokio::test]
    async fn packages_of_one_kind_share_a_single_run() {
        let runner = FakeRunner::default().answer(&["upgrade"], 0, "", "");
        let (results, _, calls) = upgrade_all(runner, vec![formula("wget"), formula("jq")]).await;
        assert_eq!(calls, vec![vec!["upgrade", "wget", "jq"]]);
        assert_eq!(results.len(), 2);
        assert!(results.iter().all(Result::is_ok));
    }

    #[tokio::test]
    async fn after_a_failed_run_only_the_packages_left_behind_have_failed() {
        let left = r#"{"formulae": [], "casks": [
            {"name": "docker-desktop", "installed_versions": ["1"], "current_version": "2"},
            {"name": "firefox", "installed_versions": ["1"], "current_version": "2"}
        ]}"#;
        let runner = FakeRunner::default()
            .answer(
                &["upgrade"],
                1,
                "==> Upgrading docker-desktop\n\
                 sudo: a password is required\n\
                 Error: docker-desktop: Failure while executing; `/usr/bin/sudo` exited with 1.\n\
                 ==> Upgrading firefox\n\
                 Error: firefox: It seems there is already an App.\n\
                 ==> Upgrading zed\n\
                 🍺  zed was successfully upgraded.\n",
                "",
            )
            .answer(&["outdated"], 0, left, "");
        let packages = ["docker-desktop", "firefox", "zed"].map(cask).to_vec();
        let (results, _, _) = upgrade_all(runner, packages).await;
        assert_eq!(results[0], Ok(InstallOutcome::NeedsInteraction));
        assert_eq!(
            results[1],
            Err(UpdateError::Failed {
                tool: "brew",
                message: "Error: firefox: It seems there is already an App.".into()
            })
        );
        assert!(matches!(results[2], Ok(InstallOutcome::Installed { .. })));
    }

    #[tokio::test]
    async fn packages_brew_never_got_to_are_tried_on_their_own() {
        let left = r#"{"formulae": [
            {"name": "wget", "installed_versions": ["1"], "current_version": "2"},
            {"name": "jq", "installed_versions": ["1"], "current_version": "2"}
        ]}"#;
        let runner = FakeRunner::default()
            .answer(&["upgrade", "wget", "jq"], 1, "", "Error: bad manifest\n")
            .answer(&["outdated"], 0, left, "")
            .answer(&["upgrade", "jq"], 0, "", "")
            .answer(&["upgrade", "wget"], 1, "", "Error: bad manifest\n");
        let (results, _, calls) = upgrade_all(runner, vec![formula("wget"), formula("jq")]).await;
        assert_eq!(calls.len(), 4, "{calls:?}");
        assert_eq!(results[0], Err(failed("Error: bad manifest".into())));
        assert!(results[1].is_ok());
    }

    #[tokio::test]
    async fn quitting_starts_no_further_run() {
        let runner = FakeRunner::default()
            .answer(&["fetch"], 0, "", "")
            .fail(&["upgrade"], ProcessErrorKind::Cancelled);
        let (results, _, calls) = upgrade_all(runner, vec![formula("wget"), cask("firefox")]).await;
        assert_eq!(calls.len(), 2, "no cask run after the cancel: {calls:?}");
        assert_eq!(results, vec![Err(UpdateError::Cancelled("brew")); 2]);
    }

    #[tokio::test]
    async fn waiting_for_the_end_finishes_the_current_run_only() {
        let runner =
            FakeRunner::default()
                .answer(&["fetch"], 0, "", "")
                .answer(&["upgrade"], 0, "", "");
        let brew = Brew::new(runner, "brew");
        let stop = CancellationToken::new();
        stop.cancel();
        let (sender, _receiver) = mpsc::channel(64);
        let permits = vec![permit_for(formula("wget")), permit_for(cask("firefox"))];
        let results = brew.install_together(permits, sender, stop).await;
        assert!(results[0].is_ok());
        assert_eq!(results[1], Err(UpdateError::Cancelled("brew")));
    }

    fn script(dir: &std::path::Path, body: &str) -> Brew<crate::process::TokioProcessRunner> {
        let program = dir.join("brew");
        std::fs::write(&program, format!("#!/bin/sh\n{body}")).expect("BUG");
        std::fs::set_permissions(
            &program,
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .expect("BUG");
        let runner =
            crate::process::TokioProcessRunner::new(std::env::var_os("PATH").unwrap_or_default());
        Brew::new(runner, program.display().to_string())
    }

    #[tokio::test]
    async fn a_hanging_package_does_not_take_the_others_with_it() {
        let dir = tempfile::tempdir().expect("BUG");
        let mut brew = script(
            dir.path(),
            r#"case "$*" in
"upgrade wget jq") echo '==> Upgrading wget'; sleep 30 ;;
outdated*) echo '{"formulae": [
    {"name": "wget", "installed_versions": ["1"], "current_version": "2"},
    {"name": "jq", "installed_versions": ["1"], "current_version": "2"}]}' ;;
"upgrade jq") echo '==> Upgrading jq' ;;
esac
"#,
        );
        brew.patience = Duration::from_secs(1);
        let (sender, _receiver) = mpsc::channel(64);
        let permits = vec![permit_for(formula("wget")), permit_for(formula("jq"))];
        let results = brew
            .install_together(permits, sender, CancellationToken::new())
            .await;
        assert_eq!(results[0], Err(UpdateError::TimedOut("brew")));
        assert!(results[1].is_ok(), "{results:?}");
    }

    #[tokio::test]
    async fn an_upgrade_never_waits_for_an_answer() {
        let runner = FakeRunner::default().answer(&["upgrade"], 0, "", "");
        let brew = Brew::new(runner, "brew");
        let _ = brew.install(permit_for(formula("wget"))).await;
        let calls = brew.runner.calls.lock().expect("BUG").clone();
        let names: Vec<_> = calls[0].env.iter().map(|(name, _)| name.as_str()).collect();
        assert!(names.contains(&"HOMEBREW_NO_ASK"));
        assert_eq!(
            names.contains(&"SUDO_ASKPASS"),
            std::env::var_os("SUDO_ASKPASS").is_none()
        );
    }

    #[tokio::test]
    async fn skills_permit_is_rejected() {
        let permit = match install_decision(
            InstallTarget::AllSkills,
            InstallRequest::Manual { confirmed: true },
            AutoInstallPolicy::default(),
            false,
        ) {
            InstallDecision::Allowed(permit) => permit,
            InstallDecision::Denied(_) => panic!("BUG"),
        };
        let outcome = Brew::new(FakeRunner::default(), "brew")
            .install(permit)
            .await;
        assert_eq!(outcome, Err(UpdateError::WrongTarget("brew")));
    }
}
