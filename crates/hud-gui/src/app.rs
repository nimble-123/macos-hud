//! The window: connects GPUI, the state and the agents.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::future::BoxFuture;
use gpui::prelude::*;
use gpui::{
    Action, AnyElement, AnyWindowHandle, App, Bounds, Context, FocusHandle, KeyDownEvent,
    PathPromptOptions, ScrollStrategy, Subscription, TitlebarOptions, WeakEntity, Window,
    WindowAppearance, WindowBounds, WindowOptions, div, point, px, size,
};
use hud_application::settings::{InitialSetup, Settings};
use hud_application::{AppEvent, Command};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use tokio::sync::mpsc;

use crate::assets;
use crate::format;
use crate::i18n::Language;
use crate::keys::{self, Key};
use crate::menu::{
    CloseWindow, Find, Paste, Quit, Refresh, ShowAi, ShowKeys, ShowLog, ShowOverview, ShowSettings,
    ShowUpdates, ShowWorkspaces, bind_keys, set_menus,
};
use crate::model::{Environment, Model, Section};
use crate::repos;
use crate::setup::{Setup, SetupMsg, Step};
use crate::theme::{Appearance, Palette};
use crate::update::{self, Effect, Msg};
use crate::view::setup::{self as setup_view, SetupAction, SetupDispatch};
use crate::view::shell::{self, NARROW, RAIL, SIDEBAR};
use crate::view::widgets::{Kit, SANS};
use crate::view::{Dispatch, DrawRows, Scrolls, Ui};

/// Times and expiring notices are updated this often.
const TICK: Duration = Duration::from_secs(1);
/// Pixels per line when scrolling with the arrow keys.
const LINE: f32 = 44.;
const MAIN_SIZE: (f32, f32) = (1240., 860.);
const SETUP_SIZE: (f32, f32) = (760., 620.);
const MIN_SIZE: (f32, f32) = (720., 560.);

/// What the window asks of the binary that opened it.
pub trait Host: Send + Sync + 'static {
    /// Writes the choices of the first-run setup and returns the settings.
    fn save_setup(&self, setup: InitialSetup) -> BoxFuture<'static, Result<Settings, String>>;

    /// Starts the agents.
    fn start(&self, settings: Settings) -> BoxFuture<'static, Result<Connection, String>>;
}

/// Channels to the running agents.
pub struct Connection {
    /// Takes the commands of one user action at a time.
    pub commands: mpsc::Sender<Vec<Command>>,
    /// Everything the agents report.
    pub events: mpsc::Receiver<AppEvent>,
    /// Stops the agents; done once the last one has ended.
    pub shutdown: BoxFuture<'static, ()>,
}

/// How the window starts.
#[derive(Debug, Clone)]
pub enum Start {
    /// With these settings.
    Ready(Box<Settings>),
    /// With the first-run setup.
    Setup {
        /// Folders worth suggesting, `~/`-relative where possible.
        suggestions: Vec<String>,
        /// Claude Code has written logs on this machine.
        claude_used: bool,
        /// Codex has written logs on this machine.
        codex_used: bool,
    },
    /// Not at all, for this reason.
    Failed(String),
}

/// Everything the window needs to know from the start.
#[derive(Debug, Clone)]
pub struct Launch {
    /// Version of hud.
    pub version: &'static str,
    /// Home directory.
    pub home: PathBuf,
    /// The config file.
    pub config: PathBuf,
    /// Zone for showing times.
    pub time_zone: TimeZone,
    /// Language of macOS.
    pub system_language: Language,
    /// What to show first.
    pub start: Start,
}

enum Screen {
    Setup(Setup),
    Starting,
    Main(Box<Model>),
    Failed(String),
}

pub(crate) struct HudWindow {
    host: Arc<dyn Host>,
    environment: Environment,
    screen: Screen,
    commands: Option<mpsc::Sender<Vec<Command>>>,
    /// Requests the agents had no room for yet, oldest first.
    waiting: VecDeque<Vec<Command>>,
    /// Taken when hud quits.
    shutdown: Option<BoxFuture<'static, ()>>,
    scrolls: Scrolls,
    focus: FocusHandle,
    menu_language: Language,
    _subscriptions: [Subscription; 2],
}

/// Opens the window of hud and brings it to the front.
pub fn open(host: Arc<dyn Host>, launch: Launch, cx: &mut App) {
    assets::load_fonts(cx);
    bind_keys(cx);
    let (width, height) = match launch.start {
        Start::Setup { .. } => SETUP_SIZE,
        Start::Ready(_) | Start::Failed(_) => MAIN_SIZE,
    };
    let bounds = Bounds::centered(None, size(px(width), px(height)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(MIN_SIZE.0), px(MIN_SIZE.1))),
        titlebar: Some(TitlebarOptions {
            title: Some("hud".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(18.), px(18.))),
        }),
        app_id: Some("hud".to_owned()),
        ..WindowOptions::default()
    };
    cx.open_window(options, |window, cx| {
        cx.new(|cx| HudWindow::new(host, launch, window, cx))
    })
    .detach_and_log_err(cx);
    cx.activate(true);
}

/// Without an active window, as when it is minimised, menu items reach only
/// global listeners. These bring the window back and pass the item on.
fn keep_menu_working(window: AnyWindowHandle, cx: &mut App) {
    fn pass_on<A: Action>(window: AnyWindowHandle, cx: &mut App) {
        cx.on_action(move |action: &A, cx| {
            let action = action.boxed_clone();
            cx.defer(move |cx| {
                window
                    .update(cx, |_, window, cx| {
                        window.activate_window();
                        window.dispatch_action(action, cx);
                    })
                    .ok();
            });
        });
    }
    pass_on::<Quit>(window, cx);
    pass_on::<CloseWindow>(window, cx);
    pass_on::<Refresh>(window, cx);
    pass_on::<Find>(window, cx);
    pass_on::<ShowKeys>(window, cx);
    pass_on::<ShowOverview>(window, cx);
    pass_on::<ShowWorkspaces>(window, cx);
    pass_on::<ShowUpdates>(window, cx);
    pass_on::<ShowAi>(window, cx);
    pass_on::<ShowLog>(window, cx);
    pass_on::<ShowSettings>(window, cx);
}

fn system_appearance(window: &Window) -> Appearance {
    match window.appearance() {
        WindowAppearance::Light | WindowAppearance::VibrantLight => Appearance::Light,
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Appearance::Dark,
    }
}

impl HudWindow {
    pub(crate) fn new(
        host: Arc<dyn Host>,
        launch: Launch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let appearance = cx.observe_window_appearance(window, |this, window, cx| {
            this.send(Msg::SystemAppearance(system_appearance(window)), window, cx);
        });
        let view = cx.weak_entity();
        // Closing the window quits, so it has to ask first as well.
        window.on_window_should_close(cx, move |window, cx| {
            view.update(cx, |this, cx| this.request_quit(window, cx))
                .is_err()
        });
        // The Dock and logging out end the app without asking the window. Its
        // tools must not go on alone, so this holds the exit until they stopped.
        let quitting = cx.on_app_quit(|this, _| {
            if let Some(shutdown) = this.shutdown.take() {
                futures::executor::block_on(shutdown);
            }
            async {}
        });
        keep_menu_working(window.window_handle(), cx);
        let language = launch.system_language;
        set_menus(language, cx);
        let mut this = Self {
            host,
            environment: Environment {
                version: launch.version,
                config: launch.config,
                home: launch.home,
                time_zone: launch.time_zone,
                system_language: language,
            },
            screen: Screen::Starting,
            commands: None,
            waiting: VecDeque::new(),
            shutdown: None,
            scrolls: Scrolls::default(),
            focus,
            menu_language: language,
            _subscriptions: [appearance, quitting],
        };
        match launch.start {
            Start::Ready(settings) => this.start(*settings, window, cx),
            Start::Setup {
                suggestions,
                claude_used,
                codex_used,
            } => this.screen = Screen::Setup(Setup::new(suggestions, claude_used, codex_used)),
            Start::Failed(reason) => this.screen = Screen::Failed(reason),
        }
        this
    }

    #[cfg(test)]
    pub(crate) fn model(&self) -> Option<&Model> {
        match &self.screen {
            Screen::Main(model) => Some(model),
            Screen::Setup(_) | Screen::Starting | Screen::Failed(_) => None,
        }
    }

    #[cfg(test)]
    pub(crate) fn model_mut(&mut self) -> Option<&mut Model> {
        match &mut self.screen {
            Screen::Main(model) => Some(model),
            Screen::Setup(_) | Screen::Starting | Screen::Failed(_) => None,
        }
    }

    #[cfg(test)]
    pub(crate) fn failure(&self) -> Option<&str> {
        match &self.screen {
            Screen::Failed(reason) => Some(reason),
            Screen::Setup(_) | Screen::Starting | Screen::Main(_) => None,
        }
    }

    /// Starts the agents, then shows the main window and follows their events.
    fn start(&mut self, settings: Settings, window: &mut Window, cx: &mut Context<Self>) {
        self.screen = Screen::Starting;
        let starting = self.host.start(settings.clone());
        cx.spawn_in(window, async move |this, cx| {
            let connection = match starting.await {
                Ok(connection) => connection,
                Err(reason) => {
                    this.update(cx, |this, cx| {
                        this.screen = Screen::Failed(reason);
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            };
            let Connection {
                commands,
                mut events,
                shutdown,
            } = connection;
            let shown = this.update_in(cx, |this, window, cx| {
                this.commands = Some(commands);
                this.shutdown = Some(shutdown);
                this.show_main(settings, window, cx);
            });
            if shown.is_err() {
                return;
            }
            // Runs until the last agent has ended, also while hud quits:
            // agents wait for room in this channel.
            while let Some(event) = events.recv().await {
                let mut batch = vec![event];
                while let Ok(event) = events.try_recv() {
                    batch.push(event);
                }
                let handled = this.update_in(cx, |this, window, cx| {
                    for event in batch {
                        this.send(Msg::App(Box::new(event)), window, cx);
                    }
                });
                if handled.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    fn show_main(&mut self, settings: Settings, window: &mut Window, cx: &mut Context<Self>) {
        self.screen = Screen::Main(Box::new(Model::new(
            self.environment.clone(),
            settings,
            system_appearance(window),
            Instant::now(),
            Timestamp::now(),
        )));
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let tick = this.update_in(cx, |this, window, cx| {
                    this.send(Msg::Tick(Instant::now(), Timestamp::now()), window, cx);
                });
                if tick.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// Applies a message to the state and carries out what follows from it.
    fn send(&mut self, msg: Msg, window: &mut Window, cx: &mut Context<Self>) {
        let Screen::Main(model) = &mut self.screen else {
            return;
        };
        let section = model.section;
        let effects = update::update(model, msg);
        let (language, opened) = (model.language, model.section != section);
        if opened {
            self.scrolls.content.set_offset(point(px(0.), px(0.)));
            self.scrolls.selected.set(None);
        }
        if language != self.menu_language {
            self.menu_language = language;
            set_menus(language, cx);
        }
        cx.notify();
        let mut commands = Vec::new();
        for effect in effects {
            match effect {
                Effect::Run(command) => commands.push(command),
                Effect::Reveal => self.reveal(window),
                Effect::Scroll(lines) => self.scroll(lines),
                Effect::PickFolder => self.pick_folders(false, window, cx),
                Effect::Quit => self.shut_down(cx),
            }
        }
        if !commands.is_empty() {
            self.request(commands, cx);
        }
    }

    /// Hands `commands` to the agents, later if they are busy: the state
    /// already counts on every request being answered.
    fn request(&mut self, commands: Vec<Command>, cx: &mut Context<Self>) {
        let Some(sender) = &self.commands else { return };
        let delivering = !self.waiting.is_empty();
        self.waiting.push_back(commands);
        if delivering {
            return;
        }
        let sender = sender.clone();
        cx.spawn(async move |this, cx| {
            // The front stays in place until it is delivered, which marks
            // this task as running.
            while let Ok(Some(commands)) = this.update(cx, |this, _| this.waiting.front().cloned())
            {
                let delivered = sender.send(commands).await;
                if let Err(error) = delivered {
                    tracing::warn!(%error, "request not delivered");
                }
                this.update(cx, |this, _| this.waiting.pop_front()).ok();
            }
        })
        .detach();
    }

    /// Scrolls the content by whole lines, within its limits.
    #[expect(
        clippy::cast_precision_loss,
        reason = "a scroll distance needs no more precision"
    )]
    fn scroll(&self, lines: isize) {
        let handle = &self.scrolls.content;
        let offset = handle.offset();
        let y = offset.y - px(lines as f32 * LINE);
        let lowest = -handle.max_offset().y;
        handle.set_offset(point(offset.x, y.clamp(lowest, px(0.))));
    }

    /// Brings the selected row into view.
    fn reveal(&self, window: &mut Window) {
        let Screen::Main(model) = &self.screen else {
            return;
        };
        match model.section {
            Section::Workspaces => {
                let rows = repos::rows(model);
                if let Some(index) = repos::selected_index(model, &rows) {
                    self.scrolls
                        .repos
                        .scroll_to_item(index, ScrollStrategy::Nearest);
                }
            }
            Section::Log => self
                .scrolls
                .log
                .scroll_to_item(model.log.selected, ScrollStrategy::Nearest),
            Section::Updates | Section::Settings => {
                // Where the row is, is only known once it was drawn, and these
                // callbacks run before their frame is.
                let scrolls = self.scrolls.clone();
                window.on_next_frame(move |window, _| {
                    window.on_next_frame(move |window, _| {
                        if scroll_to_selected(&scrolls) {
                            window.refresh();
                        }
                    });
                });
            }
            Section::Overview | Section::Ai => {}
        }
    }

    fn pick_folders(&mut self, multiple: bool, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple,
            prompt: None,
        });
        let home = self.environment.home.clone();
        cx.spawn_in(window, async move |this, cx| {
            let paths: Vec<String> = match picked.await {
                Ok(Ok(Some(paths))) => paths
                    .iter()
                    .map(|path: &PathBuf| format::tilde(path, &home))
                    .collect(),
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(error)) => {
                    tracing::warn!(%error, "could not ask for a folder");
                    return;
                }
            };
            this.update_in(cx, |this, window, cx| {
                if matches!(this.screen, Screen::Setup(_)) {
                    this.update_setup(SetupMsg::Picked(paths), window, cx);
                    return;
                }
                for path in paths {
                    this.send(Msg::WorkspacePicked(path), window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn update_setup(&mut self, msg: SetupMsg, window: &mut Window, cx: &mut Context<Self>) {
        let Screen::Setup(setup) = &mut self.screen else {
            return;
        };
        let finished = setup.update(msg);
        cx.notify();
        let Some(choices) = finished else { return };
        let saving = self.host.save_setup(choices);
        cx.spawn_in(window, async move |this, cx| {
            let saved = saving.await;
            this.update_in(cx, |this, window, cx| match saved {
                Ok(settings) => {
                    window.resize(size(px(MAIN_SIZE.0), px(MAIN_SIZE.1)));
                    this.start(settings, window, cx);
                    cx.notify();
                }
                Err(reason) => this.update_setup(SetupMsg::Failed(reason), window, cx),
            })
            .ok();
        })
        .detach();
    }

    fn on_setup_action(
        &mut self,
        action: SetupAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            SetupAction::Update(msg) => self.update_setup(msg, window, cx),
            SetupAction::PickFolders => self.pick_folders(true, window, cx),
            SetupAction::Quit => self.request_quit(window, cx),
        }
    }

    /// Every way to quit ends up here: menu, ⌘Q, ⌘W and the close button.
    fn request_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.screen {
            Screen::Main(_) => self.send(Msg::Quit, window, cx),
            Screen::Setup(_) | Screen::Starting | Screen::Failed(_) => self.shut_down(cx),
        }
    }

    /// Lets the agents end cleanly, then leaves.
    fn shut_down(&mut self, cx: &mut Context<Self>) {
        let shutdown = self.shutdown.take();
        cx.spawn(async move |_, cx| {
            if let Some(shutdown) = shutdown {
                shutdown.await;
            }
            cx.update(|cx| cx.quit());
        })
        .detach();
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        let modifiers = stroke.modifiers;
        let key = Key {
            name: &stroke.key,
            text: stroke.key_char.as_deref(),
            shift: modifiers.shift,
            command: modifiers.platform || modifiers.control,
        };
        let msg = match &self.screen {
            Screen::Main(model) => keys::message(model, key),
            Screen::Setup(setup) => {
                if let Some(action) = setup_key(setup, key) {
                    cx.stop_propagation();
                    self.on_setup_action(action, window, cx);
                }
                return;
            }
            Screen::Failed(_) => {
                if matches!(key.name, "q" | "escape") && !key.command {
                    self.request_quit(window, cx);
                }
                return;
            }
            Screen::Starting => return,
        };
        if let Some(msg) = msg {
            cx.stop_propagation();
            self.send(msg, window, cx);
        }
    }

    /// Menu items do nothing while a dialog asks for a decision.
    fn on_menu(&mut self, msg: Msg, window: &mut Window, cx: &mut Context<Self>) {
        if let Screen::Main(model) = &self.screen
            && model.dialog.is_none()
        {
            self.send(msg, window, cx);
        }
    }

    fn paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let searching = match &self.screen {
            Screen::Main(model) => match model.section {
                Section::Workspaces => model.repos.searching,
                Section::Log => model.log.searching,
                Section::Overview | Section::Updates | Section::Ai | Section::Settings => false,
            },
            Screen::Setup(_) | Screen::Starting | Screen::Failed(_) => false,
        };
        let text = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .and_then(|text| text.lines().next().map(str::to_owned));
        if let Some(text) = text.filter(|_| searching) {
            self.on_menu(Msg::Type(text), window, cx);
        }
    }

    /// Everything the views of the main window need.
    fn ui<'a>(&'a self, model: &'a Model, width: f32, view: &WeakEntity<Self>) -> Ui<'a> {
        let narrow = width < NARROW;
        let dispatch: Dispatch = {
            let view = view.clone();
            Rc::new(move |msg, window, cx| {
                view.update(cx, |this, cx| this.send(msg, window, cx)).ok();
            })
        };
        let draw_rows: DrawRows = {
            let view = view.clone();
            Rc::new(move |rows, range, cx| {
                let weak = view.clone();
                view.read_with(cx, |this, _| {
                    let Screen::Main(model) = &this.screen else {
                        return Vec::new();
                    };
                    rows(&this.ui(model, width, &weak), range)
                })
                .unwrap_or_default()
            })
        };
        Ui {
            kit: Kit {
                palette: Palette::new(model.appearance),
                language: model.language,
            },
            model,
            dispatch,
            draw_rows,
            scrolls: &self.scrolls,
            width: width - if narrow { RAIL } else { SIDEBAR },
            narrow,
        }
    }
}

/// Moves the content just far enough to show the selected row; whether it moved.
fn scroll_to_selected(scrolls: &Scrolls) -> bool {
    const MARGIN: f32 = 48.;
    let Some(row) = scrolls.selected.get() else {
        return false;
    };
    let handle = &scrolls.content;
    let view = handle.bounds();
    let above = view.top() + px(MARGIN) - row.top();
    let below = row.bottom() + px(MARGIN) - view.bottom();
    let shift = if above > px(0.) {
        above
    } else if below > px(0.) {
        -below
    } else {
        return false;
    };
    let offset = handle.offset();
    let y = (offset.y + shift).clamp(-handle.max_offset().y, px(0.));
    handle.set_offset(point(offset.x, y));
    true
}

/// Keys of the first-run setup.
fn setup_key(setup: &Setup, key: Key<'_>) -> Option<SetupAction> {
    if key.command {
        return None;
    }
    let count = match setup.step {
        Step::Workspaces => setup.folders.len(),
        Step::Ai => setup.sources.len(),
    };
    // The digits tick the rows from top to bottom.
    let digit = key
        .name
        .parse::<usize>()
        .ok()
        .filter(|digit| (1..=count).contains(digit));
    match (key.name, setup.step) {
        ("enter", _) => Some(SetupAction::Update(SetupMsg::Next)),
        ("escape", Step::Workspaces) => Some(SetupAction::Quit),
        ("escape" | "left", Step::Ai) => Some(SetupAction::Update(SetupMsg::Back)),
        ("a", Step::Workspaces) => Some(SetupAction::PickFolders),
        (_, Step::Workspaces) => digit.map(|n| SetupAction::Update(SetupMsg::ToggleFolder(n - 1))),
        (_, Step::Ai) => digit.map(|n| SetupAction::Update(SetupMsg::ToggleSource(n - 1))),
    }
}

impl Render for HudWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.weak_entity();
        let width = f32::from(window.viewport_size().width);
        let kit = Kit {
            palette: Palette::new(system_appearance(window)),
            language: self.environment.system_language,
        };
        let on_setup: SetupDispatch = {
            let view = view.clone();
            Rc::new(move |action, window, cx| {
                view.update(cx, |this, cx| this.on_setup_action(action, window, cx))
                    .ok();
            })
        };
        let (content, palette): (AnyElement, Palette) = match &self.screen {
            Screen::Main(model) => {
                let ui = self.ui(model, width, &view);
                (shell::window(&ui).into_any_element(), ui.palette)
            }
            Screen::Setup(setup) => (
                setup_view::view(&kit, setup, &on_setup).into_any_element(),
                kit.palette,
            ),
            Screen::Starting => (setup_view::starting(&kit).into_any_element(), kit.palette),
            Screen::Failed(reason) => (
                setup_view::failed(&kit, reason, &on_setup).into_any_element(),
                kit.palette,
            ),
        };
        let open = |section: Section| {
            move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.on_menu(Msg::Open(section), window, cx);
            }
        };
        macro_rules! opens {
            ($action:ty, $section:expr) => {{
                let open = open($section);
                cx.listener(move |this, _: &$action, window, cx| open(this, window, cx))
            }};
        }
        div()
            .size_full()
            .track_focus(&self.focus)
            .font_family(SANS)
            .text_size(px(14.))
            .line_height(gpui::relative(1.4))
            .text_color(palette.ink)
            .on_key_down(cx.listener(Self::on_key))
            .on_action(cx.listener(|this, _: &Quit, window, cx| this.request_quit(window, cx)))
            .on_action(
                cx.listener(|this, _: &CloseWindow, window, cx| this.request_quit(window, cx)),
            )
            .on_action(cx.listener(|this, _: &Refresh, window, cx| {
                this.on_menu(Msg::Refresh, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Find, window, cx| {
                this.on_menu(Msg::StartSearch, window, cx);
            }))
            .on_action(cx.listener(|this, _: &Paste, window, cx| this.paste(window, cx)))
            .on_action(cx.listener(|this, _: &ShowKeys, window, cx| {
                this.on_menu(Msg::ShowHelp, window, cx);
            }))
            .on_action(opens!(ShowOverview, Section::Overview))
            .on_action(opens!(ShowWorkspaces, Section::Workspaces))
            .on_action(opens!(ShowUpdates, Section::Updates))
            .on_action(opens!(ShowAi, Section::Ai))
            .on_action(opens!(ShowLog, Section::Log))
            .on_action(opens!(ShowSettings, Section::Settings))
            .child(content)
    }
}
