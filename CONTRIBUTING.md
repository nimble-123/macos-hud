# Mitwirken an hud

Die verbindlichen Regeln stehen in [AGENTS.md](AGENTS.md). Diese Datei beschreibt den Ablauf.

## Voraussetzungen

- macOS mit Xcode Command Line Tools
- Rust über `rustup`; die Version kommt automatisch aus `rust-toolchain.toml`
- Werkzeuge:

```sh
cargo install --locked cargo-nextest cargo-deny cargo-insta
brew install gitleaks uv
```

`uv` braucht es nur für die Skripte unter `scripts/` (Screenshots, README-Grafiken).

## Bauen und starten

```sh
cargo run -p hud                             # TUI
cargo run -p hud-app                         # macOS-App
cargo run -p hud-gui --example preview       # App mit Beispieldaten, ändert nichts
scripts/bundle-app.sh                        # target/hud.app
```

Logs: `~/Library/Logs/hud/`. Ausführlicher mit `HUD_LOG=debug cargo run -p hud`.

## Ablauf

1. Issue anlegen oder ein bestehendes wählen. Alles Geplante und Offene lebt in Issues, nicht in der Doku.
2. Branch von `main`: `feat/<kurz>`, `fix/<kurz>`, `docs/<kurz>`.
3. Von innen nach außen bauen: Domain-Typen und Regel-Tests → Port und Use Case → Adapter → TUI und App.
4. Qualitäts-Gates lokal ausführen (siehe unten).
5. PR öffnen. Der Titel folgt Conventional Commits, z. B. `feat(git): auto fast-forward for clean repos`.
6. Squash-Merge nach grüner CI.

## Dokumentation

`docs/PRD.md`, `docs/ARCHITECTURE.md` und `docs/DESIGN.md` beschreiben immer den aktuellen Zustand, ohne Historie. Wer Verhalten, Architektur oder Design ändert, aktualisiert das betroffene Dokument und seine Diagramme im selben PR. Details: [AGENTS.md](AGENTS.md#dokumentation-ist-as-is).

## Qualitäts-Gates

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo nextest run --workspace --locked
cargo deny check
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
gitleaks git --staged --redact   # vorgemerkte Änderungen
gitleaks git --redact            # bisherige Commits
```

Die CI führt dieselben Schritte aus (`gitleaks` als eigener Job, ohne `--staged`) und prüft zusätzlich, dass der PR-Titel Conventional Commits folgt (`pr-title.yml`).

Snapshot-Tests prüfen und annehmen: `cargo insta review`.

## Commit-Nachrichten

[Conventional Commits](https://www.conventionalcommits.org/) auf **Englisch**: `type(scope): description`, z. B. `fix(npm): treat exit code 1 of npm outdated as success`.

| Typ | Wirkung auf die Version |
|---|---|
| `feat` | Minor |
| `fix`, `perf` | Patch |
| `feat!` / `BREAKING CHANGE:` | Major (vor 1.0: Minor) |
| `docs`, `test`, `refactor`, `chore`, `ci` | keine |

## Releases

release-please pflegt auf `main` einen Release-PR mit Versionssprung und `CHANGELOG.md`. Es läuft mit dem Secret `RELEASE_PLEASE_TOKEN`; nur deshalb löst das Release den Build-Workflow aus. Auf diesem PR und auf jedem PR, der die Paketierung ändert (`release-build.yml`, `scripts/bundle-app.sh`, `scripts/homebrew-formula.sh`, `crates/hud-app`), baut der Workflow Binary und App zur Probe. Wird der PR gemergt, entstehen Tag und GitHub-Release, und derselbe Workflow

1. baut `hud` und `hud.app` für Apple Silicon (`aarch64-apple-darwin`), prüft `hud --version` und installiert, öffnet und beendet die App zur Probe (samt Link im Programme-Ordner),
2. hängt `hud-<version>-aarch64-apple-darwin.tar.gz` und `hud-app-<version>-aarch64-apple-darwin.tar.gz` mit `.sha256` und Build-Provenance an das Release,
3. ergänzt den Release-Text um einen Installationshinweis,
4. schreibt `Formula/hud.rb` und `Formula/hud-app.rb` in `nimble-123/homebrew-tap` neu (Secret `HOMEBREW_TAP_TOKEN`; fehlt es, warnt der Workflow nur, und die Formeln zeigen weiter auf das vorige Release).

Für ein bestehendes Tag lässt sich der Workflow manuell mit `workflow_dispatch` neu starten.

## TUI-Screenshots

Für Reviews (z. B. am Smartphone) rendert dieses Skript jeden Tab als PNG nach `target/screenshots/`, im Format eines etwa 1800 × 1800 px großen Terminalfensters mit Hack Nerd Font:

```sh
scripts/tui-screenshots.sh            # 115 × 50 Zellen
scripts/tui-screenshots.sh 160 60     # eigene Größe
```

## README-Grafiken

Die Grafiken in `docs/assets/` werden erzeugt, nicht von Hand bearbeitet:

```sh
uv run scripts/gen-readme-assets.py   # Logo und Wortmarke (hell, dunkel)
scripts/gen-showcase.sh               # Showcase: echte Übersicht mit Beispieldaten, hell und dunkel
```

## UI-Texte

Jeder neue Text braucht einen Eintrag in `locales/de/hud.ftl` und `locales/en/hud.ftl` seiner Oberfläche (`crates/hud-tui` bzw. `crates/hud-gui`). Ein Test prüft, dass beide Dateien dieselben IDs haben.
