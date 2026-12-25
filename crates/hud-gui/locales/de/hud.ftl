section-overview = Übersicht
section-workspaces = Workspaces
section-updates = Updates
section-ai = KI
section-log = Protokoll
section-settings = Einstellungen

check = Prüfen
cancel = Abbrechen
back = Zurück
close = Schließen
install = Installieren
remove = Entfernen
quit = Beenden
switch-on = an
switch-off = aus
measuring = misst …
load-cpu = CPU
load-memory = Speicher
load-memory-short = RAM
load-processes = Prozesse

starting = hud startet …
quitting = hud wird beendet …
failed-title = hud kann nicht starten
failed-help = Behebe das Problem und starte hud neu.

ago-now = gerade eben
ago-minutes = vor { $count } min
ago-hours = vor { $count } h
ago-days = vor { $count } T
and-more = und { $count } weitere

state-up-to-date = aktuell
state-behind = { $count ->
    [one] 1 Commit zurück
   *[other] { $count } Commits zurück
}
state-fast-forwarded = { $count ->
    [one] Fast-Forward: 1 Commit
   *[other] Fast-Forward: { $count } Commits
}
state-error = Fehler: { $message }
skip-operation = { $operation } läuft
skip-detached = detached HEAD
skip-no-commits = noch keine Commits
skip-no-upstream = kein Upstream
skip-tracked = lokale Änderungen
skip-diverged = divergiert
skip-ahead = { $count ->
    [one] 1 lokaler Commit nicht gepusht
   *[other] { $count } lokale Commits nicht gepusht
}
skip-opted-out = zurück, automatischer Fast-Forward aus
op-merge = Merge
op-rebase = Rebase
op-cherry-pick = Cherry-Pick
op-revert = Revert
op-bisect = Bisect

job-queued = wartet
job-running = läuft
job-downloading = lädt
job-downloaded = geladen
job-installing = wird installiert
job-succeeded = installiert
version-restart = hud { $installed } ist installiert, neu starten
job-needs-interaction = braucht ein Passwort
job-password-hint = Führe den Befehl selbst im Terminal aus.
job-denied = nicht erlaubt
job-failed = fehlgeschlagen
job-timed-out = Zeitüberschreitung
job-cancelled = abgebrochen
outcome-running = läuft
outcome-succeeded = erledigt
outcome-failed = fehlgeschlagen
outcome-timed-out = Zeitüberschreitung
outcome-skipped = übersprungen
outcome-cancelled = abgebrochen

overview-repos-errors = { $count ->
    [one] 1 Repo mit Fehler
   *[other] { $count } Repos mit Fehlern
}
overview-repos-diverged = { $count ->
    [one] 1 Repo divergiert
   *[other] { $count } Repos divergiert
}
overview-repos-skipped = { $count ->
    [one] 1 Repo übersprungen
   *[other] { $count } Repos übersprungen
}
overview-repos-unpushed = { $count ->
    [one] 1 Repo ungepusht
   *[other] { $count } Repos ungepusht
}
overview-repos-behind = { $count ->
    [one] 1 Repo zurück
   *[other] { $count } Repos zurück
}
overview-workspaces-unavailable = { $count ->
    [one] 1 Workspace nicht verfügbar
   *[other] { $count } Workspaces nicht verfügbar
}
overview-problems = { $count ->
    [one] 1 Problem in 24 h
   *[other] { $count } Probleme in 24 h
}
overview-disk = Wenig Speicherplatz
overview-disk-low = { $name }: nur { $free } frei
overview-updates = { $count ->
    [one] 1 Update
   *[other] { $count } Updates
}
overview-updates-major = davon { $count } Major
overview-updates-password = { $count ->
    [one] 1 braucht ein Passwort
   *[other] { $count } brauchen ein Passwort
}
overview-plan-limit = { $source }-Limit { $percent }
overview-plan-detail = Fenster { $window }, neu ab { $time }
overview-calm = Alles aktuell.
overview-last-check = Letzte Prüfung { $ago }
overview-checking = Erste Prüfung läuft …
overview-ai-today = KI heute
update-everything = Alles aktualisieren …

calendar-ai = KI-Aktivität
calendar-git = Git-Aktivität
calendar-responses = Antworten
calendar-commits = Commits
calendar-day-responses = { $count ->
    [0] keine Antworten
    [one] 1 Antwort
   *[other] { $count } Antworten
}
calendar-day-commits = { $count ->
    [0] keine Commits
    [one] 1 Commit
   *[other] { $count } Commits
}
calendar-weeks = letzte { $count } Wochen
calendar-active-days = { $count ->
    [one] 1 aktiver Tag
   *[other] { $count } aktive Tage
}
calendar-streak = { $count ->
    [one] längste Serie 1 Tag
   *[other] längste Serie { $count } Tage
}
day-mon = Mo
day-tue = Di
day-wed = Mi
day-thu = Do
day-fri = Fr
day-sat = Sa
day-sun = So
month-1 = Jan
month-2 = Feb
month-3 = Mär
month-4 = Apr
month-5 = Mai
month-6 = Jun
month-7 = Jul
month-8 = Aug
month-9 = Sep
month-10 = Okt
month-11 = Nov
month-12 = Dez

repo-count = { $count ->
    [one] 1 Repo
   *[other] { $count } Repos
}
ws-none = Noch keine Workspaces eingerichtet. Füge in den Einstellungen einen Ordner hinzu.
ws-unavailable = nicht verfügbar
ws-all-current = alles aktuell
ws-auto-off = automatischer Fast-Forward aus
ws-auto = Automatischer Fast-Forward
ws-hits = { $count ->
    [one] 1 Treffer
   *[other] { $count } Treffer
}
ws-nested = { $count ->
    [one] 1 Unterrepo
   *[other] { $count } Unterrepos
}
ws-more-up-to-date = { $count ->
    [one] 1 weiteres aktuell
   *[other] { $count } weitere aktuell
}
ws-every-up-to-date = { $count ->
    [one] 1 Repo aktuell
   *[other] alle { $count } Repos aktuell
}
ws-empty = Keine Repositories gefunden.
ws-scanning = Suche Repositories …
ws-search = Name oder Branch
ws-deviations = Nur Abweichungen
ws-all = Alle
ws-by-name = Name
ws-by-status = Status
ws-open = Ausklappen
ws-close = Einklappen
ws-repos = Repos
ws-problems = Fehler
ws-skipped = Übersprungen
ws-behind = Zurück
ws-fast-forward = Fast-Forward
ws-fast-forwarding = Fast-Forward läuft
branch-detached = (detached)
repo-branch = Branch
repo-upstream = Upstream
repo-local = Lokal
repo-remote = Upstream-Stand
repo-ahead = Eigene Commits
repo-behind = Commits zurück
repo-changed = Geänderte Dateien
repo-untracked = Nicht getrackte Dateien
repo-hint-untracked = Nicht getrackte Dateien blockieren den Fast-Forward nicht. Lokale Änderungen überschreibt hud nie.
repo-hint-safe = Lokale Änderungen überschreibt hud nie.
ff-running = Fast-Forward { $repo } …
ff-up-to-date = { $repo }: bereits aktuell, nichts zu tun
ff-skipped = { $repo }: nicht aktualisiert, { $reason }
scan-local = Lokaler Scan
scan-sync = Fetch und Sync

checking-updates = Update-Prüfung läuft …
updates-checked = Geprüft { $ago }
updates-install-all = Alle installieren …
updates-count = { $count ->
    [one] 1 Update
   *[other] { $count } Updates
}
col-package = Paket
col-version = Version
col-note = Hinweis
install-ask = Installieren …
install-again = Erneut …
install-all = Alle installieren
pinned = gepinnt
bump-major = Major-Update
src-homebrew = Homebrew
src-npm = npm (global)
src-skills = Skills
src-checking = wird geprüft …
src-up-to-date = alles aktuell
src-broken = Fehler: { $message }
src-missing = { $program } nicht gefunden
src-missing-hint = { $program } steht nicht im PATH der Login-Shell. Installieren oder in der Config [tools] { $key } = "…" setzen und hud neu starten.
src-skills-installed = { $count ->
    [one] 1 Skill installiert, Updates unbekannt
   *[other] { $count } Skills installiert, Updates unbekannt
}
src-update-all = Alle Skills aktualisieren …
kind-formula = Homebrew-Formel
kind-cask = Homebrew-Cask
kind-npm = Globales npm-Paket
kind-skill = Skill
kind-skills = Alle installierten Skills
update-installed = Installiert
update-available = Verfügbar
update-automatic = Automatisch
update-command = Befehl
jobs-running = { $count ->
    [one] 1 Installation läuft
   *[other] { $count } Installationen laufen
}
bulk-running = Alles aktualisieren
bulk-done = { $count ->
    [one] Alles aktualisiert: 1 erledigt
   *[other] Alles aktualisiert: { $count } erledigt
}
bulk-problems = { $count ->
    [one] 1 Problem (Protokoll)
   *[other] { $count } Probleme (Protokoll)
}

confirm-title = Update installieren?
confirm-major = Major-Update: kann inkompatible Änderungen enthalten.
confirm-all-title = Alle Updates installieren?
confirm-packages = { $count ->
    [one] 1 Paket
   *[other] { $count } Pakete
}
confirm-skills = alle Skills
confirm-all-major = Major-Updates: { $names }
confirm-everything-title = Alles aktualisieren?
confirm-everything = Alles aktualisieren
confirm-everything-note = Jede Aktion wird einzeln geprüft. Lokale Änderungen bleiben unberührt.
confirm-fast-forwards = { $count ->
    [one] 1 Fast-Forward
   *[other] { $count } Fast-Forwards
}
remove-title = Workspace entfernen?
remove-body = Nur aus der Config. Ordner und Repositories bleiben unverändert.
quit-title = hud beenden?
quit-running = { $count ->
    [one] 1 Installation läuft noch
   *[other] { $count } Installationen laufen noch
}
quit-cancel-warning = Abbrechen kann ein Paket halb installiert zurücklassen.
quit-wait = Warten, dann beenden
quit-cancel = Abbrechen und beenden
quit-now = Sofort beenden
quit-waiting = { $count ->
    [one] Warte auf 1 Installation, danach beendet sich hud
   *[other] Warte auf { $count } Installationen, danach beendet sich hud
}

ai-claude = Claude Code
ai-codex = Codex
ai-loading = KI-Nutzung wird gelesen …
ai-no-sources = Keine KI-Quelle aktiviert. In den Einstellungen einschalten.
ai-files = { $count ->
    [one] 1 Logdatei
   *[other] { $count } Logdateien
}
ai-prices-as-of = Preise Stand { $date }
ai-no-logs = Keine Logs unter { $path }
ai-read-failed = Logs nicht lesbar: { $message }
ai-unreadable = { $count ->
    [one] unvollständig: 1 Zeile nicht lesbar
   *[other] unvollständig: { $count } Zeilen nicht lesbar
}
ai-tokens = Token
ai-tokens-count = { $count } Token
ai-api-equivalent = API-Äquivalent
ai-estimate = Schätzung
ai-cache-hit = Cache-Hit
ai-responses-count = { $count ->
    [one] 1 Antwort
   *[other] { $count } Antworten
}
ai-responses-in = Antworten in
ai-sessions-count = { $count ->
    [one] 1 Session
   *[other] { $count } Sessions
}
ai-tool-calls = Tool-Calls
ai-reasoning-share = Reasoning, { $percent } vom Output
ai-models = Modelle
ai-of-fresh-tokens = Anteil an den neuen Token
ai-no-usage = Keine Nutzung in diesem Zeitraum.
ai-model = Modell
ai-responses = Antworten
ai-input = Input
ai-output = Output
ai-cache-write = Cache schreiben
ai-cache-read = Cache lesen
ai-reasoning = Reasoning
ai-cost = Kosten
ai-total = Gesamt
ai-activity = Aktivität
ai-per-hour = Antworten je Stunde
ai-per-day = Antworten je Tag
ai-axis-hour = { $hour } Uhr
ai-axis-month-start = Monatsanfang
ai-axis-month-end = Monatsende
ai-effort = Aufwand
ai-subagents = Subagenten
ai-of-fresh = der neuen Token
ai-thinking = Thinking
ai-of-output = vom Output
ai-projects = Projekte
ai-other-projects = weitere
ai-plan = Abo-Auslastung
plan-note = Plan { $plan }, Stand { $ago }
plan-as-of = Stand { $ago }
plan-resets = neu ab { $time }
plan-reset-done = seit { $time } neu, Stand folgt mit der nächsten Nutzung
plan-window-minutes = { $count } min
plan-window-hours = { $count ->
    [one] 1 Stunde
   *[other] { $count } Stunden
}
plan-window-days = { $count ->
    [one] 1 Tag
   *[other] { $count } Tage
}
plan-window-primary = Hauptfenster
plan-window-secondary = Zweites Fenster
period-today = Heute
period-7-days = 7 Tage
period-30-days = 30 Tage
period-this-month = Dieser Monat
period-last-month = Letzter Monat

telemetry = Telemetrie
telemetry-note = nur solange hud läuft
telemetry-off = Telemetrie: in der Config ausgeschaltet
telemetry-port-busy = Telemetrie: Port { $port } nicht verfügbar, { $reason }
telemetry-enabled = Telemetrie empfängt auf 127.0.0.1:{ $port }, Claude Code sendet
telemetry-disabled = Telemetrie: Claude Code sendet noch nicht
telemetry-conflict = Telemetrie: eigene OTel-Einstellungen in Claude Code ({ $keys }), hud ändert nichts
telemetry-unreadable = Telemetrie: settings.json nicht lesbar, { $reason }
telemetry-enable = Einschalten …
telemetry-restart = Laufende Claude-Code-Sitzungen neu starten, damit sie senden.
telemetry-dialog-title = Telemetrie in Claude Code einschalten?
telemetry-dialog-body = hud ergänzt in ~/.claude/settings.json unter "env":
telemetry-dialog-note = Nur Metriken, keine Prompts oder Antworten. Andere Einträge bleiben unverändert.
telemetry-dialog-write = Eintragen
ai-active-time = Aktive Zeit
ai-active-split = { $user } Eingabe, { $claude } Claude
ai-code = Code
ai-lines = +{ $added } / −{ $removed } Zeilen
ai-commits = { $count ->
    [one] 1 Commit
   *[other] { $count } Commits
}
ai-pull-requests = { $count ->
    [one] 1 PR
   *[other] { $count } PRs
}
ai-cost-claude = Kosten laut Claude

log-filter-all = Alle
log-filter-auto = Automatisch
log-filter-manual = Manuell
log-filter-problems = Probleme
log-search = Ziel oder Ausgabe
log-reload = Neu laden
log-empty = Noch keine Aktionen protokolliert.
log-no-match = Keine Aktion passt zu Filter und Suche.
log-time = Zeit
log-action = Aktion
log-target = Ziel
log-trigger = Auslöser
log-result = Ergebnis
log-duration = Dauer
log-output = Ausgabe
log-result-after = { $result } nach { $duration }
log-expand = Vergrößern
log-collapse = Verkleinern
log-no-output = Keine Ausgabe gespeichert.
log-no-output-ok = Ohne Probleme beendet.
action-fetch = Fetch
action-fast-forward = Fast-Forward
action-install = Installation
trigger-auto = auto
trigger-manual = manuell

settings-display = Darstellung
settings-language = Sprache
settings-theme = Theme
settings-auto-language = Automatisch: { $language }
settings-auto-theme = Folgt macOS
settings-workspaces = Workspaces
settings-add-workspace = Ordner hinzufügen …
settings-remove-workspace = { $path } entfernen
settings-scan-depth = Suchtiefe
settings-levels = { $count ->
    [one] 1 Ebene
   *[other] { $count } Ebenen
}
settings-auto-install = Automatische Installation
settings-ai-sources = KI-Quellen
settings-overview = Meldungen in der Übersicht
settings-reload = Config neu laden
settings-rejected = Nicht gespeichert: { $reason }. Die bisherigen Einstellungen gelten weiter.
pref-auto = Automatisch
lang-de = Deutsch
lang-en = Englisch
theme-light = Hell
theme-dark = Dunkel
opt-brew-formulae = Homebrew-Formeln
opt-brew-casks = Homebrew-Casks
opt-npm = npm global
opt-npm-hint = nie über Major-Versionen
insight-unpushed = Ungepushte Commits
insight-update-attention = Major-Updates und Passwort-Bedarf
insight-problems = Probleme der letzten 24 h
insight-plan-limits = Abo-Limits ab 80 %
insight-disk = Wenig Speicherplatz

setup-step = Schritt { $step } von 2
setup-workspaces = Wo liegen deine Repositories?
setup-workspaces-help = hud sucht in diesen Ordnern nach Git-Repositories und hält saubere Repos per Fast-Forward aktuell. Lokale Änderungen überschreibt hud nie.
setup-suggested = Vorschlag
setup-pick = Ordner wählen …
setup-next = Weiter
setup-ai = Wessen KI-Nutzung zeigen?
setup-ai-help = hud liest nur Nutzungsdaten aus den lokalen Logs, keine Prompts und keine Antworten. Beides lässt sich später in den Einstellungen ändern.
setup-logs-found = Logs gefunden
setup-logs-missing = noch keine Logs
setup-finish = Fertig

help-title = Tasten
help-everywhere = Überall
help-other = Übersicht, KI und Protokoll
help-select = Auswahl bewegen, am Ende geht es oben weiter
help-fold = Gruppe ein- bzw. ausklappen
help-fast-forward = Fast-Forward für das ausgewählte Repo
help-scope = alle Repos oder nur Abweichungen zeigen
help-sort = nach Status oder nach Name sortieren
help-install = ausgewähltes Paket installieren
help-install-all = alle Updates installieren, ohne gepinnte
help-everything = Übersicht: alles aktualisieren
help-period = KI: Zeitraum wechseln
help-telemetry = KI: Telemetrie einschalten
help-filter = Protokoll: Filter wechseln
help-details = Protokoll: Details vergrößern
help-section = Bereich öffnen
help-next-section = nächster bzw. vorheriger Bereich
help-refresh = jetzt prüfen bzw. neu laden
help-search = suchen in Workspaces und Protokoll
help-help = diese Hilfe
help-escape = Dialog oder Suche schließen
help-quit = beenden, fragt bei laufender Installation nach

menu-settings = Einstellungen …
menu-quit = hud beenden
menu-edit = Bearbeiten
menu-paste = Einsetzen
menu-find = Suchen
menu-view = Darstellung
menu-refresh = Prüfen
menu-window = Fenster
menu-close = Schließen
menu-help = Hilfe
