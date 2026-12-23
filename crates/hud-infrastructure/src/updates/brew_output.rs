//! Reads what `brew upgrade` draws on a terminal: progress of each download
//! and where the installation of each package starts and ends.
//!
//! Homebrew shows download progress only on a terminal and has no
//! machine-readable form of it. Everything here is therefore a best effort
//! for the display: a line that is not understood is ignored.

use hud_application::ports::updates::{
    DownloadProgress, InstallOutcome, InstallPhase, UpdateError,
};
use hud_domain::update::{PackageKind, UpdateCandidate};

/// A package whose progress is followed.
#[derive(Debug)]
struct Package {
    /// As `brew outdated` names it, with the tap if it is not a core package.
    name: String,
    kind: PackageKind,
    phase: Option<InstallPhase>,
    /// What brew printed while it installed this package.
    lines: Vec<String>,
    error: Option<String>,
}

impl Package {
    /// Downloads leave the tap out.
    fn short_name(&self) -> &str {
        without_tap(&self.name)
    }

    /// `brew outdated` lists casks without their tap, other places name it.
    fn is_called(&self, name: &str) -> bool {
        self.name == name || (self.kind == PackageKind::Cask && self.name == without_tap(name))
    }

    /// Whether `line` is brew's last word on this package. Dependencies end
    /// with the same kind of line, but with their own name.
    fn is_summary(&self, line: &str) -> bool {
        let name = self.short_name();
        if self.kind == PackageKind::Cask {
            // Homebrew 7.0 ends the sentence with "!", its main branch with ".".
            line.trim_end_matches(['.', '!'])
                .strip_suffix(" was successfully upgraded")
                .and_then(|rest| rest.split_whitespace().last())
                .is_some_and(|upgraded| self.is_called(upgraded))
        } else {
            line.contains(&format!("/Cellar/{name}/")) && line.contains(" file")
        }
    }
}

fn without_tap(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

/// Follows the output of one or more `brew` runs over the same packages.
#[derive(Debug)]
pub(super) struct BrewOutput {
    packages: Vec<Package>,
    /// Kind of package the current run handles.
    kind: PackageKind,
    /// Package that is being installed.
    current: Option<usize>,
    /// Start of a line that is still being written.
    pending: Vec<u8>,
    last_line: String,
    last_error: Option<String>,
    asked_for_password: bool,
    /// Lines read, redrawn progress not counted.
    lines_read: usize,
}

/// A step of the package at an index.
pub(super) type Step = (usize, InstallPhase);

impl BrewOutput {
    pub(super) fn new(candidates: &[&UpdateCandidate]) -> Self {
        Self {
            packages: candidates
                .iter()
                .map(|candidate| Package {
                    name: candidate.name.to_string(),
                    kind: candidate.kind,
                    phase: None,
                    lines: Vec::new(),
                    error: None,
                })
                .collect(),
            kind: PackageKind::Formula,
            current: None,
            pending: Vec::new(),
            last_line: String::new(),
            last_error: None,
            asked_for_password: false,
            lines_read: 0,
        }
    }

    /// The next output comes from a run over `packages`, all of one `kind`.
    pub(super) fn begin_run(&mut self, kind: PackageKind, packages: &[usize]) {
        for &index in packages {
            // What an earlier run said about them no longer counts.
            self.packages[index].lines.clear();
            self.packages[index].error = None;
        }
        self.kind = kind;
        self.current = None;
        self.pending.clear();
        self.last_line.clear();
        self.last_error = None;
        self.asked_for_password = false;
    }

    /// Takes the next piece of output and returns the steps it contains.
    pub(super) fn feed(&mut self, chunk: &[u8]) -> Vec<Step> {
        let mut steps = Vec::new();
        for &byte in chunk {
            // Progress is redrawn in place, so a line also ends with `\r`.
            if matches!(byte, b'\n' | b'\r') {
                let line = std::mem::take(&mut self.pending);
                steps.extend(self.read_line(&line));
            } else {
                self.pending.push(byte);
            }
        }
        steps
    }

    /// The run is over: reads a last line without a line break.
    pub(super) fn end_run(&mut self) -> Vec<Step> {
        self.feed(b"\n")
    }

    /// Grows as long as brew gets on; redrawing a bar is no progress.
    pub(super) fn lines_read(&self) -> usize {
        self.lines_read
    }

    /// Whether brew began to install the package at `index`.
    pub(super) fn was_begun(&self, index: usize) -> bool {
        self.packages[index]
            .phase
            .as_ref()
            .is_some_and(|phase| rank(phase) >= rank(&InstallPhase::Installing))
    }

    /// Whether the package at `index` is the one being installed.
    pub(super) fn is_current(&self, index: usize) -> bool {
        self.current == Some(index)
    }

    /// Installed, with the end of the output for the log.
    pub(super) fn installed(&self, index: usize) -> InstallOutcome {
        InstallOutcome::Installed {
            output: super::end_of(&self.packages[index].lines.join("\n")),
        }
    }

    /// How the package at `index` failed, as far as brew named it.
    pub(super) fn failure(&self, index: usize) -> Option<Result<InstallOutcome, UpdateError>> {
        let package = &self.packages[index];
        let message = package.error.clone()?;
        let password = package
            .lines
            .iter()
            .any(|line| super::brew::needs_interaction(line));
        Some(if password {
            Ok(InstallOutcome::NeedsInteraction)
        } else {
            Err(super::brew::failed(message))
        })
    }

    /// Best explanation of a failed run that names no package.
    pub(super) fn run_failure(&self) -> Result<InstallOutcome, UpdateError> {
        if self.asked_for_password {
            Ok(InstallOutcome::NeedsInteraction)
        } else {
            Err(super::brew::failed(self.run_error().to_owned()))
        }
    }

    /// The last error, or the last line if brew called nothing an error.
    pub(super) fn run_error(&self) -> &str {
        self.last_error.as_deref().unwrap_or(&self.last_line)
    }

    fn read_line(&mut self, raw: &[u8]) -> Vec<Step> {
        let text = strip_control(&String::from_utf8_lossy(raw));
        let line = text.trim();
        if line.is_empty() {
            return Vec::new();
        }
        if let Some(download) = parse_download(line) {
            return self.on_download(&download).into_iter().collect();
        }
        // Lines end up in the log and in the action log.
        let line = &super::mask_credentials(line);
        self.lines_read += 1;
        line.clone_into(&mut self.last_line);
        self.asked_for_password |= super::brew::needs_interaction(line);
        if let Some(name) = upgraded_package(line) {
            return self.on_next_package(name);
        }
        if is_error(line) {
            self.on_error(line);
        }
        if let Some(index) = self.current {
            self.packages[index].lines.push(line.clone());
        }
        self.on_summary(line).into_iter().collect()
    }

    /// brew moved on: a package with an error has failed for good.
    fn on_next_package(&mut self, name: &str) -> Vec<Step> {
        let next = self.position(self.kind, |package| package.is_called(name));
        let before = std::mem::replace(&mut self.current, next);
        let ended = before.and_then(|index| {
            let failure = self.failure(index)?;
            self.advance(index, InstallPhase::Finished(failure))
        });
        let begun = next.and_then(|index| self.advance(index, InstallPhase::Installing));
        ended.into_iter().chain(begun).collect()
    }

    /// The summary can also name a package that was installed early, as a
    /// dependency of the current one.
    fn on_summary(&mut self, line: &str) -> Option<Step> {
        let index = self.position(self.kind, |package| package.is_summary(line))?;
        let package = &mut self.packages[index];
        if package.error.is_some() {
            return None;
        }
        if self.current == Some(index) {
            self.current = None;
        } else {
            package.lines = vec![line.to_owned()];
        }
        let outcome = self.installed(index);
        self.advance(index, InstallPhase::Finished(Ok(outcome)))
    }

    /// `Error: <name>: <reason>` belongs to that package, any other error to
    /// the one that is being installed.
    fn on_error(&mut self, line: &str) {
        self.last_error = Some(line.to_owned());
        let named = line
            .strip_prefix("Error: ")
            .and_then(|rest| rest.split_once(": "))
            .and_then(|(name, _)| self.position(self.kind, |package| package.is_called(name)));
        if let Some(index) = named.or(self.current) {
            self.packages[index].error = Some(line.to_owned());
        }
    }

    fn on_download(&mut self, download: &Download<'_>) -> Option<Step> {
        let index = self.position(download.kind, |package| {
            package.short_name() == download.name
        })?;
        self.advance(index, download.phase.clone()?)
    }

    fn position(&self, kind: PackageKind, matches: impl Fn(&Package) -> bool) -> Option<usize> {
        self.packages
            .iter()
            .position(|package| package.kind == kind && matches(package))
    }

    /// Records a phase; `None` if the package is already further or the
    /// change is too small to show.
    fn advance(&mut self, index: usize, phase: InstallPhase) -> Option<Step> {
        let package = &mut self.packages[index];
        let news = match (&package.phase, &phase) {
            (Some(InstallPhase::Downloading(old)), InstallPhase::Downloading(new)) => {
                is_visible_change(*old, *new)
            }
            (Some(old), new) => rank(new) > rank(old),
            (None, _) => true,
        };
        news.then(|| {
            package.phase = Some(phase.clone());
            (index, phase)
        })
    }
}

fn rank(phase: &InstallPhase) -> u8 {
    match phase {
        InstallPhase::Downloading(_) => 0,
        InstallPhase::Downloaded => 1,
        InstallPhase::Installing => 2,
        InstallPhase::Finished(_) => 3,
    }
}

/// brew redraws 20 times a second; only a new percent, or a new megabyte
/// while the size is unknown, is worth an event.
fn is_visible_change(old: DownloadProgress, new: DownloadProgress) -> bool {
    const MEGABYTE: u64 = 1_000_000;
    old.percent() != new.percent()
        || (new.total.is_none() && old.fetched / MEGABYTE != new.fetched / MEGABYTE)
}

/// Errors, and the warnings after which brew fails although it goes on and
/// prints the summary, e.g. `The post-install step did not complete successfully`.
fn is_error(line: &str) -> bool {
    line.starts_with("Error: ")
        || (line.starts_with("Warning: ") && line.contains(" did not complete successfully"))
}

/// Name in `==> Upgrading <name>`. The headings of dependencies,
/// `==> Upgrading <name> dependency: …`, belong to the package before them.
fn upgraded_package(line: &str) -> Option<&str> {
    line.strip_prefix("==> Upgrading ")
        .filter(|rest| !rest.contains(" dependency: "))
        .and_then(|rest| rest.split_whitespace().next())
}

#[derive(Debug, PartialEq, Eq)]
struct Download<'a> {
    kind: PackageKind,
    name: &'a str,
    /// `None` for a failed download; the run retries or reports it.
    phase: Option<InstallPhase>,
}

/// `⠋ Bottle wget (1.24.5) ####   Downloading  12.3MB/ 45.0MB`, or
/// `✔︎ Cask firefox (132.0)` without sizes.
fn parse_download(line: &str) -> Option<Download<'_>> {
    let mut words = line.split_whitespace();
    let status = words.next()?.chars().next()?;
    let kind = match words.next()? {
        "Bottle" | "Formula" => PackageKind::Formula,
        "Cask" => PackageKind::Cask,
        _ => return None,
    };
    let name = words.next()?;
    // Also tells `Bottle wget (1.24)` from `Bottle Manifest wget (1.24)`.
    if !words.next()?.starts_with('(') {
        return None;
    }
    let phase = match status {
        '✔' => Some(InstallPhase::Downloaded),
        '✘' => None,
        // The frames of brew's spinner are braille patterns.
        '\u{2800}'..='\u{28ff}' => Some(running_phase(words)),
        _ => return None,
    };
    Some(Download { kind, name, phase })
}

fn running_phase<'a>(words: impl Iterator<Item = &'a str>) -> InstallPhase {
    let mut words = words.skip_while(|word| word.chars().all(|c| c == '#'));
    match words.next() {
        Some("Downloading") => InstallPhase::Downloading(parse_sizes(&words.collect::<String>())),
        // Checking and unpacking follow the download.
        Some("Downloaded" | "Verifying" | "Verified" | "Extracting") => InstallPhase::Downloaded,
        _ => InstallPhase::Downloading(DownloadProgress::default()),
    }
}

/// `12.3MB/45.0MB`, or `12.3MB/-------` while the total is unknown.
fn parse_sizes(sizes: &str) -> DownloadProgress {
    let (fetched, total) = sizes.split_once('/').unwrap_or((sizes, ""));
    DownloadProgress {
        fetched: parse_size(fetched).unwrap_or(0),
        total: parse_size(total),
    }
}

/// Bytes in `45.0MB`; brew prints one decimal and counts in thousands.
fn parse_size(size: &str) -> Option<u64> {
    let digits = size.find(|c: char| c.is_ascii_alphabetic())?;
    let (number, unit) = size.split_at(digits);
    let bytes: u64 = match unit {
        "B" => 1,
        "KB" => 1_000,
        "MB" => 1_000_000,
        "GB" => 1_000_000_000,
        _ => return None,
    };
    let (whole, tenth) = number.split_once('.').unwrap_or((number, "0"));
    let whole: u64 = whole.parse().ok()?;
    let tenth: u64 = tenth.parse().ok().filter(|tenth| *tenth < 10)?;
    whole.checked_mul(bytes)?.checked_add(tenth * bytes / 10)
}

/// Text without terminal control sequences (`ESC [ … letter`).
fn strip_control(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            plain.push(c);
        } else if chars.next() == Some('[') {
            // Parameters end with the first letter or symbol from `@` on.
            chars.by_ref().find(|c| ('@'..='~').contains(c));
        }
    }
    plain
}

#[cfg(test)]
mod tests {
    use hud_domain::update::{PackageName, SourceId, Version};
    use proptest::prelude::*;

    use super::*;

    fn candidate(kind: PackageKind, name: &str) -> UpdateCandidate {
        UpdateCandidate {
            source: SourceId::Homebrew,
            kind,
            name: PackageName::try_from(name.to_owned()).expect("BUG"),
            current: Version::new("1.0"),
            latest: Version::new("1.1"),
            pinned: false,
        }
    }

    /// Follows wget, hud from a tap and the cask firefox.
    fn output() -> BrewOutput {
        let candidates = [
            candidate(PackageKind::Formula, "wget"),
            candidate(PackageKind::Formula, "nimble-123/tap/hud"),
            candidate(PackageKind::Cask, "firefox"),
        ];
        BrewOutput::new(&candidates.iter().collect::<Vec<_>>())
    }

    fn downloading(fetched: u64, total: Option<u64>) -> InstallPhase {
        InstallPhase::Downloading(DownloadProgress { fetched, total })
    }

    #[test]
    fn redrawn_frames_become_progress_per_package() {
        let mut brew = output();
        let frame = "\u{1b}[?2026h\r⠋ Bottle wget (1.1)     ####      Downloading  12.3MB/ 45.0MB\u{1b}[K\n\r⠋ Bottle hud (1.1)      Downloading 900.0KB/-------\u{1b}[K\u{1b}[1F\u{1b}[?2026l";
        let next = "\u{1b}[?2026h\r⠙ Bottle wget (1.1)     #####     Downloading  24.0MB/ 45.0MB\u{1b}[K\n\r⠙ Bottle hud (1.1)      Downloading 950.0KB/-------\u{1b}[K\u{1b}[1F";
        let mut steps = brew.feed(frame.as_bytes());
        steps.extend(brew.feed(next.as_bytes()));
        steps.extend(brew.end_run());
        assert_eq!(
            steps,
            vec![
                (0, downloading(12_300_000, Some(45_000_000))),
                (1, downloading(900_000, None)),
                (0, downloading(24_000_000, Some(45_000_000))),
            ],
            "50 KB more of an unknown size are not worth a step"
        );
    }

    #[test]
    fn output_can_be_cut_anywhere() {
        let text = "✔︎ Bottle wget (1.1)   Downloaded  45.0MB/ 45.0MB\r\n".as_bytes();
        for cut in 0..text.len() {
            let mut brew = output();
            let mut steps = brew.feed(&text[..cut]);
            steps.extend(brew.feed(&text[cut..]));
            assert_eq!(steps, vec![(0, InstallPhase::Downloaded)], "cut at {cut}");
        }
    }

    #[test]
    fn manifests_dependencies_and_other_kinds_are_not_the_package() {
        let mut brew = output();
        for line in [
            "✔︎ Bottle Manifest wget (1.1)\n",
            "✔︎ Bottle openssl@3 (3.5)\n",
            "✔︎ Cask wget (1.1)\n",
            "✘ Bottle wget (1.1)\n",
        ] {
            assert_eq!(brew.feed(line.as_bytes()), Vec::new(), "{line}");
        }
    }

    #[test]
    fn unpacking_counts_as_downloaded() {
        let line = "⠋ Bottle wget (1.1)   Extracting  45.0MB/ 45.0MB";
        assert_eq!(
            parse_download(line).and_then(|download| download.phase),
            Some(InstallPhase::Downloaded)
        );
    }

    #[test]
    fn a_package_is_installed_at_its_own_summary_not_at_that_of_a_dependency() {
        let mut brew = output();
        let steps = brew.feed(
            "==> Upgrading 2 outdated packages:\n\
             ==> Upgrading wget\n  1.0 -> 1.1 \n\
             ==> Upgrading wget dependency: openssl@3\n\
             🍺  /opt/homebrew/Cellar/openssl@3/3.5: 7,000 files, 30MB\n\
             ==> Pouring wget--1.1.arm64_tahoe.bottle.tar.gz\n"
                .as_bytes(),
        );
        assert_eq!(steps, vec![(0, InstallPhase::Installing)]);
        let steps = brew.feed(
            "🍺  /opt/homebrew/Cellar/wget/1.1: 92 files, 4.6MB\n\
             ==> Upgrading nimble-123/tap/hud\n"
                .as_bytes(),
        );
        let [
            (0, InstallPhase::Finished(Ok(InstallOutcome::Installed { output }))),
            (1, InstallPhase::Installing),
        ] = &steps[..]
        else {
            panic!("unexpected steps {steps:?}")
        };
        assert!(output.ends_with("wget/1.1: 92 files, 4.6MB"), "{output}");
    }

    #[test]
    fn a_package_with_an_error_is_not_reported_as_installed() {
        let mut brew = output();
        let steps = brew.feed(
            "==> Upgrading wget\n\
             Error: Homebrew could not link wget into /opt/homebrew.\n\
             🍺  /opt/homebrew/Cellar/wget/1.1: 92 files, 4.6MB\n"
                .as_bytes(),
        );
        assert_eq!(steps, vec![(0, InstallPhase::Installing)]);
        assert!(matches!(brew.failure(0), Some(Err(_))));
        assert_eq!(brew.failure(1), None);
        let steps = brew.feed(b"==> Upgrading nimble-123/tap/hud\n");
        assert!(
            matches!(
                steps[..],
                [
                    (0, InstallPhase::Finished(Err(_))),
                    (1, InstallPhase::Installing)
                ]
            ),
            "the failure shows as soon as brew moves on: {steps:?}"
        );
    }

    #[test]
    fn a_failed_post_install_step_is_a_failure_despite_the_summary() {
        let mut brew = output();
        let steps = brew.feed(
            "==> Upgrading wget\n\
             Warning: The post-install step did not complete successfully\n\
             🍺  /opt/homebrew/Cellar/wget/1.1: 92 files, 4.6MB\n"
                .as_bytes(),
        );
        assert_eq!(steps, vec![(0, InstallPhase::Installing)]);
        assert!(matches!(brew.failure(0), Some(Err(_))));
    }

    #[test]
    fn a_package_installed_as_a_dependency_of_another_is_installed() {
        let mut brew = output();
        let steps = brew.feed(
            "==> Upgrading nimble-123/tap/hud\n\
             ==> Upgrading nimble-123/tap/hud dependency: wget\n\
             🍺  /opt/homebrew/Cellar/wget/1.1: 92 files, 4.6MB\n"
                .as_bytes(),
        );
        assert!(
            matches!(
                steps[..],
                [
                    (1, InstallPhase::Installing),
                    (0, InstallPhase::Finished(Ok(_)))
                ]
            ),
            "{steps:?}"
        );
        assert!(brew.is_current(1));
    }

    #[test]
    fn credentials_never_reach_an_error_message() {
        let mut brew = output();
        brew.feed(b"Error: Download failed: https://user:s3cret@host.example/x\n");
        assert!(!brew.run_error().contains("s3cret"));
    }

    #[test]
    fn a_named_error_belongs_to_that_package() {
        let mut brew = output();
        brew.begin_run(PackageKind::Cask, &[2]);
        brew.feed(b"Error: firefox: It seems there is already an App at '/Applications'.\n");
        assert!(brew.failure(2).is_some());
        assert_eq!(brew.failure(0), None);
        brew.begin_run(PackageKind::Cask, &[2]);
        assert_eq!(brew.failure(2), None, "a new run starts afresh");
    }

    #[test]
    fn a_cask_ends_with_its_success_line() {
        for end in [".", "!"] {
            let mut brew = output();
            brew.begin_run(PackageKind::Cask, &[2]);
            let steps = brew.feed(
                format!(
                    "==> Upgrading firefox\n  1.0 -> 1.1\n🍺  firefox was successfully upgraded{end}\n"
                )
                .as_bytes(),
            );
            assert!(
                matches!(
                    steps[..],
                    [
                        (2, InstallPhase::Installing),
                        (
                            2,
                            InstallPhase::Finished(Ok(InstallOutcome::Installed { .. }))
                        )
                    ]
                ),
                "{steps:?}"
            );
        }
    }

    #[test]
    fn a_later_run_does_not_move_a_package_back() {
        let mut brew = output();
        brew.begin_run(PackageKind::Cask, &[2]);
        brew.feed("✔︎ Cask firefox (1.1)\n".as_bytes());
        let again = "⠋ Cask firefox (1.1)   Downloading  1.0MB/ 9.0MB\n";
        assert_eq!(brew.feed(again.as_bytes()), Vec::new());
    }

    #[test]
    fn sizes_are_read_with_every_unit() {
        assert_eq!(parse_size("512.0B"), Some(512));
        assert_eq!(parse_size("1.5KB"), Some(1_500));
        assert_eq!(parse_size("2.1GB"), Some(2_100_000_000));
        assert_eq!(parse_size("-------"), None);
        assert_eq!(parse_size("1.55MB"), None);
    }

    proptest! {
        #[test]
        fn any_output_is_survived(chunks in prop::collection::vec(prop::collection::vec(any::<u8>(), 0..64), 0..16)) {
            let mut brew = output();
            for chunk in chunks {
                let _ = brew.feed(&chunk);
            }
            let _ = brew.end_run();
        }
    }
}
