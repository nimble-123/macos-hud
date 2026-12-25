section-overview = Overview
section-workspaces = Workspaces
section-updates = Updates
section-ai = AI
section-log = Log
section-settings = Settings

check = Check
cancel = Cancel
back = Back
close = Close
install = Install
remove = Remove
quit = Quit
switch-on = on
switch-off = off
measuring = measuring …
load-cpu = CPU
load-memory = Memory
load-memory-short = RAM
load-processes = Processes

starting = hud is starting …
quitting = hud is quitting …
failed-title = hud cannot start
failed-help = Fix the problem and start hud again.

ago-now = just now
ago-minutes = { $count } min ago
ago-hours = { $count } h ago
ago-days = { $count } d ago
and-more = and { $count } more

state-up-to-date = up to date
state-behind = { $count ->
    [one] 1 commit behind
   *[other] { $count } commits behind
}
state-fast-forwarded = { $count ->
    [one] fast-forwarded: 1 commit
   *[other] fast-forwarded: { $count } commits
}
state-error = error: { $message }
skip-operation = { $operation } in progress
skip-detached = detached HEAD
skip-no-commits = no commits yet
skip-no-upstream = no upstream
skip-tracked = local changes
skip-diverged = diverged
skip-ahead = { $count ->
    [one] 1 local commit not pushed
   *[other] { $count } local commits not pushed
}
skip-opted-out = behind, automatic fast-forward off
op-merge = merge
op-rebase = rebase
op-cherry-pick = cherry-pick
op-revert = revert
op-bisect = bisect

job-queued = waiting
job-running = running
job-downloading = downloading
job-downloaded = downloaded
job-installing = installing
job-succeeded = installed
version-restart = hud { $installed } is installed, restart
job-needs-interaction = needs a password
job-password-hint = Run the command yourself in a terminal.
job-denied = not allowed
job-failed = failed
job-timed-out = timed out
job-cancelled = cancelled
outcome-running = running
outcome-succeeded = done
outcome-failed = failed
outcome-timed-out = timed out
outcome-skipped = skipped
outcome-cancelled = cancelled

overview-repos-errors = { $count ->
    [one] 1 repo with an error
   *[other] { $count } repos with errors
}
overview-repos-diverged = { $count ->
    [one] 1 repo diverged
   *[other] { $count } repos diverged
}
overview-repos-skipped = { $count ->
    [one] 1 repo skipped
   *[other] { $count } repos skipped
}
overview-repos-unpushed = { $count ->
    [one] 1 repo not pushed
   *[other] { $count } repos not pushed
}
overview-repos-behind = { $count ->
    [one] 1 repo behind
   *[other] { $count } repos behind
}
overview-workspaces-unavailable = { $count ->
    [one] 1 workspace not available
   *[other] { $count } workspaces not available
}
overview-problems = { $count ->
    [one] 1 problem in 24 h
   *[other] { $count } problems in 24 h
}
overview-disk = Low disk space
overview-disk-low = { $name }: only { $free } free
overview-updates = { $count ->
    [one] 1 update
   *[other] { $count } updates
}
overview-updates-major = { $count } of them major
overview-updates-password = { $count ->
    [one] 1 needs a password
   *[other] { $count } need a password
}
overview-plan-limit = { $source } limit { $percent }
overview-plan-detail = { $window } window, resets { $time }
overview-calm = Everything is up to date.
overview-last-check = Last check { $ago }
overview-checking = First check is running …
overview-ai-today = AI today
update-everything = Update everything …

calendar-ai = AI activity
calendar-git = Git activity
calendar-responses = responses
calendar-commits = commits
calendar-day-responses = { $count ->
    [0] no responses
    [one] 1 response
   *[other] { $count } responses
}
calendar-day-commits = { $count ->
    [0] no commits
    [one] 1 commit
   *[other] { $count } commits
}
calendar-weeks = last { $count } weeks
calendar-active-days = { $count ->
    [one] 1 active day
   *[other] { $count } active days
}
calendar-streak = { $count ->
    [one] longest streak 1 day
   *[other] longest streak { $count } days
}
day-mon = Mon
day-tue = Tue
day-wed = Wed
day-thu = Thu
day-fri = Fri
day-sat = Sat
day-sun = Sun
month-1 = Jan
month-2 = Feb
month-3 = Mar
month-4 = Apr
month-5 = May
month-6 = Jun
month-7 = Jul
month-8 = Aug
month-9 = Sep
month-10 = Oct
month-11 = Nov
month-12 = Dec

repo-count = { $count ->
    [one] 1 repo
   *[other] { $count } repos
}
ws-none = No workspaces yet. Add a folder in the settings.
ws-unavailable = not available
ws-all-current = all up to date
ws-auto-off = automatic fast-forward off
ws-auto = Automatic fast-forward
ws-hits = { $count ->
    [one] 1 match
   *[other] { $count } matches
}
ws-nested = { $count ->
    [one] 1 nested repo
   *[other] { $count } nested repos
}
ws-more-up-to-date = { $count ->
    [one] 1 more up to date
   *[other] { $count } more up to date
}
ws-every-up-to-date = { $count ->
    [one] 1 repo up to date
   *[other] all { $count } repos up to date
}
ws-empty = No repositories found.
ws-scanning = Looking for repositories …
ws-search = Name or branch
ws-deviations = Needs attention
ws-all = All
ws-by-name = Name
ws-by-status = Status
ws-open = Expand
ws-close = Collapse
ws-repos = Repos
ws-problems = Errors
ws-skipped = Skipped
ws-behind = Behind
ws-fast-forward = Fast-forward
ws-fast-forwarding = fast-forwarding
branch-detached = (detached)
repo-branch = Branch
repo-upstream = Upstream
repo-local = Local
repo-remote = Upstream commit
repo-ahead = Commits ahead
repo-behind = Commits behind
repo-changed = Changed files
repo-untracked = Untracked files
repo-hint-untracked = Untracked files do not block the fast-forward. hud never overwrites local changes.
repo-hint-safe = hud never overwrites local changes.
ff-running = Fast-forwarding { $repo } …
ff-up-to-date = { $repo }: already up to date, nothing to do
ff-skipped = { $repo }: not updated, { $reason }
scan-local = Local scan
scan-sync = Fetch and sync

checking-updates = Checking for updates …
updates-checked = Checked { $ago }
updates-install-all = Install all …
updates-count = { $count ->
    [one] 1 update
   *[other] { $count } updates
}
col-package = Package
col-version = Version
col-note = Note
install-ask = Install …
install-again = Try again …
install-all = Install all
pinned = pinned
bump-major = major update
src-homebrew = Homebrew
src-npm = npm (global)
src-skills = Skills
src-checking = checking …
src-up-to-date = all up to date
src-broken = Error: { $message }
src-missing = { $program } not found
src-missing-hint = { $program } is not in the PATH of the login shell. Install it, or set [tools] { $key } = "…" in the config and restart hud.
src-skills-installed = { $count ->
    [one] 1 skill installed, updates unknown
   *[other] { $count } skills installed, updates unknown
}
src-update-all = Update all skills …
kind-formula = Homebrew formula
kind-cask = Homebrew cask
kind-npm = Global npm package
kind-skill = Skill
kind-skills = Every installed skill
update-installed = Installed
update-available = Available
update-automatic = Automatic
update-command = Command
jobs-running = { $count ->
    [one] 1 installation running
   *[other] { $count } installations running
}
bulk-running = Updating everything
bulk-done = { $count ->
    [one] Everything updated: 1 done
   *[other] Everything updated: { $count } done
}
bulk-problems = { $count ->
    [one] 1 problem (log)
   *[other] { $count } problems (log)
}

confirm-title = Install the update?
confirm-major = Major update: may contain breaking changes.
confirm-all-title = Install all updates?
confirm-packages = { $count ->
    [one] 1 package
   *[other] { $count } packages
}
confirm-skills = all skills
confirm-all-major = Major updates: { $names }
confirm-everything-title = Update everything?
confirm-everything = Update everything
confirm-everything-note = Every action is checked on its own. Local changes stay untouched.
confirm-fast-forwards = { $count ->
    [one] 1 fast-forward
   *[other] { $count } fast-forwards
}
remove-title = Remove the workspace?
remove-body = Only from the config. Folder and repositories stay as they are.
quit-title = Quit hud?
quit-running = { $count ->
    [one] 1 installation is still running
   *[other] { $count } installations are still running
}
quit-cancel-warning = Cancelling can leave a package half installed.
quit-wait = Wait, then quit
quit-cancel = Cancel and quit
quit-now = Quit now
quit-waiting = { $count ->
    [one] Waiting for 1 installation, then hud quits
   *[other] Waiting for { $count } installations, then hud quits
}

ai-claude = Claude Code
ai-codex = Codex
ai-loading = Reading AI usage …
ai-no-sources = No AI source is on. Turn one on in the settings.
ai-files = { $count ->
    [one] 1 log file
   *[other] { $count } log files
}
ai-prices-as-of = prices as of { $date }
ai-no-logs = No logs at { $path }
ai-read-failed = Logs not readable: { $message }
ai-unreadable = { $count ->
    [one] incomplete: 1 line not readable
   *[other] incomplete: { $count } lines not readable
}
ai-tokens = Tokens
ai-tokens-count = { $count } tokens
ai-api-equivalent = API equivalent
ai-estimate = Estimate
ai-cache-hit = Cache hit
ai-responses-count = { $count ->
    [one] 1 response
   *[other] { $count } responses
}
ai-responses-in = responses in
ai-sessions-count = { $count ->
    [one] 1 session
   *[other] { $count } sessions
}
ai-tool-calls = Tool calls
ai-reasoning-share = Reasoning, { $percent } of output
ai-models = Models
ai-of-fresh-tokens = share of fresh tokens
ai-no-usage = No usage in this period.
ai-model = Model
ai-responses = Responses
ai-input = Input
ai-output = Output
ai-cache-write = Cache write
ai-cache-read = Cache read
ai-reasoning = Reasoning
ai-cost = Cost
ai-total = Total
ai-activity = Activity
ai-per-hour = responses per hour
ai-per-day = responses per day
ai-axis-hour = { $hour }:00
ai-axis-month-start = start of month
ai-axis-month-end = end of month
ai-effort = Effort
ai-subagents = Subagents
ai-of-fresh = of fresh tokens
ai-thinking = Thinking
ai-of-output = of output
ai-projects = Projects
ai-other-projects = others
ai-plan = Plan usage
plan-note = { $plan } plan, as of { $ago }
plan-as-of = as of { $ago }
plan-resets = resets { $time }
plan-reset-done = reset at { $time }, updates with the next use
plan-window-minutes = { $count } min
plan-window-hours = { $count ->
    [one] 1 hour
   *[other] { $count } hours
}
plan-window-days = { $count ->
    [one] 1 day
   *[other] { $count } days
}
plan-window-primary = Main window
plan-window-secondary = Second window
period-today = Today
period-7-days = 7 days
period-30-days = 30 days
period-this-month = This month
period-last-month = Last month

telemetry = Telemetry
telemetry-note = only while hud runs
telemetry-off = Telemetry: switched off in the config
telemetry-port-busy = Telemetry: port { $port } not available, { $reason }
telemetry-enabled = Telemetry listens on 127.0.0.1:{ $port }, Claude Code sends
telemetry-disabled = Telemetry: Claude Code does not send yet
telemetry-conflict = Telemetry: Claude Code has its own OTel settings ({ $keys }), hud changes nothing
telemetry-unreadable = Telemetry: settings.json not readable, { $reason }
telemetry-enable = Turn on …
telemetry-restart = Restart running Claude Code sessions so they send.
telemetry-dialog-title = Turn on telemetry in Claude Code?
telemetry-dialog-body = hud adds to "env" in ~/.claude/settings.json:
telemetry-dialog-note = Only metrics, no prompts or answers. Other entries stay as they are.
telemetry-dialog-write = Add
ai-active-time = Active time
ai-active-split = { $user } input, { $claude } Claude
ai-code = Code
ai-lines = +{ $added } / −{ $removed } lines
ai-commits = { $count ->
    [one] 1 commit
   *[other] { $count } commits
}
ai-pull-requests = { $count ->
    [one] 1 PR
   *[other] { $count } PRs
}
ai-cost-claude = Cost according to Claude

log-filter-all = All
log-filter-auto = Automatic
log-filter-manual = Manual
log-filter-problems = Problems
log-search = Target or output
log-reload = Reload
log-empty = No actions logged yet.
log-no-match = No action matches filter and search.
log-time = Time
log-action = Action
log-target = Target
log-trigger = Trigger
log-result = Result
log-duration = Duration
log-output = Output
log-result-after = { $result } after { $duration }
log-expand = Enlarge
log-collapse = Shrink
log-no-output = No output was kept.
log-no-output-ok = Ended without problems.
action-fetch = Fetch
action-fast-forward = Fast-forward
action-install = Installation
trigger-auto = auto
trigger-manual = manual

settings-display = Display
settings-language = Language
settings-theme = Theme
settings-auto-language = Automatic: { $language }
settings-auto-theme = Follows macOS
settings-workspaces = Workspaces
settings-add-workspace = Add folder …
settings-remove-workspace = Remove { $path }
settings-scan-depth = Search depth
settings-levels = { $count ->
    [one] 1 level
   *[other] { $count } levels
}
settings-auto-install = Automatic installation
settings-ai-sources = AI sources
settings-overview = Messages in the overview
settings-reload = Reload config
settings-rejected = Not saved: { $reason }. The previous settings stay in effect.
pref-auto = Automatic
lang-de = German
lang-en = English
theme-light = Light
theme-dark = Dark
opt-brew-formulae = Homebrew formulae
opt-brew-casks = Homebrew casks
opt-npm = npm global
opt-npm-hint = never across major versions
insight-unpushed = Commits not pushed
insight-update-attention = Major updates and needed passwords
insight-problems = Problems of the last 24 h
insight-plan-limits = Plan limits from 80 %
insight-disk = Low disk space

setup-step = Step { $step } of 2
setup-workspaces = Where are your repositories?
setup-workspaces-help = hud looks for Git repositories in these folders and keeps clean ones up to date by fast-forward. It never overwrites local changes.
setup-suggested = Suggestion
setup-pick = Choose folders …
setup-next = Continue
setup-ai = Whose AI usage to show?
setup-ai-help = hud only reads usage data from the local logs, no prompts and no answers. You can change both later in the settings.
setup-logs-found = logs found
setup-logs-missing = no logs yet
setup-finish = Done

help-title = Keys
help-everywhere = Everywhere
help-other = Overview, AI and log
help-select = move the selection, wraps around
help-fold = collapse or expand a group
help-fast-forward = fast-forward the selected repo
help-scope = show all repos or only deviations
help-sort = sort by status or by name
help-install = install the selected package
help-install-all = install all updates except pinned ones
help-everything = overview: update everything
help-period = AI: change the period
help-telemetry = AI: turn on telemetry
help-filter = log: change the filter
help-details = log: enlarge the details
help-section = open a section
help-next-section = next or previous section
help-refresh = check now or reload
help-search = search in workspaces and log
help-help = these keys
help-escape = close the dialog or the search
help-quit = quit, asks while an installation runs

menu-settings = Settings …
menu-quit = Quit hud
menu-edit = Edit
menu-paste = Paste
menu-find = Find
menu-view = View
menu-refresh = Check
menu-window = Window
menu-close = Close
menu-help = Help
