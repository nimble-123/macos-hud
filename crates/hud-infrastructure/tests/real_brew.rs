//! "Update all" against the real Homebrew. It upgrades packages, so it only
//! runs in the workflow `real-homebrew.yml`, on a machine that is thrown away.
#![expect(
    clippy::expect_used,
    reason = "the test must fail loudly when brew does not answer"
)]

use std::time::{Duration, Instant};

use hud_application::ports::updates::{InstallOutcome, InstallPhase, InstallStep, UpdateSource};
use hud_domain::update::{
    AutoInstallPolicy, InstallDecision, InstallPermit, InstallRequest, InstallTarget, PackageKind,
    UpdateCandidate, install_decision,
};
use hud_infrastructure::process::TokioProcessRunner;
use hud_infrastructure::updates::brew::Brew;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

fn variable(name: &str) -> String {
    std::env::var(name).unwrap_or_default()
}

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

/// The prepared packages that are outdated. The runner's own outdated
/// packages are left alone.
async fn outdated(brew: &impl UpdateSource) -> Vec<UpdateCandidate> {
    let wanted = |kind, list: &str| -> Vec<(PackageKind, String)> {
        list.split_whitespace()
            .map(|name| (kind, name.to_owned()))
            .collect()
    };
    let mut prepared = wanted(PackageKind::Cask, &variable("CASKS"));
    prepared.extend(wanted(PackageKind::Formula, &variable("FORMULAE")));
    let check = brew.check().await.expect("brew must list its updates");
    prepared
        .iter()
        .filter_map(|(kind, name)| {
            check
                .candidates
                .iter()
                .find(|found| found.kind == *kind && found.name.as_str() == name)
                .cloned()
        })
        .collect()
}

async fn timeline(mut steps: mpsc::Receiver<InstallStep>, names: Vec<String>) -> Vec<InstallStep> {
    let started = Instant::now();
    let mut seen = Vec::new();
    while let Some(step) = steps.recv().await {
        let at = started.elapsed().as_secs_f32();
        println!("{at:7.2}s  {:<24} {:?}", names[step.index], step.phase);
        seen.push(step);
    }
    seen
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "upgrades real packages; started through the workflow real-homebrew.yml"]
async fn update_all_downloads_everything_before_it_installs() {
    assert!(
        variable("GITHUB_ACTIONS") == "true"
            && variable("GITHUB_EVENT_NAME") == "workflow_dispatch",
        "this test upgrades real packages and only runs in the workflow real-homebrew.yml"
    );
    let path = std::env::var_os("PATH").expect("BUG: no PATH");
    let brew = Brew::new(TokioProcessRunner::new(path), "brew");
    let packages = outdated(&brew).await;
    let prepared = variable("CASKS").split_whitespace().count()
        + variable("FORMULAE").split_whitespace().count();
    assert!(prepared > 1, "no packages were prepared");
    assert_eq!(packages.len(), prepared, "outdated: {packages:?}");

    let names = packages
        .iter()
        .map(|p| p.name.as_str().to_owned())
        .collect();
    let (sender, steps) = mpsc::channel(64);
    let follow = tokio::spawn(timeline(steps, names));
    let permits = packages.iter().cloned().map(permit_for).collect();
    let results = tokio::time::timeout(
        Duration::from_mins(20),
        brew.install_together(permits, sender, CancellationToken::new()),
    )
    .await
    .expect("the upgrade must come to an end");
    let steps = follow.await.expect("BUG: timeline panicked");
    println!("{results:#?}");

    for (package, result) in packages.iter().zip(&results) {
        assert!(
            matches!(result, Ok(InstallOutcome::Installed { .. })),
            "{}: {result:?}",
            package.name
        );
    }
    let first_installation = steps
        .iter()
        .position(|step| step.phase == InstallPhase::Installing)
        .expect("installations must be reported");
    for (index, package) in packages.iter().enumerate() {
        let reached = |phase: &InstallPhase| {
            steps
                .iter()
                .position(|step| step.index == index && step.phase == *phase)
        };
        let downloaded = reached(&InstallPhase::Downloaded);
        assert!(
            downloaded.is_some_and(|at| at < first_installation),
            "{} was not downloaded before the first installation",
            package.name
        );
        assert!(
            reached(&InstallPhase::Installing).is_some(),
            "{} never showed as installing",
            package.name
        );
        assert!(
            steps
                .iter()
                .any(|step| step.index == index
                    && matches!(step.phase, InstallPhase::Finished(Ok(_)))),
            "{} was not reported as finished before the end of the run",
            package.name
        );
    }
    assert!(
        steps.iter().any(|step| matches!(
            &step.phase,
            InstallPhase::Downloading(progress) if progress.percent().is_some_and(|p| p > 0 && p < 100)
        )),
        "no download showed its progress"
    );
    assert_eq!(outdated(&brew).await, Vec::new());
}
