//! State, messages and logic of the shell (the drawing lives in `view/`).
//!
//! Focus: everything that can be picked on screen is a [`Target`]. Keyboard
//! and controller move through a grid of targets ([`App::grid`], one per
//! context: dialog, game menu, palette editor or the rail's screen) and the
//! mouse sends the same target on a click. So each action lives in one place
//! ([`App::activate`]). Without focus (`cursor` empty) nothing is outlined:
//! that's mouse mode, and the first direction moves focus to the screen's
//! default target.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyconsole_winhost::online::{self, Link, Mode, Online};
use iced::futures::channel::{mpsc, oneshot};
use iced::futures::{SinkExt, Stream};
use iced::keyboard::key::{Code, Physical};
use iced::widget::image;
use iced::{Element, Event, Subscription, Task, Theme, event, keyboard, window};

use crate::catalog::{self, Core};
use crate::core_options::{self, Choices, CoreOption};
use crate::i18n::{Lang, Strings};
use crate::input::{self, Repeat, button};
use crate::keymap::{self, Capture};
use crate::library::{self, Added, Game, Library};
use crate::pause;
use crate::session::{self, Feed, Session};
use crate::settings::Settings;
use crate::speed::{self, SPEEDS};
use crate::states;
use crate::theme::{self, Colors, Palette, Slot};
use crate::{cover, paths, store, style, view};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Screen {
    Library,
    Cores,
    Theme,
    /// Language and game keys (see `crate::settings`).
    Settings,
}

pub const SCREENS: [Screen; 4] = [Screen::Library, Screen::Cores, Screen::Theme, Screen::Settings];

/// The language choices in Options, in screen order: `None` follows Windows.
pub const LANGUAGES: [Option<Lang>; 3] = [None, Some(Lang::En), Some(Lang::Pt)];

/// Game menu items, in screen order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MenuItem {
    Continue,
    SaveState,
    LoadState,
    SwitchCore,
    /// Fast forward or slow motion (see `crate::speed`).
    Speed,
    /// The core's own options (see `crate::core_options`).
    CoreOptions,
    /// Plays with a phone or another PC (see `anyconsole_winhost::online`).
    Online,
    Reset,
    Exit,
}

pub const MENU: [MenuItem; 9] = [
    MenuItem::Continue,
    MenuItem::SaveState,
    MenuItem::LoadState,
    MenuItem::SwitchCore,
    MenuItem::Speed,
    MenuItem::CoreOptions,
    MenuItem::Online,
    MenuItem::Reset,
    MenuItem::Exit,
];

impl MenuItem {
    pub fn label(self, t: &Strings) -> &'static str {
        match self {
            MenuItem::Continue => t.menu_resume,
            MenuItem::SaveState => t.menu_save,
            MenuItem::LoadState => t.menu_load,
            MenuItem::SwitchCore => t.menu_switch_core,
            MenuItem::Speed => t.menu_speed,
            MenuItem::CoreOptions => t.menu_core_options,
            MenuItem::Online => t.menu_online,
            MenuItem::Reset => t.menu_reset,
            MenuItem::Exit => t.menu_exit,
        }
    }

    /// Items that open a row to the right (slots, cores, speeds...).
    fn expands(self) -> bool {
        matches!(self, MenuItem::SaveState | MenuItem::LoadState | MenuItem::SwitchCore | MenuItem::Speed | MenuItem::CoreOptions | MenuItem::Online)
    }
}

/// A row of the Games screen. A game can be in more than one (recent,
/// favorites and its console's), so a tile's target says which row it's in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shelf {
    Recent,
    Favorites,
    /// Console id.
    Console(String),
    /// What the search field found.
    Results,
}

/// A row of games as the screen shows it.
pub struct Row<'a> {
    pub shelf: Shelf,
    pub name: String,
    pub games: Vec<&'a Game>,
}

/// Everything that can take focus or a click.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Rail(Screen),
    RailAdd,
    RailAddFolder,
    // Library
    /// The search field above the hero.
    Search,
    Play,
    Details,
    Tile(Shelf, PathBuf),
    AddGame,
    AddFolder,
    // Cores
    Rescan,
    OpenCoresFolder,
    ShowCore(&'static str),
    /// Downloads the core from the buildbot into the user's folder (see `store`).
    InstallCore(&'static str),
    // Theme
    ThemeMain,
    ThemeDelete,
    ThemeReset,
    Palette(String),
    NewPalette,
    // Options
    Language(Option<Lang>),
    /// One of `keymap::BUTTONS`, by index: A or a click waits for its new key.
    GameKey(usize),
    /// Gives every game button its default key back.
    KeysReset,
    // Palette editor
    EditorName,
    EditorSlot(Slot),
    Hue,
    Saturation,
    Brightness,
    Hex,
    EditorSave,
    EditorCancel,
    // Game menu
    Menu(MenuItem),
    StateSlot(usize),
    SwitchCore(&'static str),
    /// One of the [`SPEEDS`], by index.
    Speed(usize),
    /// "Restore defaults" on the core options page.
    OptionsReset,
    /// One of the core's options ([`Running::options`]), by index: A or a click picks the
    /// next value, left and right step through them.
    CoreOption(usize),
    // Online play (the game menu's "Jogar online" row)
    NetHost,
    NetJoin,
    NetStop,
    // Dialogs
    DialogCore(&'static str),
    /// Adds the game to the favorites, or takes it out.
    DialogFavorite,
    DialogPlay,
    DialogRemove,
    DialogClose,
    DeleteYes,
    DeleteNo,
}

/// A running game.
pub struct Running {
    pub session: Option<Session>,
    pub game: Game,
    pub frame: Option<image::Handle>,
    pub feed: FeedKey,
    /// When the menu was opened (for the animation).
    pub menu: Option<Instant>,
    /// Menu item whose row is open to the right.
    pub expanded: Option<MenuItem>,
    pub slots: Vec<states::Slot>,
    /// Occupied slot waiting for the second A to be overwritten.
    pub confirm_slot: Option<usize>,
    pub notice: Option<String>,
    /// Playing with another device (or waiting for one).
    pub online: Option<Online>,
    /// The speed picked in the menu (1 when the game opens).
    pub speed: f32,
    /// The fast-forward key is held.
    pub fast: bool,
    /// The speed the corehost runs at now (the corner shows it when it isn't 1).
    pub speed_now: f32,
    /// The core file the game runs with (`mgba_libretro`): its options are saved under it.
    pub core: String,
    /// The options the core declared, read when the menu's page opens.
    pub options: Vec<CoreOption>,
    /// The corehost was told to pause (see [`pause::wanted`]).
    pub paused_now: bool,
}

impl Running {
    /// Playing online right now (see [`speed::online`]).
    pub fn online_now(&self) -> bool {
        speed::online(self.online.is_some(), self.online.as_ref().is_some_and(|o| o.status().ended))
    }

    /// The core's options changed: when online, the other device gets the whole list again and
    /// both compare again. Read back from the core, which may not have taken a value as asked;
    /// without an answer, what the menu shows.
    fn share_options(&mut self) {
        let Some(online) = self.online.as_ref().filter(|o| !o.status().ended) else { return };
        let options = self.session.as_mut().and_then(|s| s.get_options().ok()).unwrap_or_else(|| self.options.clone());
        online.set_options(options.into_iter().map(|o| (o.key, o.value)).collect());
    }
}

/// Palette editor. The controls use the current theme; only the preview uses
/// the draft, so a bad palette never makes the editor unreadable.
pub struct Editor {
    /// Empty: new palette.
    pub id: String,
    pub draft: Palette,
    pub name: String,
    pub default_name: String,
    pub slot: Slot,
    /// Hue/saturation kept separately: on a gray the color alone doesn't say
    /// what the hue was, and it would jump to red when changing brightness.
    pub hsv: [f32; 3],
    pub hex: String,
}

impl Editor {
    fn new(id: String, draft: Palette, name: String, default_name: String) -> Editor {
        let slot = Slot::Accent;
        let c = draft.get(slot);
        Editor { id, hsv: theme::to_hsv(c), hex: hex6(c), draft, name, default_name, slot }
    }

    fn select(&mut self, slot: Slot) {
        self.slot = slot;
        let c = self.draft.get(slot);
        self.hsv = theme::to_hsv(c);
        self.hex = hex6(c);
    }

    fn set_hsv(&mut self, hsv: [f32; 3]) {
        self.hsv = [hsv[0].clamp(0.0, 360.0), hsv[1].clamp(0.0, 1.0), hsv[2].clamp(0.0, 1.0)];
        let c = theme::from_hsv(self.hsv[0], self.hsv[1], self.hsv[2]);
        self.draft = self.draft.clone().with(self.slot, c);
        self.hex = hex6(c);
    }

    fn set_hex(&mut self, input: &str) {
        let clean: String = input.chars().filter(char::is_ascii_hexdigit).take(6).collect::<String>().to_uppercase();
        if clean.len() == 6
            && let Some(c) = theme::parse_hex(&clean)
        {
            self.hsv = theme::to_hsv(c);
            self.draft = self.draft.clone().with(self.slot, c);
        }
        self.hex = clean;
    }

    pub fn can_save(&self) -> bool {
        !theme::issues(&self.draft).iter().any(|i| i.blocks_save())
    }
}

fn hex6(c: theme::Rgb) -> String {
    theme::to_hex(c)[1..].to_string()
}

pub enum Dialog {
    Details(PathBuf),
    DeletePalette(String),
}

pub struct App {
    /// The interface's texts, in the language picked at start.
    pub t: &'static Strings,
    pub store: theme::Store,
    pub colors: Colors,
    pub cores: Vec<Core>,
    pub corehost: Option<PathBuf>,
    pub library: Library,
    pub covers: HashMap<String, image::Handle>,
    pub screen: Screen,
    pub screen_at: Instant,
    /// Hero game (the last one focused, or the last one played).
    pub selected: Option<PathBuf>,
    /// Game that was in the hero before the switch (cross-fade).
    pub hero_prev: Option<PathBuf>,
    pub hero_at: Instant,
    /// Target focused by keyboard/controller. `None`: mouse mode.
    pub cursor: Option<Target>,
    pub running: Option<Running>,
    /// Opening a game (the corehost loading).
    pub starting: Option<PathBuf>,
    /// Game open in an external emulator (the shell waits for it to close).
    pub external: Option<PathBuf>,
    pub toast: Option<String>,
    toast_until: Instant,
    pub editor: Option<Editor>,
    pub dialog: Option<Dialog>,
    pub fullscreen: bool,
    /// Time of the last update; `view` animates from it.
    pub now: Instant,
    pub input: Arc<input::Shared>,
    next_feed: u64,
    /// Cores downloading now (catalog `file`).
    pub installing: Vec<&'static str>,
    /// What was typed in the online menu's address field.
    pub net_addr: String,
    /// What was typed in the Games screen's search field. Not blank: the
    /// screen shows only the results.
    pub query: String,
    /// The hero game when the search started, back when it's cleared.
    search_from: Option<PathBuf>,
    /// The core options the user picked, per core.
    pub choices: Choices,
    /// Where they're saved (`None` in the tests: no disk).
    choices_file: Option<PathBuf>,
    /// What Options keeps: the language picked and the game keys.
    pub settings: Settings,
    /// Where it's saved (`None` in the tests: no disk).
    settings_file: Option<PathBuf>,
    /// The game button (`keymap::BUTTONS` index) waiting for its new key.
    pub waiting_key: Option<usize>,
}

#[derive(Clone)]
pub enum Message {
    /// Mouse click on a target.
    Click(Target),
    /// The game opened (or not), with the core file it opened with.
    Started(PathBuf, &'static str, Once<Result<Session, String>>),
    /// The external emulator closed (with the exit code, if any).
    ExternalExited(PathBuf, &'static str, Option<i32>),
    Frame(image::Handle),
    FeedEnded,
    Event(Event, event::Status),
    /// From the controller thread: buttons pressed now (it's also the clock).
    Pad(u32),
    Picked(Vec<PathBuf>),
    /// Games found in a chosen folder (`None`: the picker was cancelled).
    FolderScanned(Option<Vec<PathBuf>>),
    EditorName(String),
    EditorHex(String),
    /// Typing in the online menu's address field.
    NetAddr(String),
    /// Typing in the Games screen's search field.
    Query(String),
    Hue(f32),
    Saturation(f32),
    Brightness(f32),
    /// Click outside the dialog.
    CloseDialog,
    /// A core download finished (with the DLL path or the error).
    CoreInstalled(&'static str, Result<PathBuf, String>),
}

/// A value that isn't `Clone` (the session) inside a message, which iced
/// requires to be `Clone`: whoever handles it first takes it.
pub struct Once<T>(Arc<Mutex<Option<T>>>);

impl<T> Clone for Once<T> {
    fn clone(&self) -> Self {
        Once(self.0.clone())
    }
}

impl<T> Once<T> {
    pub fn new(v: T) -> Self {
        Once(Arc::new(Mutex::new(Some(v))))
    }

    pub fn take(&self) -> Option<T> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}

/// Key of a game's frame subscription: the region and the event are kept
/// here until the thread takes them.
#[derive(Clone)]
pub struct FeedKey {
    id: u64,
    slot: Arc<Mutex<Option<Feed>>>,
    stop: Arc<AtomicBool>,
}

impl Hash for FeedKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}

/// 16:9 size of the generated covers, in pixels (2x the tile, to stay sharp).
const COVER_PX: (u32, u32) = (352, 198);

/// Animation durations (docs/design.md, "Motion").
pub const HERO_FADE: Duration = Duration::from_millis(220);
pub const SCREEN_FADE: Duration = Duration::from_millis(180);
pub const MENU_OPEN: Duration = Duration::from_millis(200);
const TOAST_FOR: Duration = Duration::from_secs(4);
/// Controller step on the color bars (1/120 of hue, 1% of S and V).
const HUE_STEP: f32 = 3.0;
const SV_STEP: f32 = 0.01;

/// Progress from 0 to 1 of an animation that started at `at`.
pub fn progress(now: Instant, at: Instant, d: Duration) -> f32 {
    (now.saturating_duration_since(at).as_secs_f32() / d.as_secs_f32()).clamp(0.0, 1.0)
}

pub fn text_input_id(t: &Target) -> &'static str {
    match t {
        Target::Hex => "editor-hex",
        Target::Search => "library-search",
        _ => "editor-name",
    }
}

impl App {
    /// Cores in the order of the cores screen: installed first, in table order.
    pub fn core_order(&self) -> Vec<&'static catalog::CoreSpec> {
        let mut specs: Vec<&'static catalog::CoreSpec> = catalog::CORES.iter().collect();
        specs.sort_by_key(|s| !self.cores.iter().any(|k| k.file == s.file));
        specs
    }

    pub fn new() -> (App, Task<Message>) {
        let input = Arc::new(input::Shared::default());
        let shared = input.clone();
        let _ = std::thread::Builder::new().name("controles".into()).spawn(move || input::run(shared));
        let settings_file = paths::settings_file();
        let settings = Settings::load(&settings_file);
        let mut app = App::with(
            Lang::from_env(settings.language).strings(),
            theme::Store::load(&paths::theme_file()),
            catalog::scan(&paths::core_dirs(), &paths::emulator_dirs()),
            paths::corehost(),
            Library::load(&paths::library_file()),
            input,
        );
        let file = paths::core_options_file();
        app.choices = Choices::load(&file);
        app.choices_file = Some(file);
        app.settings = settings;
        app.settings_file = Some(settings_file);
        (app, Task::none())
    }

    pub fn with(t: &'static Strings, store: theme::Store, cores: Vec<Core>, corehost: Option<PathBuf>, library: Library, input: Arc<input::Shared>) -> App {
        let now = Instant::now();
        let long_ago = now.checked_sub(Duration::from_secs(10)).unwrap_or(now);
        let mut app = App {
            t,
            colors: theme::derive(&store.active),
            store,
            cores,
            corehost,
            library,
            covers: HashMap::new(),
            screen: Screen::Library,
            screen_at: long_ago,
            selected: None,
            hero_prev: None,
            hero_at: long_ago,
            cursor: None,
            running: None,
            starting: None,
            external: None,
            toast: None,
            toast_until: now,
            editor: None,
            dialog: None,
            fullscreen: false,
            now,
            input,
            next_feed: 0,
            installing: Vec::new(),
            net_addr: String::new(),
            query: String::new(),
            search_from: None,
            choices: Choices::default(),
            choices_file: None,
            settings: Settings::default(),
            settings_file: None,
            waiting_key: None,
        };
        app.refresh_covers();
        app.selected = app.library.featured().map(|g| g.path.clone());
        app
    }

    pub fn title(&self) -> String {
        match &self.running {
            Some(r) => format!("{} · AnyConsole", r.game.title),
            None => "AnyConsole".into(),
        }
    }

    pub fn theme(&self) -> Theme {
        style::iced_theme(&self.colors)
    }

    fn refresh_covers(&mut self) {
        for g in &self.library.games {
            self.covers.entry(g.title.clone()).or_insert_with(|| {
                image::Handle::from_rgba(COVER_PX.0, COVER_PX.1, cover::render(&g.title, COVER_PX.0, COVER_PX.1))
            });
        }
    }

    fn save_library(&mut self) {
        if let Err(e) = self.library.save(&paths::library_file()) {
            self.show((self.t.library_save_failed)(&e.to_string()));
        }
    }

    fn save_theme(&mut self) {
        self.colors = theme::derive(&self.store.active);
        if let Err(e) = self.store.save(&paths::theme_file()) {
            self.show((self.t.theme_save_failed)(&e.to_string()));
        }
    }

    pub fn show(&mut self, msg: impl Into<String>) {
        self.toast = Some(msg.into());
        self.toast_until = self.now + TOAST_FOR;
    }

    pub fn game(&self, path: &PathBuf) -> Option<&Game> {
        self.library.games.iter().find(|g| &g.path == path)
    }

    /// Full name of a console, for the screen.
    pub fn console_full(&self, id: &str) -> &'static str {
        let info = catalog::console(id);
        if info.id == catalog::UNKNOWN_CONSOLE { self.t.other_console } else { info.full }
    }

    pub fn core_name<'a>(&'a self, file: &'a str) -> &'a str {
        self.cores.iter().find(|k| k.file == file).map(|k| k.name).or_else(|| catalog::CORES.iter().find(|s| s.file == file).map(|s| s.name)).unwrap_or(file)
    }

    /// Games in screen order (rows from top to bottom), for navigation. While
    /// searching, only the results (no row at all when nothing was found).
    pub fn rows(&self) -> Vec<Row<'_>> {
        let query = self.query.trim();
        if !query.is_empty() {
            let games = self.library.search(query);
            if games.is_empty() {
                return Vec::new();
            }
            return vec![Row { shelf: Shelf::Results, name: (self.t.row_results)(query), games }];
        }
        let mut rows = Vec::new();
        let recent = self.library.recent(10);
        if !recent.is_empty() {
            rows.push(Row { shelf: Shelf::Recent, name: self.t.row_recent.to_string(), games: recent });
        }
        let favorites = self.library.favorites();
        if !favorites.is_empty() {
            rows.push(Row { shelf: Shelf::Favorites, name: self.t.row_favorites.to_string(), games: favorites });
        }
        for (console, games) in self.library.by_console() {
            rows.push(Row { name: self.console_full(&console).to_string(), shelf: Shelf::Console(console), games });
        }
        rows
    }

    /// The hero game. While searching, only one among the results: the
    /// selected one if it is there, or else the first (none without results).
    pub fn featured(&self) -> Option<&Game> {
        let query = self.query.trim();
        if !query.is_empty() {
            let results = self.library.search(query);
            return self.selected.as_ref().and_then(|p| results.iter().find(|g| &g.path == p).copied()).or_else(|| results.first().copied());
        }
        self.selected.as_ref().and_then(|p| self.game(p)).or_else(|| self.library.featured())
    }

    pub fn focused(&self, t: &Target) -> bool {
        self.cursor.as_ref() == Some(t)
    }

    fn select(&mut self, path: PathBuf) {
        if self.selected.as_ref() != Some(&path) {
            self.hero_prev = self.selected.take();
            self.hero_at = self.now;
            self.selected = Some(path);
        }
    }

    fn set_screen(&mut self, s: Screen) {
        if self.screen != s {
            self.screen = s;
            self.screen_at = self.now;
        }
        self.editor = None;
        self.waiting_key = None;
    }

    // ---- focus ----

    /// Target grid of the current context, in rows as they appear on screen.
    pub fn grid(&self) -> Vec<Vec<Target>> {
        if let Some(d) = &self.dialog {
            return match d {
                Dialog::Details(p) => {
                    // The favorite button sits next to the title, on top.
                    let mut g = vec![vec![Target::DialogFavorite]];
                    if let Some(game) = self.game(p) {
                        let cands = catalog::candidates(&self.cores, &game.path);
                        if cands.len() > 1 {
                            g.push(cands.iter().map(|c| Target::DialogCore(c.file)).collect());
                        }
                    }
                    g.push(vec![Target::DialogPlay, Target::DialogRemove, Target::DialogClose]);
                    g
                }
                Dialog::DeletePalette(_) => vec![vec![Target::DeleteYes, Target::DeleteNo]],
            };
        }
        if let Some(r) = &self.running {
            if r.menu.is_none() {
                return Vec::new();
            }
            // Inside the core options page: its own column, which scrolls.
            if r.expanded == Some(MenuItem::CoreOptions) && matches!(self.cursor, Some(Target::OptionsReset | Target::CoreOption(_))) {
                return options_grid(r.options.len());
            }
            return MENU
                .iter()
                .map(|&m| {
                    let mut row = vec![Target::Menu(m)];
                    if r.expanded == Some(m) {
                        match m {
                            MenuItem::SwitchCore => {
                                row.extend(catalog::candidates(&self.cores, &r.game.path).iter().map(|c| Target::SwitchCore(c.file)))
                            }
                            MenuItem::Speed => row.extend((0..SPEEDS.len()).map(Target::Speed)),
                            // The way in: the first option, or the button when there are none.
                            MenuItem::CoreOptions => row.push(if r.options.is_empty() { Target::OptionsReset } else { Target::CoreOption(0) }),
                            MenuItem::Online => row.extend([Target::NetHost, Target::NetJoin, Target::NetStop]),
                            _ => row.extend((0..states::SLOTS).map(Target::StateSlot)),
                        }
                    }
                    row
                })
                .collect();
        }
        if self.editor.is_some() {
            return vec![
                vec![Target::EditorName],
                Slot::ALL.iter().map(|&s| Target::EditorSlot(s)).collect(),
                vec![Target::Hue],
                vec![Target::Saturation],
                vec![Target::Brightness],
                vec![Target::Hex],
                vec![Target::EditorSave, Target::EditorCancel],
            ];
        }
        match self.screen {
            Screen::Library => {
                if self.cores.is_empty() {
                    return vec![vec![Target::Rescan]];
                }
                if self.library.games.is_empty() {
                    return vec![vec![Target::AddGame, Target::AddFolder]];
                }
                let mut g = vec![vec![Target::Search]];
                if self.featured().is_some() {
                    g.push(vec![Target::Play, Target::Details]);
                }
                g.extend(self.rows().into_iter().map(|r| r.games.into_iter().map(|g| Target::Tile(r.shelf.clone(), g.path.clone())).collect()));
                g
            }
            Screen::Cores => {
                let mut g = vec![vec![Target::Rescan, Target::OpenCoresFolder]];
                // In screen order: installed (show file), then the ones to download.
                for spec in self.core_order() {
                    if self.cores.iter().any(|k| k.file == spec.file) {
                        g.push(vec![Target::ShowCore(spec.file)]);
                    } else if !self.installing.contains(&spec.file) {
                        g.push(vec![Target::InstallCore(spec.file)]);
                    }
                }
                g
            }
            Screen::Theme => {
                let mut actions = vec![Target::ThemeMain];
                if !self.store.active.is_preset() {
                    actions.push(Target::ThemeDelete);
                }
                if self.store.active.id != theme::presets()[0].id {
                    actions.push(Target::ThemeReset);
                }
                let mut yours = vec![Target::NewPalette];
                yours.extend(self.store.custom.iter().map(|p| Target::Palette(p.id.clone())));
                vec![actions, theme::presets().into_iter().map(|p| Target::Palette(p.id)).collect(), yours]
            }
            Screen::Settings => settings_grid(),
        }
    }

    fn rail_mode(&self) -> bool {
        self.dialog.is_none() && self.running.is_none() && self.editor.is_none()
    }

    fn set_cursor(&mut self, t: Target) -> Task<Message> {
        if let Target::Tile(_, p) = &t {
            self.select(p.clone());
        }
        // Away from the search field (also after a mouse click put the caret
        // there): it lets go of the keyboard, so Z, X, S, Q and W navigate again.
        let unfocus = if self.screen == Screen::Library && self.rail_mode() && t != Target::Search {
            // Focusing an id no widget has unfocuses every field.
            iced::widget::operation::focus("no-field")
        } else {
            Task::none()
        };
        if let Some(r) = &mut self.running {
            match &t {
                Target::Menu(m) if m.expands() => {
                    if r.expanded != Some(*m) {
                        r.expanded = Some(*m);
                        r.confirm_slot = None;
                        r.slots = states::slots(&r.game);
                        // The tests run without a corehost: the options are the ones they set.
                        if *m == MenuItem::CoreOptions
                            && let Some(s) = &mut r.session
                        {
                            r.options = s.get_options().unwrap_or_else(|e| {
                                r.notice = Some(e);
                                Vec::new()
                            });
                        }
                    }
                }
                Target::Menu(_) => {
                    r.expanded = None;
                    r.confirm_slot = None;
                }
                Target::StateSlot(i) if r.confirm_slot != Some(*i) => r.confirm_slot = None,
                _ => {}
            }
        }
        let task = match &t {
            Target::EditorName | Target::Hex | Target::Search => iced::widget::operation::focus(text_input_id(&t)),
            _ => Task::none(),
        };
        self.cursor = Some(t);
        Task::batch([unfocus, task, self.scroll_to_focus()])
    }

    /// Where the first direction lands: the screen's main button (on Games,
    /// Play, not the search field above it).
    fn home(&self, grid: &[Vec<Target>]) -> Target {
        if self.running.is_none() && self.editor.is_some() {
            return Target::EditorSlot(Slot::Accent);
        }
        if self.rail_mode() && grid.iter().flatten().any(|t| *t == Target::Play) {
            return Target::Play;
        }
        grid[0][0].clone()
    }

    /// Direction from keyboard or controller.
    fn nav(&mut self, dx: i32, dy: i32) -> Task<Message> {
        // Rail: up and down between screens; right goes back to the content.
        if self.rail_mode()
            && let Some(Target::Rail(_) | Target::RailAdd | Target::RailAddFolder) = &self.cursor
        {
            let items: Vec<Target> = SCREENS.iter().map(|&s| Target::Rail(s)).chain([Target::RailAdd, Target::RailAddFolder]).collect();
            let i = items.iter().position(|t| Some(t) == self.cursor.as_ref()).unwrap_or(0);
            if dx > 0 {
                let grid = self.grid();
                if grid.first().is_none_or(|r| r.is_empty()) {
                    return Task::none();
                }
                let home = self.home(&grid);
                return self.set_cursor(home);
            }
            if dy != 0 {
                let j = (i as i32 + dy).clamp(0, items.len() as i32 - 1) as usize;
                return self.set_cursor(items[j].clone());
            }
            return Task::none();
        }
        let grid = self.grid();
        if grid.is_empty() {
            return Task::none();
        }
        let pos = self.cursor.as_ref().and_then(|t| grid.iter().enumerate().find_map(|(r, row)| row.iter().position(|x| x == t).map(|c| (r, c))));
        let Some((r, c)) = pos else {
            // First direction: the default target (the main button).
            let home = self.home(&grid);
            return self.set_cursor(home);
        };
        // A core option: left/right step through its values.
        if dx != 0
            && let Some(Target::CoreOption(i)) = self.cursor
        {
            self.change_option(i, dx);
            return Task::none();
        }
        // Color bars: left/right change the value.
        if dx != 0
            && let (Some(ed), Some(t)) = (&mut self.editor, &self.cursor)
        {
            let [h, s, v] = ed.hsv;
            let d = dx as f32;
            match t {
                Target::Hue => return self.edit(|e| e.set_hsv([(h + d * HUE_STEP).rem_euclid(360.0), s, v])),
                Target::Saturation => return self.edit(|e| e.set_hsv([h, s + d * SV_STEP, v])),
                Target::Brightness => return self.edit(|e| e.set_hsv([h, s, v + d * SV_STEP])),
                _ => {}
            }
        }
        if dx != 0 {
            let nc = c as i32 + dx;
            if nc < 0 {
                if self.rail_mode() {
                    return self.set_cursor(Target::Rail(self.screen));
                }
                return Task::none();
            }
            let nc = (nc as usize).min(grid[r].len() - 1);
            return self.set_cursor(grid[r][nc].clone());
        }
        let nr = (r as i32 + dy).clamp(0, grid.len() as i32 - 1) as usize;
        if nr == r {
            return Task::none();
        }
        // From the middle of the rows up to the hero: lands on the main button.
        let nc = if self.screen == Screen::Library && self.running.is_none() && self.dialog.is_none() && grid[nr][0] == Target::Play {
            0
        } else {
            c.min(grid[nr].len() - 1)
        };
        self.set_cursor(grid[nr][nc].clone())
    }

    fn edit(&mut self, f: impl FnOnce(&mut Editor)) -> Task<Message> {
        if let Some(e) = &mut self.editor {
            f(e);
        }
        Task::none()
    }

    /// The focused row sits at the top of the list, and the focused tile stays
    /// at most in the row's third position. On the hero, scroll back to the top.
    fn scroll_to_focus(&self) -> Task<Message> {
        use iced::widget::operation::{AbsoluteOffset, RelativeOffset, scroll_to, snap_to};
        // Core options: the list goes as far down as the focus does, so the focused row is
        // always on screen, however tall the rows above it (long names take two lines).
        if let (Some(r), Some(t @ (Target::OptionsReset | Target::CoreOption(_)))) = (&self.running, &self.cursor) {
            return snap_to(view::OPTIONS_ID, RelativeOffset { x: None, y: Some(options_scroll(t, r.options.len())) });
        }
        if self.screen != Screen::Library || self.running.is_some() || self.dialog.is_some() {
            return Task::none();
        }
        match &self.cursor {
            Some(Target::Tile(shelf, f)) => {
                let rows = self.rows();
                let Some((r, c)) = rows.iter().position(|row| row.shelf == *shelf).and_then(|r| rows[r].games.iter().position(|g| &g.path == f).map(|c| (r, c)))
                else {
                    return Task::none();
                };
                Task::batch([
                    scroll_to(view::ROWS_ID, AbsoluteOffset { x: None, y: Some(r as f32 * view::ROW_HEIGHT) }),
                    scroll_to(view::row_id(r), AbsoluteOffset { x: Some(c.saturating_sub(2) as f32 * view::TILE_PITCH), y: None }),
                ])
            }
            Some(Target::Search | Target::Play | Target::Details) => scroll_to(view::ROWS_ID, AbsoluteOffset { x: None, y: Some(0.0) }),
            _ => Task::none(),
        }
    }

    /// The rows back at their start (the search changed what they hold).
    fn scroll_rows_to_start(&self) -> Task<Message> {
        use iced::widget::operation::{AbsoluteOffset, scroll_to};
        Task::batch([
            scroll_to(view::ROWS_ID, AbsoluteOffset { x: None, y: Some(0.0) }),
            scroll_to(view::row_id(0), AbsoluteOffset { x: Some(0.0), y: None }),
        ])
    }

    /// Ctrl+F: the search field of the Games screen, from any screen.
    fn find(&mut self) -> Task<Message> {
        if !self.rail_mode() || self.cores.is_empty() || self.library.games.is_empty() {
            return Task::none();
        }
        self.set_screen(Screen::Library);
        let task = self.set_cursor(Target::Search);
        Task::batch([task, iced::widget::operation::select_all(text_input_id(&Target::Search))])
    }

    /// Typing in the search. Starting one keeps the hero game; ending one
    /// brings it back.
    fn set_query(&mut self, q: String) -> Task<Message> {
        let was = !self.query.trim().is_empty();
        self.query = q;
        let is = !self.query.trim().is_empty();
        if !was && is {
            self.search_from = self.selected.clone();
        } else if was && !is && let Some(p) = self.search_from.take().filter(|p| self.game(p).is_some()) {
            self.selected = Some(p);
        }
        self.scroll_rows_to_start()
    }

    /// Esc or B with something typed in the search: the usual rows again.
    fn clear_search(&mut self) -> Task<Message> {
        let scroll = self.set_query(String::new());
        if matches!(self.cursor, Some(Target::Tile(Shelf::Results, _))) {
            self.cursor = Some(Target::Search);
        }
        // Esc took the keyboard away from the field: give it back, so the
        // next letters are typed rather than navigating.
        let focus = if self.focused(&Target::Search) { iced::widget::operation::focus(text_input_id(&Target::Search)) } else { Task::none() };
        Task::batch([scroll, focus])
    }

    // ---- actions ----

    /// What a target does. `kb`: came from keyboard/controller (focus follows).
    fn activate(&mut self, t: Target, kb: bool) -> Task<Message> {
        match t {
            Target::Rail(s) => {
                self.set_screen(s);
                self.cursor = kb.then_some(Target::Rail(s));
            }
            Target::RailAdd | Target::AddGame => return self.pick_files(),
            Target::RailAddFolder | Target::AddFolder => return self.pick_folder(),
            Target::Play => {
                if let Some(p) = self.featured().map(|g| g.path.clone()) {
                    return self.play(p);
                }
            }
            Target::Details => {
                if let Some(p) = self.featured().map(|g| g.path.clone()) {
                    return self.open_details(p, kb);
                }
            }
            Target::Search => {
                // Enter with something typed: on to the first result.
                let first = self.rows().first().filter(|r| r.shelf == Shelf::Results).and_then(|r| r.games.first()).map(|g| g.path.clone());
                if kb && let Some(p) = first {
                    return self.set_cursor(Target::Tile(Shelf::Results, p));
                }
                return iced::widget::operation::focus(text_input_id(&Target::Search));
            }
            Target::Tile(_, p) => {
                // Mouse: the first click focuses, the second plays.
                if kb || self.selected.as_ref() == Some(&p) {
                    return self.play(p);
                }
                self.select(p);
            }
            Target::Rescan => {
                self.cores = catalog::scan(&paths::core_dirs(), &paths::emulator_dirs());
                self.corehost = paths::corehost();
                self.show((self.t.cores_found)(self.cores.len()));
            }
            Target::OpenCoresFolder => {
                let dir = paths::user_cores_dir();
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::process::Command::new("explorer").arg(&dir).spawn();
            }
            Target::InstallCore(file) => {
                if self.installing.contains(&file) {
                    return Task::none();
                }
                self.installing.push(file);
                let name = catalog::spec(file).map_or(file, |s| s.name);
                self.show((self.t.core_downloading)(name));
                let t = self.t;
                return Task::perform(
                    async move {
                        let (tx, rx) = oneshot::channel();
                        std::thread::spawn(move || {
                            let _ = tx.send(store::install(t, file, &paths::user_cores_dir(), &paths::data_dir()));
                        });
                        rx.await.unwrap_or_else(|_| Err(t.err_download_stopped.into()))
                    },
                    move |r| Message::CoreInstalled(file, r),
                );
            }
            Target::ShowCore(file) => {
                if let Some(c) = self.cores.iter().find(|c| c.file == file) {
                    let _ = std::process::Command::new("explorer").arg(format!("/select,{}", c.path.display())).spawn();
                }
            }
            Target::ThemeMain => {
                let p = self.store.active.clone();
                if p.is_preset() {
                    return self.open_editor(String::new(), p, kb);
                }
                return self.open_editor(p.id.clone(), p, kb);
            }
            Target::ThemeDelete => {
                if !self.store.active.is_preset() {
                    self.dialog = Some(Dialog::DeletePalette(self.store.active.id.clone()));
                    self.cursor = kb.then_some(Target::DeleteNo);
                }
            }
            Target::ThemeReset => {
                self.store.apply(&theme::presets()[0].id);
                self.save_theme();
                if kb {
                    self.cursor = Some(Target::ThemeMain);
                }
            }
            Target::Palette(id) => {
                if self.store.apply(&id) {
                    self.save_theme();
                }
            }
            Target::NewPalette => {
                let p = self.store.active.clone();
                return self.open_editor(String::new(), p, kb);
            }
            Target::Language(choice) => {
                self.settings.language = choice;
                self.t = Lang::chosen(choice).strings();
                self.save_settings();
            }
            Target::GameKey(i) => {
                if i < keymap::BUTTONS.len() {
                    self.waiting_key = Some(i);
                }
            }
            Target::KeysReset => {
                self.waiting_key = None;
                if self.settings.keys.reset() {
                    self.save_settings();
                }
                self.show(self.t.keys_reset_done);
            }
            Target::EditorSlot(s) => return self.edit(|e| e.select(s)),
            Target::EditorName | Target::Hex => return iced::widget::operation::focus(text_input_id(&t)),
            Target::Hue | Target::Saturation | Target::Brightness => {}
            Target::EditorSave => return self.save_editor(),
            Target::EditorCancel => self.close_editor(),
            Target::Menu(m) => return self.menu_action(m, kb),
            Target::StateSlot(i) => self.slot_action(i),
            Target::SwitchCore(file) => return self.switch_core(file),
            Target::Speed(i) => self.pick_speed(i),
            Target::OptionsReset => self.reset_options(),
            Target::CoreOption(i) => self.change_option(i, 1),
            Target::NetHost => self.net_start(true),
            Target::NetJoin => self.net_start(false),
            Target::NetStop => self.net_stop(),
            Target::DialogCore(file) => {
                if let Some(Dialog::Details(p)) = &self.dialog {
                    let p = p.clone();
                    if let Some(g) = self.library.games.iter_mut().find(|g| g.path == p) {
                        g.core = file.to_string();
                    }
                    self.save_library();
                }
            }
            Target::DialogFavorite => {
                if let Some(Dialog::Details(p)) = &self.dialog {
                    let p = p.clone();
                    let on = self.game(&p).is_some_and(|g| !g.favorite);
                    self.library.set_favorite(&p, on);
                    self.save_library();
                }
            }
            Target::DialogPlay => {
                if let Some(Dialog::Details(p)) = self.dialog.take() {
                    self.cursor = None;
                    return self.play(p);
                }
            }
            Target::DialogRemove => {
                if let Some(Dialog::Details(p)) = self.dialog.take() {
                    let title = self.game(&p).map(|g| g.title.clone()).unwrap_or_default();
                    self.library.remove(&p);
                    self.save_library();
                    if self.selected.as_ref() == Some(&p) {
                        self.selected = self.library.featured().map(|g| g.path.clone());
                    }
                    self.cursor = (kb && !self.library.games.is_empty()).then_some(Target::Play);
                    self.show((self.t.game_removed)(&title));
                }
            }
            Target::DialogClose => self.close_dialog(),
            Target::DeleteYes => {
                if let Some(Dialog::DeletePalette(id)) = self.dialog.take() {
                    let name = self.store.custom.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default();
                    self.store.delete(&id);
                    self.save_theme();
                    self.cursor = kb.then_some(Target::ThemeMain);
                    self.show((self.t.palette_deleted)(&name));
                }
            }
            Target::DeleteNo => self.close_dialog(),
        }
        Task::none()
    }

    fn pick_files(&self) -> Task<Message> {
        let exts = catalog::extensions(&self.cores);
        let t = self.t;
        Task::perform(
            async move {
                let mut dialog = rfd::AsyncFileDialog::new().set_title(t.pick_games_title);
                if !exts.is_empty() {
                    dialog = dialog.add_filter(t.pick_games_filter, &exts);
                }
                dialog.pick_files().await.unwrap_or_default().into_iter().map(|f| f.path().to_path_buf()).collect()
            },
            Message::Picked,
        )
    }

    /// Picks a folder and looks for games in it and its subfolders (off the
    /// UI thread: a big folder takes a while).
    fn pick_folder(&self) -> Task<Message> {
        let cores = self.cores.clone();
        let t = self.t;
        Task::perform(
            async move {
                let dir = rfd::AsyncFileDialog::new().set_title(t.pick_folder_title).pick_folder().await?;
                Some(library::games_in(dir.path(), &cores))
            },
            Message::FolderScanned,
        )
    }

    fn open_details(&mut self, p: PathBuf, kb: bool) -> Task<Message> {
        self.dialog = Some(Dialog::Details(p));
        self.cursor = kb.then_some(Target::DialogPlay);
        Task::none()
    }

    fn close_dialog(&mut self) {
        let back = match self.dialog.take() {
            Some(Dialog::Details(_)) => Target::Details,
            Some(Dialog::DeletePalette(_)) => Target::ThemeMain,
            None => return,
        };
        if self.cursor.is_some() {
            self.cursor = Some(back);
        }
    }

    fn open_editor(&mut self, id: String, from: Palette, kb: bool) -> Task<Message> {
        let default_name = self.store.default_name(self.t);
        let name = if id.is_empty() { String::new() } else { from.name.clone() };
        self.editor = Some(Editor::new(id, from, name, default_name));
        self.cursor = kb.then_some(Target::EditorSlot(Slot::Accent));
        Task::none()
    }

    fn close_editor(&mut self) {
        if self.editor.take().is_some() && self.cursor.is_some() {
            self.cursor = Some(Target::ThemeMain);
        }
    }

    fn save_editor(&mut self) -> Task<Message> {
        let Some(e) = &self.editor else { return Task::none() };
        if !e.can_save() {
            return Task::none();
        }
        let name = if e.name.trim().is_empty() { e.default_name.clone() } else { e.name.trim().to_string() };
        let p = Palette { id: e.id.clone(), name: name.clone(), ..e.draft.clone() };
        self.store.put(p);
        self.save_theme();
        self.close_editor();
        self.show((self.t.palette_saved)(&name));
        Task::none()
    }

    fn core_for(&self, game: &Game) -> Option<Core> {
        // The saved core, if it still exists; otherwise the best one for the extension.
        self.cores
            .iter()
            .find(|c| c.file == game.core)
            .cloned()
            .or_else(|| catalog::match_core(&self.cores, &game.path).map(|(c, _)| c.clone()))
    }

    fn play(&mut self, path: PathBuf) -> Task<Message> {
        if self.running.is_some() || self.starting.is_some() {
            return Task::none();
        }
        if self.external.is_some() {
            self.show(self.t.close_emulator_first);
            return Task::none();
        }
        let Some(game) = self.game(&path).cloned() else { return Task::none() };
        if !game.path.is_file() {
            self.show((self.t.file_not_found)(&game.path.display().to_string()));
            return Task::none();
        }
        let Some(core) = self.core_for(&game) else {
            self.show((self.t.no_core_opens)(&format!(".{}", catalog::extension(&game.path))));
            return Task::none();
        };
        if let Some(args) = catalog::launch_args(core.file) {
            return self.play_external(path, &core, args);
        }
        let Some(corehost) = self.corehost.clone() else {
            self.show(self.t.corehost_missing);
            return Task::none();
        };
        self.starting = Some(path.clone());
        let rom = game.path.clone();
        let t = self.t;
        let file = core.file;
        let options = self.start_options(file);
        Task::perform(
            async move {
                // The load can take a while (the core reads the ROM): on a separate thread.
                let (tx, rx) = oneshot::channel();
                std::thread::spawn(move || {
                    let (save, system) = (paths::save_dir(), paths::system_dir());
                    let r = Session::start(
                        session::Paths {
                            corehost: &corehost,
                            core: &core.path,
                            save_dir: &save,
                            system_dir: &system,
                            options: &options,
                        },
                        &rom,
                        t,
                    );
                    let _ = tx.send(r);
                });
                rx.await.unwrap_or_else(|_| Err(t.err_core_crashed_opening.into()))
            },
            move |r| Message::Started(path.clone(), file, Once::new(r)),
        )
    }

    /// Opens the game in an external emulator and waits for it to close on a thread.
    fn play_external(&mut self, path: PathBuf, core: &Core, args: &[&str]) -> Task<Message> {
        let game_path = self.game(&path).map(|g| g.path.clone()).unwrap_or_else(|| path.clone());
        let mut child = match catalog::external_command(&core.path, args, &game_path).spawn() {
            Ok(c) => c,
            Err(e) => {
                self.show((self.t.external_failed)(core.name, &e.to_string()));
                return Task::none();
            }
        };
        self.library.played(&path);
        self.save_library();
        self.external = Some(path.clone());
        self.show((self.t.external_playing)(core.name));
        let name = core.name;
        Task::perform(
            async move {
                let (tx, rx) = oneshot::channel();
                std::thread::spawn(move || {
                    let _ = tx.send(child.wait().ok().and_then(|s| s.code()));
                });
                rx.await.ok().flatten()
            },
            move |code| Message::ExternalExited(path.clone(), name, code),
        )
    }

    fn started(&mut self, path: PathBuf, core: &str, result: Result<Session, String>) {
        self.starting = None;
        let mut session = match result {
            Ok(s) => s,
            Err(e) => {
                self.show((self.t.game_open_failed)(&e));
                return;
            }
        };
        let Some(game) = self.game(&path).cloned() else { return };
        self.library.played(&path);
        self.save_library();
        self.next_feed += 1;
        let feed = FeedKey { id: self.next_feed, slot: Arc::new(Mutex::new(session.take_feed())), stop: Arc::new(AtomicBool::new(false)) };
        self.input.keyboard.store(0, Ordering::Relaxed);
        self.input.paused.store(false, Ordering::Relaxed);
        self.input.menu.store(false, Ordering::Relaxed);
        *self.input.channel.lock().unwrap_or_else(|e| e.into_inner()) = Some(session.channel());
        self.dialog = None;
        self.cursor = None;
        self.running = Some(Running {
            session: Some(session),
            game,
            frame: None,
            feed,
            menu: None,
            expanded: None,
            slots: Vec::new(),
            confirm_slot: None,
            notice: None,
            online: None,
            speed: 1.0,
            fast: false,
            speed_now: 1.0,
            core: core.to_string(),
            options: Vec::new(),
            paused_now: false,
        });
    }

    fn stop_game(&mut self) {
        *self.input.channel.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.input.paused.store(false, Ordering::Relaxed);
        if let Some(mut r) = self.running.take() {
            r.feed.stop.store(true, Ordering::Relaxed);
            let online = r.online.take();
            if let Some(s) = r.session.take() {
                // `quit` writes the SRAM; on a thread so the window doesn't freeze.
                // The online thread goes first: it still talks to the core.
                std::thread::spawn(move || {
                    if let Some(o) = online {
                        o.stop();
                    }
                    s.quit();
                });
            }
            self.selected = Some(r.game.path);
        }
        self.cursor = None;
    }

    /// "Hospedar" (listens for the other device) or "Entrar" (connects to the typed address).
    /// The game goes back to running: the two start together once they have met.
    fn net_start(&mut self, host: bool) {
        let addr = self.net_addr.trim().to_string();
        let t = self.t;
        let Some(r) = &mut self.running else { return };
        if r.online.as_ref().is_some_and(|o| !o.status().ended) {
            r.notice = Some(t.online_already.into());
            return;
        }
        if !host && addr.is_empty() {
            r.notice = Some(t.online_need_address.into());
            return;
        }
        let Some(session) = &mut r.session else { return };
        let pipe = session.pipe();
        // The options in effect now, for the other side to compare with. One that can't be
        // read only means nothing is compared.
        let options = session.get_options().unwrap_or_default().into_iter().map(|o| (o.key, o.value)).collect();
        let game = match online::fingerprint(&r.game.path) {
            Ok(g) => g,
            Err(e) => {
                r.notice = Some(format!("{}: {e}", r.game.path.display()));
                return;
            }
        };
        let mode = if host { Mode::Host { port: online::DEFAULT_PORT } } else { Mode::Join { addr } };
        // Compared only with another PC's, which runs the same builds.
        let core = format!("{}@{}", session.info.core, session.info.version);
        let link = Link {
            mode,
            game,
            name: "PC".into(),
            core,
            state_file: std::env::temp_dir().join("anyconsole-net-state.bin"),
            delay: None,
            window: online::DEFAULT_WINDOW,
            options,
        };
        r.online = Some(Online::start(link, pipe));
        r.notice = None;
        self.apply_speed();
        self.close_menu();
    }

    fn net_stop(&mut self) {
        let t = self.t;
        let Some(r) = &mut self.running else { return };
        match r.online.take() {
            Some(o) => {
                std::thread::spawn(move || o.stop());
                r.notice = Some(t.online_stopped.into());
            }
            None => r.notice = Some(t.online_not_playing.into()),
        }
        self.apply_speed();
    }

    /// A speed from the menu's row. Online it waits until the game is offline again.
    fn pick_speed(&mut self, i: usize) {
        let Some(r) = &mut self.running else { return };
        let Some(&s) = SPEEDS.get(i) else { return };
        r.speed = s;
        let online = r.online_now();
        self.apply_speed();
        if !online {
            self.close_menu();
        }
    }

    /// The fast-forward key went down or up.
    fn set_fast(&mut self, held: bool) {
        if let Some(r) = &mut self.running
            && r.fast != held
        {
            r.fast = held;
            self.apply_speed();
        }
    }

    /// Tells the corehost the speed the game should run at, when it changed.
    fn apply_speed(&mut self) {
        let Some(r) = &mut self.running else { return };
        let want = speed::effective(r.speed, r.fast, r.online_now());
        if want == r.speed_now {
            return;
        }
        // The tests run without a corehost: the speed only lives here.
        if r.session.as_mut().is_none_or(|s| s.set_speed(want).is_ok()) {
            r.speed_now = want;
        }
    }

    /// The options sent before `load` for a core: the catalog's, then what the user picked.
    fn start_options(&self, core: &str) -> Vec<(String, String)> {
        core_options::startup(catalog::spec(core).map_or(&[], |s| s.options), self.choices.of(core))
    }

    /// Moves a core option `d` values along: the core gets it now, and it's saved for the
    /// next time this core opens a game.
    fn change_option(&mut self, i: usize, d: i32) {
        let Some(r) = &mut self.running else { return };
        let Some(o) = r.options.get(i) else { return };
        let (key, value) = (o.key.clone(), o.step(d).to_string());
        if value == o.value {
            return;
        }
        if let Some(s) = &mut r.session
            && let Err(e) = s.set_option(&key, &value)
        {
            r.notice = Some(e);
            return;
        }
        r.options[i].value = value.clone();
        r.notice = None;
        r.share_options();
        self.choices.set(&r.core, &key, &value);
        self.save_choices();
    }

    /// "Restore defaults": the core's options go back to the catalog's values, or the core's
    /// own, now and on the next game.
    fn reset_options(&mut self) {
        let t = self.t;
        let Some(r) = &mut self.running else { return };
        let catalog = catalog::spec(&r.core).map_or(&[][..], |s| s.options);
        for o in &mut r.options {
            let want = o.default_value(catalog).to_string();
            if want == o.value {
                continue;
            }
            if let Some(s) = &mut r.session
                && let Err(e) = s.set_option(&o.key, &want)
            {
                r.notice = Some(e);
                // Those before it did change.
                r.share_options();
                return;
            }
            o.value = want;
        }
        r.share_options();
        r.notice = Some(t.core_options_reset_done.into());
        if self.choices.clear(&r.core) {
            self.save_choices();
        }
    }

    fn save_settings(&mut self) {
        if let Some(file) = &self.settings_file
            && let Err(e) = self.settings.save(file)
        {
            self.show((self.t.settings_save_failed)(&e.to_string()));
        }
    }

    /// A key pressed while Options waits for a game button's new key.
    fn capture_key(&mut self, i: usize, name: Option<&str>, alt: bool) {
        match name.map_or(Capture::Ignore, |n| keymap::capture(n, alt)) {
            Capture::Cancel => self.waiting_key = None,
            Capture::Reserved => self.show(self.t.key_reserved),
            Capture::Ignore => {}
            Capture::Key(key) => {
                self.waiting_key = None;
                self.settings.keys.assign(i, key);
                self.save_settings();
            }
        }
    }

    fn save_choices(&mut self) {
        if let Some(file) = &self.choices_file
            && let Err(e) = self.choices.save(file)
        {
            self.show((self.t.core_options_save_failed)(&e.to_string()));
        }
    }

    fn open_menu(&mut self) {
        let now = self.now;
        if let Some(r) = &mut self.running
            && r.menu.is_none()
        {
            self.input.paused.store(true, Ordering::Relaxed);
            r.menu = Some(now);
            r.expanded = None;
            r.confirm_slot = None;
            r.notice = None;
            self.cursor = Some(Target::Menu(MenuItem::Continue));
            self.apply_pause();
        }
    }

    /// Pauses or resumes the corehost when the menu or the online session changed.
    fn apply_pause(&mut self) {
        let Some(r) = &mut self.running else { return };
        let Some(paused) = pause::change(r.paused_now, r.menu.is_some(), r.online_now()) else { return };
        if let Some(s) = &mut r.session {
            let _ = if paused { s.pause() } else { s.resume() };
        }
        r.paused_now = paused;
    }

    fn close_menu(&mut self) {
        if let Some(r) = &mut self.running
            && r.menu.is_some()
        {
            r.menu = None;
            r.expanded = None;
            self.input.paused.store(false, Ordering::Relaxed);
            self.apply_pause();
        }
        self.cursor = None;
    }

    fn menu_action(&mut self, item: MenuItem, kb: bool) -> Task<Message> {
        match item {
            MenuItem::Continue => self.close_menu(),
            MenuItem::Exit => self.stop_game(),
            MenuItem::SaveState | MenuItem::LoadState | MenuItem::SwitchCore | MenuItem::Speed | MenuItem::CoreOptions | MenuItem::Online => {
                let task = self.set_cursor(Target::Menu(item));
                // A enters the row; the mouse only opens it (the click goes straight to the slot).
                if kb && let Some(first) = self.grid().iter().find(|r| r[0] == Target::Menu(item)).and_then(|r| r.get(1).cloned()) {
                    return Task::batch([task, self.set_cursor(first)]);
                }
                if !kb {
                    self.cursor = None;
                }
                return task;
            }
            MenuItem::Reset => {
                if let Some(s) = self.running.as_mut().and_then(|r| r.session.as_mut()) {
                    match s.reset() {
                        Ok(()) => {
                            self.close_menu();
                            self.show(self.t.game_reset);
                        }
                        Err(e) => self.running.as_mut().unwrap().notice = Some(e),
                    }
                }
            }
        }
        Task::none()
    }

    fn slot_action(&mut self, i: usize) {
        let t = self.t;
        let Some(r) = &mut self.running else { return };
        let Some(slot) = r.slots.get(i).cloned() else { return };
        let Some(s) = r.session.as_mut() else { return };
        match r.expanded {
            Some(MenuItem::SaveState) => {
                // Occupied slot: the first A asks, the second overwrites.
                if !slot.is_empty() && r.confirm_slot != Some(i) {
                    r.confirm_slot = Some(i);
                    return;
                }
                r.confirm_slot = None;
                if let Some(d) = slot.state.parent() {
                    let _ = std::fs::create_dir_all(d);
                }
                match s.save_state(&slot.state) {
                    Ok(()) => {
                        if let Some(f) = &r.frame {
                            let _ = states::write_thumb(&slot.thumb, f);
                        }
                        r.slots = states::slots(&r.game);
                        r.notice = Some((t.slot_saved)(i + 1));
                    }
                    Err(e) => r.notice = Some(e),
                }
            }
            Some(MenuItem::LoadState) => {
                if slot.is_empty() {
                    r.notice = Some((t.slot_is_empty)(i + 1));
                    return;
                }
                match s.load_state(&slot.state) {
                    Ok(()) => {
                        self.close_menu();
                        self.show((t.slot_loaded)(i + 1));
                    }
                    Err(e) => r.notice = Some(e),
                }
            }
            _ => {}
        }
    }

    /// Switching cores restarts the game (save states don't carry over between cores).
    fn switch_core(&mut self, file: &'static str) -> Task<Message> {
        let Some(r) = &self.running else { return Task::none() };
        if r.game.core == file {
            return Task::none();
        }
        let path = r.game.path.clone();
        if let Some(g) = self.library.games.iter_mut().find(|g| g.path == path) {
            g.core = file.to_string();
        }
        self.save_library();
        self.stop_game();
        self.show((self.t.opening_with)(self.core_name(file)));
        self.play(path)
    }

    fn add_files(&mut self, files: Vec<PathBuf>) {
        let (mut added, mut missing) = (0, Vec::new());
        let mut last = None;
        for f in files {
            match self.library.add(&self.cores, &f) {
                Added::New => {
                    added += 1;
                    last = Some(f);
                }
                Added::AlreadyThere => last = Some(f),
                Added::NoCore(ext) => missing.push(ext),
            }
        }
        if added > 0 {
            self.save_library();
            self.refresh_covers();
        }
        if let Some(p) = last {
            self.select(p);
            self.set_screen(Screen::Library);
        }
        missing.sort();
        missing.dedup();
        if !missing.is_empty() {
            let exts: Vec<String> = missing.iter().map(|e| format!(".{e}")).collect();
            self.show((self.t.no_core_opens)(&exts.join(", ")));
        } else if added > 1 {
            self.show((self.t.games_added)(added));
        }
    }

    fn back(&mut self) -> Task<Message> {
        if self.dialog.is_some() {
            self.close_dialog();
            return Task::none();
        }
        if let Some(r) = &self.running {
            if r.menu.is_some() {
                // Inside the slots/cores row: back to the menu item.
                if let (
                    Some(m),
                    Some(
                        Target::StateSlot(_)
                        | Target::SwitchCore(_)
                        | Target::Speed(_)
                        | Target::OptionsReset
                        | Target::CoreOption(_)
                        | Target::NetHost
                        | Target::NetJoin
                        | Target::NetStop,
                    ),
                ) =
                    (r.expanded, &self.cursor)
                {
                    self.cursor = Some(Target::Menu(m));
                    return Task::none();
                }
                self.close_menu();
            }
            return Task::none();
        }
        if self.editor.is_some() {
            self.close_editor();
            return Task::none();
        }
        if self.screen == Screen::Library && !self.query.is_empty() {
            return self.clear_search();
        }
        Task::none()
    }

    /// Y on the controller (S on the keyboard): tile details, palette editor.
    fn secondary(&mut self) -> Task<Message> {
        match self.cursor.clone() {
            Some(Target::Tile(_, p)) if self.rail_mode() => self.open_details(p, true),
            Some(Target::Play) if self.rail_mode() => self.activate(Target::Details, true),
            Some(Target::Palette(id)) if self.rail_mode() => {
                if let Some(p) = self.store.custom.iter().find(|p| p.id == id).cloned() {
                    return self.open_editor(p.id.clone(), p, true);
                }
                let p = theme::presets().into_iter().find(|p| p.id == id).unwrap_or_else(|| self.store.active.clone());
                self.open_editor(String::new(), p, true)
            }
            _ => Task::none(),
        }
    }

    /// L/R on the controller (Q/W): previous/next screen on the rail.
    fn cycle_screen(&mut self, d: i32) {
        if !self.rail_mode() {
            return;
        }
        let i = SCREENS.iter().position(|&s| s == self.screen).unwrap_or(0) as i32;
        let s = SCREENS[(i + d).rem_euclid(SCREENS.len() as i32) as usize];
        self.set_screen(s);
        if self.cursor.is_some() {
            self.cursor = Some(Target::Rail(s));
        }
    }

    fn confirm(&mut self) -> Task<Message> {
        match self.cursor.clone() {
            Some(t) => self.activate(t, true),
            // Enter after typing in a field the mouse clicked: as from the field.
            None if self.rail_mode() && self.screen == Screen::Library && !self.query.trim().is_empty() => self.activate(Target::Search, true),
            // Without focus, A acts like the first direction: shows where it is.
            None => self.nav(0, 0),
        }
    }

    fn toggle_fullscreen(&mut self) -> Task<Message> {
        self.fullscreen = !self.fullscreen;
        let mode = if self.fullscreen { window::Mode::Fullscreen } else { window::Mode::Windowed };
        window::oldest().and_then(move |id| window::set_mode(id, mode))
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        self.now = Instant::now();
        let task = match message {
            Message::Click(t) => {
                if self.dialog.is_none() || matches!(t, Target::DialogCore(_) | Target::DialogFavorite | Target::DialogPlay | Target::DialogRemove | Target::DialogClose | Target::DeleteYes | Target::DeleteNo) {
                    // The mouse hides the keyboard outline, except inside the
                    // game menu and dialogs (where there's always an active item).
                    if self.running.as_ref().is_none_or(|r| r.menu.is_none()) && self.dialog.is_none() {
                        self.cursor = None;
                    }
                    // A click anywhere stops waiting for a key (a click on a button waits for that one).
                    self.waiting_key = None;
                    self.activate(t, false)
                } else {
                    Task::none()
                }
            }
            Message::CoreInstalled(file, r) => {
                self.installing.retain(|f| *f != file);
                let name = catalog::spec(file).map_or(file, |s| s.name);
                match r {
                    Ok(_) => {
                        self.cores = catalog::scan(&paths::core_dirs(), &paths::emulator_dirs());
                        self.show((self.t.core_installed)(name));
                    }
                    Err(e) => self.show(format!("{name}: {e}")),
                }
                Task::none()
            }
            Message::Started(p, core, r) => {
                if let Some(r) = r.take() {
                    self.started(p, core, r);
                }
                Task::none()
            }
            Message::ExternalExited(p, name, code) => {
                self.external = None;
                self.selected = Some(p);
                match code {
                    Some(0) | None => {}
                    Some(c) => self.show((self.t.external_exit_code)(name, c)),
                }
                Task::none()
            }
            Message::Frame(h) => {
                if let Some(r) = &mut self.running {
                    r.frame = Some(h);
                }
                Task::none()
            }
            Message::FeedEnded => {
                // The frame thread only stops when the core dies or the game closes.
                if self.running.as_ref().is_some_and(|r| r.session.as_ref().is_some_and(Session::exited)) {
                    self.stop_game();
                    self.show(self.t.core_closed);
                }
                Task::none()
            }
            Message::Pad(pressed) => self.pad(pressed),
            Message::Event(e, status) => self.event(e, status),
            Message::Picked(files) => {
                self.add_files(files);
                Task::none()
            }
            Message::FolderScanned(None) => Task::none(),
            Message::FolderScanned(Some(files)) => {
                if files.is_empty() {
                    self.show(self.t.folder_empty);
                } else {
                    self.add_files(files);
                }
                Task::none()
            }
            Message::EditorName(s) => self.edit(|e| e.name = s.chars().take(32).collect()),
            Message::EditorHex(s) => self.edit(|e| e.set_hex(&s)),
            Message::NetAddr(s) => {
                self.net_addr = s.chars().filter(|c| !c.is_whitespace()).take(64).collect();
                Task::none()
            }
            Message::Query(s) => self.set_query(s.chars().take(64).collect()),
            Message::Hue(h) => self.edit(|e| e.set_hsv([h, e.hsv[1], e.hsv[2]])),
            Message::Saturation(v) => self.edit(|e| e.set_hsv([e.hsv[0], v, e.hsv[2]])),
            Message::Brightness(v) => self.edit(|e| e.set_hsv([e.hsv[0], e.hsv[1], v])),
            Message::CloseDialog => {
                self.close_dialog();
                Task::none()
            }
        };
        self.input.tick.store(self.animating(), Ordering::Relaxed);
        task
    }

    /// Some animation or notice in progress (the controller thread sends
    /// ticks at 60 Hz meanwhile; when idle, only every 250 ms).
    fn animating(&self) -> bool {
        let busy = |at: Instant, d: Duration| self.now.saturating_duration_since(at) < d;
        busy(self.hero_at, HERO_FADE)
            || busy(self.screen_at, SCREEN_FADE)
            || self.toast.is_some()
            || self.starting.is_some()
            || self.running.as_ref().and_then(|r| r.menu).is_some_and(|at| busy(at, MENU_OPEN))
    }

    /// Controller: navigates outside the game and in the menu; Select + Start opens the menu.
    fn pad(&mut self, pressed: u32) -> Task<Message> {
        if self.toast.is_some() && self.now >= self.toast_until {
            self.toast = None;
        }
        // An online session that ended by itself gives the menu's speed back,
        // and pauses the game if the menu is open.
        self.apply_speed();
        self.apply_pause();
        if let Some(r) = &self.running {
            if self.input.menu.swap(false, Ordering::Relaxed) && r.menu.is_none() {
                self.open_menu();
                return Task::none();
            }
            if r.menu.is_none() {
                if r.session.as_ref().is_some_and(Session::exited) {
                    self.stop_game();
                    self.show(self.t.core_closed);
                }
                return Task::none();
            }
        }
        if pressed == 0 {
            return Task::none();
        }
        // Waiting for a key: it comes from the keyboard, the controller can only cancel.
        if self.waiting_key.is_some() {
            if pressed & button("B") != 0 {
                self.waiting_key = None;
            }
            return Task::none();
        }
        let has = |b: &str| pressed & button(b) != 0;
        let mut tasks = Vec::new();
        for (name, dx, dy) in [("UP", 0, -1), ("DOWN", 0, 1), ("LEFT", -1, 0), ("RIGHT", 1, 0)] {
            if has(name) {
                tasks.push(self.nav(dx, dy));
            }
        }
        if has("L") {
            self.cycle_screen(-1);
        }
        if has("R") {
            self.cycle_screen(1);
        }
        if has("A") {
            tasks.push(self.confirm());
        }
        if has("Y") {
            tasks.push(self.secondary());
        }
        if has("B") {
            tasks.push(self.back());
        }
        Task::batch(tasks)
    }

    fn event(&mut self, e: Event, status: event::Status) -> Task<Message> {
        match e {
            Event::Keyboard(keyboard::Event::KeyPressed { physical_key, repeat, modifiers, .. }) => {
                let Physical::Code(code) = physical_key else { return Task::none() };
                if code == Code::F11 || (code == Code::Enter && modifiers.alt()) {
                    return if repeat { Task::none() } else { self.toggle_fullscreen() };
                }
                if let Some(i) = self.waiting_key {
                    if !repeat {
                        self.capture_key(i, input::key_name(&physical_key), modifiers.alt());
                    }
                    return Task::none();
                }
                if let Some(r) = &self.running
                    && r.menu.is_none()
                {
                    if code == Code::Escape {
                        self.open_menu();
                    } else if code == Code::Space {
                        self.set_fast(true);
                    } else if let Some(b) = input::key_button(&self.settings.keys, &physical_key) {
                        self.input.keyboard.fetch_or(b, Ordering::Relaxed);
                    }
                    return Task::none();
                }
                if code == Code::KeyF && modifiers.control() {
                    return if repeat { Task::none() } else { self.find() };
                }
                // A key a text field used (letters, left/right arrows) doesn't navigate.
                if status == event::Status::Captured && !matches!(code, Code::Escape | Code::ArrowUp | Code::ArrowDown | Code::Enter) {
                    return Task::none();
                }
                let arrow = matches!(code, Code::ArrowUp | Code::ArrowDown | Code::ArrowLeft | Code::ArrowRight);
                if repeat && !arrow {
                    return Task::none();
                }
                return match code {
                    Code::ArrowUp => self.nav(0, -1),
                    Code::ArrowDown => self.nav(0, 1),
                    Code::ArrowLeft => self.nav(-1, 0),
                    Code::ArrowRight => self.nav(1, 0),
                    Code::Enter | Code::NumpadEnter | Code::KeyZ | Code::Space => self.confirm(),
                    Code::Escape | Code::KeyX | Code::Backspace => self.back(),
                    Code::KeyS => self.secondary(),
                    Code::KeyQ => {
                        self.cycle_screen(-1);
                        Task::none()
                    }
                    Code::KeyW => {
                        self.cycle_screen(1);
                        Task::none()
                    }
                    _ => Task::none(),
                };
            }
            Event::Keyboard(keyboard::Event::KeyReleased { physical_key, .. }) => {
                if let Some(b) = input::key_button(&self.settings.keys, &physical_key) {
                    self.input.keyboard.fetch_and(!b, Ordering::Relaxed);
                }
                if physical_key == Physical::Code(Code::Space) {
                    self.set_fast(false);
                }
            }
            Event::Window(window::Event::Unfocused) => {
                // A key released outside the window never arrives: release everything.
                self.input.keyboard.store(0, Ordering::Relaxed);
                self.set_fast(false);
            }
            Event::Window(window::Event::FileDropped(p)) if p.is_dir() => {
                let files = library::games_in(&p, &self.cores);
                if files.is_empty() {
                    self.show(self.t.folder_empty);
                }
                self.add_files(files);
            }
            Event::Window(window::Event::FileDropped(p)) => self.add_files(vec![p]),
            Event::Window(window::Event::CloseRequested) => {
                // Close the game properly (the SRAM is written on quit) before exiting.
                *self.input.channel.lock().unwrap_or_else(|e| e.into_inner()) = None;
                if let Some(mut r) = self.running.take() {
                    r.feed.stop.store(true, Ordering::Relaxed);
                    if let Some(o) = r.online.take() {
                        o.stop();
                    }
                    if let Some(s) = r.session.take() {
                        s.quit();
                    }
                }
                return iced::exit();
            }
            _ => {}
        }
        Task::none()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            event::listen_with(|e, status, _window| match &e {
                Event::Keyboard(_) => Some(Message::Event(e, status)),
                Event::Window(window::Event::FileDropped(_) | window::Event::CloseRequested | window::Event::Unfocused) => {
                    Some(Message::Event(e, status))
                }
                _ => None,
            }),
            Subscription::run_with(PadKey(self.input.clone()), pad_stream),
        ];
        if let Some(r) = &self.running {
            subs.push(Subscription::run_with(r.feed.clone(), frame_stream));
        }
        Subscription::batch(subs)
    }

    pub fn view(&self) -> Element<'_, Message> {
        crate::view::view(self)
    }
}

/// How far down the core options list goes (0 top, 1 bottom) with the focus on `t`: as far
/// as the focused row is down the list. The row then always sits inside the visible part,
/// whatever the heights of the rows.
fn options_scroll(t: &Target, n: usize) -> f32 {
    match t {
        Target::CoreOption(i) if n > 1 => (*i as f32 / (n - 1) as f32).min(1.0),
        Target::CoreOption(_) => 1.0,
        _ => 0.0,
    }
}

/// Options, top to bottom: the languages, "Restore defaults", then the game buttons in
/// two columns, as the screen shows them (`BUTTONS` split in half, left then right).
fn settings_grid() -> Vec<Vec<Target>> {
    let n = keymap::BUTTONS.len();
    let half = n.div_ceil(2);
    let mut g = vec![LANGUAGES.iter().map(|&l| Target::Language(l)).collect(), vec![Target::KeysReset]];
    g.extend((0..half).map(|r| [r, r + half].into_iter().filter(|&i| i < n).map(Target::GameKey).collect()));
    g
}

/// The core options page, top to bottom: "Restore defaults", then one row per option.
fn options_grid(n: usize) -> Vec<Vec<Target>> {
    std::iter::once(vec![Target::OptionsReset]).chain((0..n).map(|i| vec![Target::CoreOption(i)])).collect()
}

/// Key of the controller subscription (just one in the whole app).
struct PadKey(Arc<input::Shared>);

impl Hash for PadKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        "pad".hash(state);
    }
}

/// Buttons of controller 1 that were just pressed (with repeat on the
/// d-pad). Sends every 16 ms while there's a press or an animation
/// ([`input::Shared::tick`]); when idle, every 250 ms (the clock for the toast
/// and for "the core crashed").
fn pad_stream(key: &PadKey) -> impl Stream<Item = Message> + use<> {
    let shared = key.0.clone();
    iced::stream::channel(8, async move |mut out: mpsc::Sender<Message>| {
        let (done_tx, done_rx) = oneshot::channel::<()>();
        let mut tx = out.clone();
        std::thread::spawn(move || {
            let mut repeat = Repeat::default();
            // Presses that didn't fit in the channel (UI busy) go in the next one.
            let mut pending = 0u32;
            let mut idle_ms = 0u32;
            loop {
                std::thread::sleep(Duration::from_millis(16));
                pending |= repeat.step(shared.pad0.load(Ordering::Relaxed), 16);
                idle_ms += 16;
                // The menu (Select + Start) also needs to arrive right away.
                let urgent = pending != 0 || shared.tick.load(Ordering::Relaxed) || shared.menu.load(Ordering::Relaxed);
                if !urgent && idle_ms < 250 {
                    continue;
                }
                match tx.try_send(Message::Pad(pending)) {
                    Ok(()) => {
                        pending = 0;
                        idle_ms = 0;
                    }
                    Err(e) if e.is_disconnected() => break,
                    Err(_) => {}
                }
            }
            let _ = done_tx.send(());
        });
        let _ = done_rx.await;
        let _ = out.close().await;
    })
}

/// Game frames: a thread sleeps on the new-frame event and sends each one.
fn frame_stream(key: &FeedKey) -> impl Stream<Item = Message> + use<> {
    let (slot, stop) = (key.slot.clone(), key.stop.clone());
    iced::stream::channel(2, async move |mut out: mpsc::Sender<Message>| {
        let Some(feed) = slot.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
        let (done_tx, done_rx) = oneshot::channel::<()>();
        let mut tx = out.clone();
        std::thread::spawn(move || {
            feed.run(stop, |f| {
                let handle = image::Handle::from_rgba(f.width, f.height, f.rgba);
                match tx.try_send(Message::Frame(handle)) {
                    Ok(()) => true,
                    Err(e) => !e.is_disconnected(), // full: drop the frame
                }
            });
            let _ = done_tx.send(());
        });
        let _ = done_rx.await;
        let _ = out.send(Message::FeedEnded).await;
    })
}

#[cfg(test)]
pub mod testing {
    //! App built without a window, threads or disk, for tests and snapshots.
    use super::*;

    pub fn game(title: &str, console: &str, core: &str, last_played: Option<u64>) -> Game {
        Game {
            path: PathBuf::from(format!(r"C:\jogos\{title}.{}", if console == "a2600" { "a26" } else { console })),
            title: title.into(),
            console: console.into(),
            core: core.into(),
            added_at: crate::library::now() - 3 * 86_400,
            last_played,
            favorite: false,
        }
    }

    /// In Portuguese.
    pub fn app(palette: &str, with_games: bool) -> App {
        app_in(Lang::Pt, palette, with_games)
    }

    pub fn app_in(lang: Lang, palette: &str, with_games: bool) -> App {
        let mut store = theme::Store { active: theme::presets()[0].clone(), custom: Vec::new() };
        store.apply(&format!("preset:{palette}"));
        let now = crate::library::now();
        let cores = ["mgba_libretro", "stella_libretro", "fceumm_libretro", "blastem_libretro"]
            .iter()
            .map(|f| {
                let spec = catalog::CORES.iter().find(|s| s.file == *f).unwrap();
                Core { file: spec.file, name: spec.name, path: PathBuf::from(format!(r"C:\AnyConsole\cores\{f}.dll")) }
            })
            .collect();
        let mut library = Library::default();
        if with_games {
            library.games = vec![
                game("Night Courier", "gba", "mgba_libretro", Some(now - 7200)),
                game("Pitfall!", "a2600", "stella_libretro", Some(now - 90_000)),
                game("Lumen Drift", "gba", "mgba_libretro", None),
                game("Tiny Knight", "nes", "fceumm_libretro", None),
                game("Harbor Run", "nes", "fceumm_libretro", Some(now - 400_000)),
                game("Sonic Shadows", "md", "blastem_libretro", None),
                game("Star Garden", "gb", "mgba_libretro", None),
            ];
        }
        App::with(lang.strings(), store, cores, Some(PathBuf::from("anyconsole-corehost.exe")), library, Arc::new(input::Shared::default()))
    }

    /// Game "running" without a core, with an arbitrary frame.
    pub fn running(app: &mut App, menu: bool) {
        let game = app.library.games[0].clone();
        let frame = image::Handle::from_rgba(240, 160, cover::render("frame", 240, 160));
        app.running = Some(Running {
            session: None,
            game,
            frame: Some(frame),
            feed: FeedKey { id: 0, slot: Arc::new(Mutex::new(None)), stop: Arc::new(AtomicBool::new(false)) },
            menu: menu.then(|| app.now.checked_sub(Duration::from_secs(1)).unwrap_or(app.now)),
            expanded: None,
            slots: Vec::new(),
            confirm_slot: None,
            notice: None,
            online: None,
            speed: 1.0,
            fast: false,
            speed_now: 1.0,
            core: app.library.games[0].core.clone(),
            options: Vec::new(),
            paused_now: false,
        });
        if menu {
            app.cursor = Some(Target::Menu(MenuItem::Continue));
        }
    }

    pub fn press(app: &mut App, code: Code) {
        key(app, code, keyboard::Modifiers::empty(), event::Status::Ignored);
    }

    /// A key a focused text field already used (iced marks it captured).
    pub fn type_key(app: &mut App, code: Code) {
        key(app, code, keyboard::Modifiers::empty(), event::Status::Captured);
    }

    pub fn key(app: &mut App, code: Code, modifiers: keyboard::Modifiers, status: event::Status) {
        let _ = app.event(
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Unidentified,
                modified_key: keyboard::Key::Unidentified,
                physical_key: Physical::Code(code),
                location: keyboard::Location::Standard,
                modifiers,
                text: None,
                repeat: false,
            }),
            status,
        );
    }

    pub fn path_of(app: &App, title: &str) -> PathBuf {
        app.library.games.iter().find(|g| g.title == title).expect("jogo").path.clone()
    }

    /// The palette editor, for tests that poke at it directly.
    pub fn editor(app: &mut App) -> &mut Editor {
        app.editor.as_mut().expect("editor aberto")
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    #[test]
    fn the_app_speaks_the_language_it_was_given() {
        assert_eq!(app_in(Lang::En, "graphite", true).rows()[0].name, "Recently played");
        assert_eq!(app_in(Lang::Pt, "graphite", true).rows()[0].name, "Jogados recentemente");
        // An unknown console is named by the language, not by the catalog.
        assert_eq!(app_in(Lang::En, "graphite", true).console_full("nope"), "Other");
        assert_eq!(app_in(Lang::Pt, "graphite", true).console_full("nope"), "Outro");
    }

    #[test]
    fn first_direction_goes_to_play_then_rows_and_back() {
        let mut app = app("graphite", true);
        assert_eq!(app.cursor, None);
        press(&mut app, Code::ArrowDown);
        assert_eq!(app.cursor, Some(Target::Play), "primeira direção: botão principal");
        press(&mut app, Code::ArrowRight);
        assert_eq!(app.cursor, Some(Target::Details));
        press(&mut app, Code::ArrowDown);
        // First row: recently played (Night Courier first).
        let first = app.rows()[0].games[0].path.clone();
        assert_eq!(app.cursor, Some(Target::Tile(Shelf::Recent, app.rows()[0].games[1].path.clone())), "mantém a coluna");
        press(&mut app, Code::ArrowLeft);
        assert_eq!(app.cursor, Some(Target::Tile(Shelf::Recent, first.clone())));
        assert_eq!(app.selected, Some(first), "o destaque acompanha o foco");
        press(&mut app, Code::ArrowLeft);
        assert_eq!(app.cursor, Some(Target::Rail(Screen::Library)), "da primeira coluna pro trilho");
        press(&mut app, Code::ArrowDown);
        press(&mut app, Code::Enter);
        assert_eq!(app.screen, Screen::Cores);
        press(&mut app, Code::ArrowRight);
        assert_eq!(app.cursor, Some(Target::Rescan));
        press(&mut app, Code::KeyW);
        assert_eq!(app.screen, Screen::Theme);
    }

    #[test]
    fn up_from_rows_lands_on_play() {
        let mut app = app("graphite", true);
        let t = Target::Tile(app.rows()[1].shelf.clone(), app.rows()[1].games[0].path.clone());
        let _ = app.set_cursor(t);
        press(&mut app, Code::ArrowUp);
        press(&mut app, Code::ArrowUp);
        assert_eq!(app.cursor, Some(Target::Play));
    }

    #[test]
    fn details_dialog_and_remove() {
        let mut app = app("graphite", true);
        let n = app.library.games.len();
        press(&mut app, Code::ArrowDown);
        press(&mut app, Code::KeyS);
        assert!(matches!(app.dialog, Some(Dialog::Details(_))));
        assert_eq!(app.cursor, Some(Target::DialogPlay));
        press(&mut app, Code::Escape);
        assert!(app.dialog.is_none());
        assert_eq!(app.cursor, Some(Target::Details));
        // Removing writes the library to disk; here only the dialog logic.
        app.dialog = Some(Dialog::Details(app.library.games[0].path.clone()));
        let grid = app.grid();
        assert_eq!(grid.last().unwrap(), &vec![Target::DialogPlay, Target::DialogRemove, Target::DialogClose]);
        assert_eq!(app.library.games.len(), n);
    }

    #[test]
    fn editor_sliders_and_hex() {
        let mut app = app("graphite", true);
        app.screen = Screen::Theme;
        let _ = app.activate(Target::NewPalette, true);
        assert_eq!(app.cursor, Some(Target::EditorSlot(Slot::Accent)));
        assert_eq!(editor(&mut app).default_name, "Minha paleta 1");
        editor(&mut app).set_hex("#2d57c8");
        assert_eq!(editor(&mut app).draft.accent, 0x2D57C8);
        assert_eq!(editor(&mut app).hex, "2D57C8");
        let _ = app.set_cursor(Target::Brightness);
        let before = editor(&mut app).hsv[2];
        press(&mut app, Code::ArrowRight);
        assert!((editor(&mut app).hsv[2] - before - SV_STEP).abs() < 1e-4, "direita aumenta o brilho");
        press(&mut app, Code::ArrowDown);
        assert_eq!(app.cursor, Some(Target::Hex));
        // Unreadable text prevents saving.
        let _ = app.activate(Target::EditorSlot(Slot::Text), true);
        editor(&mut app).set_hex("15171B");
        assert!(!editor(&mut app).can_save());
        press(&mut app, Code::Escape);
        assert!(app.editor.is_none(), "voltar cancela");
        assert_eq!(app.cursor, Some(Target::ThemeMain));
    }

    #[test]
    fn game_menu_slots_row() {
        let mut app = app("graphite", true);
        running(&mut app, true);
        press(&mut app, Code::ArrowDown);
        assert_eq!(app.cursor, Some(Target::Menu(MenuItem::SaveState)));
        assert_eq!(app.running.as_ref().unwrap().expanded, Some(MenuItem::SaveState));
        press(&mut app, Code::ArrowRight);
        assert_eq!(app.cursor, Some(Target::StateSlot(0)));
        press(&mut app, Code::ArrowRight);
        assert_eq!(app.cursor, Some(Target::StateSlot(1)));
        press(&mut app, Code::Escape);
        assert_eq!(app.cursor, Some(Target::Menu(MenuItem::SaveState)), "B sai da fileira");
        press(&mut app, Code::ArrowDown);
        press(&mut app, Code::ArrowDown);
        assert_eq!(app.cursor, Some(Target::Menu(MenuItem::SwitchCore)));
        press(&mut app, Code::ArrowRight);
        assert_eq!(app.cursor, Some(Target::SwitchCore("mgba_libretro")));
        press(&mut app, Code::Escape);
        press(&mut app, Code::Escape);
        assert!(app.running.as_ref().unwrap().menu.is_none(), "B fecha o menu");
    }

    #[test]
    fn search_filters_as_you_type_and_keeps_the_letters() {
        let mut app = app("graphite", true);
        let pitfall = path_of(&app, "Pitfall!");
        // Above the hero: up from Play.
        press(&mut app, Code::ArrowDown);
        assert_eq!(app.cursor, Some(Target::Play));
        press(&mut app, Code::ArrowUp);
        assert_eq!(app.cursor, Some(Target::Search));

        let _ = app.update(Message::Query("PÍTFALL".into()));
        let rows = app.rows();
        assert_eq!(rows.len(), 1, "só os resultados");
        assert_eq!(rows[0].shelf, Shelf::Results);
        assert_eq!(rows[0].name, "Resultados pra “PÍTFALL”");
        assert_eq!(rows[0].games.iter().map(|g| g.title.as_str()).collect::<Vec<_>>(), ["Pitfall!"]);
        drop(rows);

        // While typing, the navigation letters are letters: the field took them.
        for code in [Code::KeyZ, Code::KeyX, Code::KeyS, Code::KeyQ, Code::KeyW, Code::Backspace] {
            type_key(&mut app, code);
        }
        assert_eq!(app.cursor, Some(Target::Search));
        assert_eq!(app.screen, Screen::Library);
        assert!(app.dialog.is_none());
        assert_eq!(app.query, "PÍTFALL");

        // Enter: on to the first result; down from the field also gets there.
        press(&mut app, Code::Enter);
        assert_eq!(app.cursor, Some(Target::Tile(Shelf::Results, pitfall.clone())));
        assert_eq!(app.selected, Some(pitfall.clone()));
        press(&mut app, Code::ArrowUp);
        press(&mut app, Code::ArrowUp);
        assert_eq!(app.cursor, Some(Target::Search));
        press(&mut app, Code::ArrowDown);
        press(&mut app, Code::ArrowDown);
        assert_eq!(app.cursor, Some(Target::Tile(Shelf::Results, pitfall)));

        // Esc clears it: the usual rows, focus back on the field.
        press(&mut app, Code::Escape);
        assert_eq!(app.query, "");
        assert_eq!(app.cursor, Some(Target::Search));
        assert_eq!(app.rows()[0].shelf, Shelf::Recent);
    }

    #[test]
    fn search_with_no_results_leaves_play_and_the_field() {
        let mut app = app("graphite", true);
        let _ = app.update(Message::Query("zzz".into()));
        assert!(app.rows().is_empty());
        assert!(app.featured().is_none(), "sem resultados, sem destaque");
        assert_eq!(app.grid(), vec![vec![Target::Search]]);
        press(&mut app, Code::ArrowDown);
        press(&mut app, Code::ArrowDown);
        assert_eq!(app.cursor, Some(Target::Search), "só o campo");
        // Typed after a mouse click (no keyboard focus): Enter goes to the results.
        let _ = app.update(Message::Query("night".into()));
        app.cursor = None;
        type_key(&mut app, Code::Enter);
        assert_eq!(app.cursor, Some(Target::Tile(Shelf::Results, path_of(&app, "Night Courier"))));
        // Blank: no search at all.
        let _ = app.update(Message::Query("   ".into()));
        assert_eq!(app.rows()[0].shelf, Shelf::Recent);
        // B on the controller clears it too.
        let _ = app.update(Message::Query("night".into()));
        let _ = app.pad(button("B"));
        assert_eq!(app.query, "");
    }

    #[test]
    fn ctrl_f_focuses_the_search_from_any_screen() {
        let mut app = app("graphite", true);
        app.screen = Screen::Theme;
        key(&mut app, Code::KeyF, keyboard::Modifiers::CTRL, event::Status::Ignored);
        assert_eq!(app.screen, Screen::Library);
        assert_eq!(app.cursor, Some(Target::Search));
        // F alone does nothing; nor does Ctrl+F over a dialog.
        app.cursor = Some(Target::Play);
        press(&mut app, Code::KeyF);
        assert_eq!(app.cursor, Some(Target::Play));
        app.dialog = Some(Dialog::Details(app.library.games[0].path.clone()));
        app.cursor = Some(Target::DialogPlay);
        key(&mut app, Code::KeyF, keyboard::Modifiers::CTRL, event::Status::Ignored);
        assert_eq!(app.cursor, Some(Target::DialogPlay));
    }

    #[test]
    fn favorites_row_above_the_consoles() {
        let mut app = app("graphite", true);
        assert!(app.rows().iter().all(|r| r.shelf != Shelf::Favorites), "sem favoritos, sem fileira");
        let night = path_of(&app, "Night Courier");
        let star = path_of(&app, "Star Garden");
        app.library.set_favorite(&night, true);
        app.library.set_favorite(&star, true);
        let shelves: Vec<Shelf> = app.rows().into_iter().map(|r| r.shelf).collect();
        assert_eq!(shelves[..3], [Shelf::Recent, Shelf::Favorites, Shelf::Console("a2600".into())]);
        assert_eq!(app.rows()[1].name, "Favoritos");

        // Night Courier is in three rows (recent, favorites, Game Boy Advance):
        // focus goes through each without getting stuck on the first.
        press(&mut app, Code::ArrowDown);
        press(&mut app, Code::ArrowDown);
        assert_eq!(app.cursor, Some(Target::Tile(Shelf::Recent, night.clone())));
        press(&mut app, Code::ArrowDown);
        assert_eq!(app.cursor, Some(Target::Tile(Shelf::Favorites, night.clone())));
        press(&mut app, Code::ArrowRight);
        assert_eq!(app.cursor, Some(Target::Tile(Shelf::Favorites, star.clone())));
        press(&mut app, Code::ArrowLeft);
        press(&mut app, Code::ArrowDown);
        assert_eq!(app.cursor, Some(Target::Tile(Shelf::Console("a2600".into()), path_of(&app, "Pitfall!"))));
        press(&mut app, Code::ArrowUp);
        assert_eq!(app.cursor, Some(Target::Tile(Shelf::Favorites, night.clone())));
        // S on a favorite's tile: its details, with the favorite button on top.
        press(&mut app, Code::KeyS);
        assert_eq!(app.grid()[0], vec![Target::DialogFavorite]);
        assert_eq!(app.cursor, Some(Target::DialogPlay));
        press(&mut app, Code::ArrowUp);
        assert_eq!(app.cursor, Some(Target::DialogFavorite));
        press(&mut app, Code::Escape);
        assert!(app.dialog.is_none());
    }

    #[test]
    fn from_the_rail_right_goes_to_play_not_the_search() {
        let mut app = app("graphite", true);
        app.cursor = Some(Target::Rail(Screen::Library));
        press(&mut app, Code::ArrowRight);
        assert_eq!(app.cursor, Some(Target::Play));
    }

    #[test]
    fn while_searching_the_hero_is_a_result() {
        let mut app = app("graphite", true);
        let night = path_of(&app, "Night Courier");
        let pitfall = path_of(&app, "Pitfall!");
        assert_eq!(app.featured().map(|g| g.path.clone()), Some(night.clone()));
        // Night Courier isn't a result: the first result takes the hero.
        let _ = app.update(Message::Query("pit".into()));
        assert_eq!(app.featured().map(|g| g.path.clone()), Some(pitfall.clone()));
        // The selected game, when it is a result, stays in the hero.
        let _ = app.update(Message::Query("gba".into()));
        assert_eq!(app.featured().map(|g| g.path.clone()), Some(night.clone()));
        let lumen = path_of(&app, "Lumen Drift");
        let _ = app.set_cursor(Target::Tile(Shelf::Results, lumen.clone()));
        assert_eq!(app.featured().map(|g| g.path.clone()), Some(lumen));
        // Words from the file name and the console's short name count too.
        let _ = app.update(Message::Query("gba night".into()));
        assert_eq!(app.rows()[0].games.iter().map(|g| g.title.as_str()).collect::<Vec<_>>(), ["Night Courier"]);
        // Cleared: the game selected before the search comes back.
        let _ = app.set_cursor(Target::Tile(Shelf::Results, night.clone()));
        let _ = app.update(Message::Query("pit".into()));
        let _ = app.set_cursor(Target::Tile(Shelf::Results, pitfall.clone()));
        assert_eq!(app.selected, Some(pitfall));
        press(&mut app, Code::Escape);
        assert_eq!(app.selected, Some(night));
    }

    fn release(app: &mut App, code: Code) {
        let _ = app.event(
            Event::Keyboard(keyboard::Event::KeyReleased {
                key: keyboard::Key::Unidentified,
                modified_key: keyboard::Key::Unidentified,
                physical_key: Physical::Code(code),
                location: keyboard::Location::Standard,
                modifiers: keyboard::Modifiers::empty(),
            }),
            event::Status::Ignored,
        );
    }

    fn speed_now(app: &App) -> f32 {
        app.running.as_ref().unwrap().speed_now
    }

    #[test]
    fn space_holds_fast_forward() {
        let mut app = app("graphite", true);
        running(&mut app, false);
        assert_eq!(speed_now(&app), 1.0);
        press(&mut app, Code::Space);
        assert_eq!(speed_now(&app), speed::FAST_FORWARD);
        assert_eq!(app.input.keyboard.load(Ordering::Relaxed), 0, "the game doesn't see the key");
        release(&mut app, Code::Space);
        assert_eq!(speed_now(&app), 1.0);
        // A release outside the window never arrives: losing focus lets go of it.
        press(&mut app, Code::Space);
        let _ = app.event(Event::Window(window::Event::Unfocused), event::Status::Ignored);
        assert_eq!(speed_now(&app), 1.0);
    }

    #[test]
    fn game_menu_picks_a_speed() {
        let mut app = app("graphite", true);
        running(&mut app, true);
        for _ in 0..4 {
            press(&mut app, Code::ArrowDown);
        }
        assert_eq!(app.cursor, Some(Target::Menu(MenuItem::Speed)));
        assert_eq!(app.running.as_ref().unwrap().expanded, Some(MenuItem::Speed));
        press(&mut app, Code::ArrowRight);
        assert_eq!(app.cursor, Some(Target::Speed(0)));
        press(&mut app, Code::ArrowRight);
        press(&mut app, Code::ArrowRight);
        assert_eq!(app.cursor, Some(Target::Speed(2)));
        press(&mut app, Code::Enter);
        assert!(app.running.as_ref().unwrap().menu.is_none(), "picking goes back to the game");
        assert_eq!(speed_now(&app), 2.0);
        // Held in fast forward, then back to the menu's speed.
        press(&mut app, Code::Space);
        assert_eq!(speed_now(&app), speed::FAST_FORWARD);
        release(&mut app, Code::Space);
        assert_eq!(speed_now(&app), 2.0);
        // Slow motion, picked with the mouse.
        let _ = app.update(Message::Click(Target::Speed(0)));
        assert_eq!(speed_now(&app), 0.5);
    }

    #[test]
    fn the_menu_pauses_the_game_offline() {
        let mut app = app("graphite", true);
        running(&mut app, false);
        let paused = |app: &App| app.running.as_ref().unwrap().paused_now;
        press(&mut app, Code::Escape);
        assert!(app.running.as_ref().unwrap().menu.is_some());
        assert!(paused(&app));
        press(&mut app, Code::Escape);
        assert!(app.running.as_ref().unwrap().menu.is_none());
        assert!(!paused(&app), "closing the menu resumes");
    }

    #[test]
    fn the_clock_applies_a_speed_that_was_waiting() {
        let mut app = app("graphite", true);
        running(&mut app, false);
        // Picked while online: the speed waited at 1. When the session ends by itself,
        // the next tick of the controller clock sends the menu's speed.
        let r = app.running.as_mut().unwrap();
        r.speed = 2.0;
        assert_eq!(speed_now(&app), 1.0);
        let _ = app.update(Message::Pad(0));
        assert_eq!(speed_now(&app), 2.0);
    }

    fn options(app: &App) -> &[CoreOption] {
        &app.running.as_ref().unwrap().options
    }

    fn sample_options() -> Vec<CoreOption> {
        core_options::parse(
            r#"ok [{"key":"r_region","desc":"Region","value":"Auto","values":["Auto","NTSC","PAL"]},{"key":"r_bios","desc":"Skip BIOS","value":"OFF","values":["OFF","ON"]},{"key":"r_res","desc":"Resolution","value":"1x","values":["1x","2x","4x"]}]"#,
        )
    }

    #[test]
    fn game_menu_changes_a_core_option() {
        let mut app = app("graphite", true);
        running(&mut app, true);
        app.running.as_mut().unwrap().options = sample_options();
        let core = app.running.as_ref().unwrap().core.clone();
        for _ in 0..5 {
            press(&mut app, Code::ArrowDown);
        }
        assert_eq!(app.cursor, Some(Target::Menu(MenuItem::CoreOptions)));
        assert_eq!(app.running.as_ref().unwrap().expanded, Some(MenuItem::CoreOptions));
        press(&mut app, Code::ArrowRight);
        assert_eq!(app.cursor, Some(Target::CoreOption(0)), "in on the first option");
        // Inside the page, up and down go through the options; right and left change one.
        press(&mut app, Code::ArrowDown);
        assert_eq!(app.cursor, Some(Target::CoreOption(1)));
        press(&mut app, Code::ArrowRight);
        assert_eq!(app.cursor, Some(Target::CoreOption(1)), "right changes the value, not the focus");
        assert_eq!(options(&app)[1].value, "ON");
        assert_eq!(app.choices.of(&core).unwrap().get("r_bios").map(String::as_str), Some("ON"));
        // A picks the next value, wrapping; so does a click.
        press(&mut app, Code::ArrowDown);
        press(&mut app, Code::Enter);
        press(&mut app, Code::Enter);
        press(&mut app, Code::Enter);
        assert_eq!(options(&app)[2].value, "1x");
        let _ = app.update(Message::Click(Target::CoreOption(0)));
        assert_eq!(options(&app)[0].value, "NTSC");
        press(&mut app, Code::ArrowLeft);
        assert_eq!(options(&app)[2].value, "4x", "the keyboard is still on the third");
        assert!(app.running.as_ref().unwrap().menu.is_some(), "changing an option stays in the menu");
        // Up from the first option: "Restore defaults"; back goes to the menu item.
        for _ in 0..4 {
            press(&mut app, Code::ArrowUp);
        }
        assert_eq!(app.cursor, Some(Target::OptionsReset));
        press(&mut app, Code::Escape);
        assert_eq!(app.cursor, Some(Target::Menu(MenuItem::CoreOptions)));
        let picked = app.choices.of(&core).unwrap();
        assert_eq!(picked.get("r_region").map(String::as_str), Some("NTSC"));
        assert_eq!(picked.get("r_res").map(String::as_str), Some("4x"));
    }

    #[test]
    fn restore_defaults_goes_back_to_the_catalog_and_the_core() {
        let mut app = app("graphite", true);
        running(&mut app, true);
        let r = app.running.as_mut().unwrap();
        // Nestopia's catalog turns the NTSC filter off; the core's own default is on.
        r.core = "nestopia_libretro".into();
        r.options = core_options::parse(
            r#"ok [{"key":"nestopia_blargg_ntsc_filter","desc":"NTSC filter","value":"composite","values":["enabled","composite","disabled"]},{"key":"nestopia_region","desc":"Region","value":"PAL","values":["Auto","NTSC","PAL"]}]"#,
        );
        app.choices.set("nestopia_libretro", "nestopia_region", "PAL");
        app.choices.set("mgba_libretro", "mgba_skip_bios", "ON");
        let _ = app.update(Message::Click(Target::OptionsReset));
        assert_eq!(options(&app)[0].value, "disabled", "the catalog's value");
        assert_eq!(options(&app)[1].value, "Auto", "the core's first value");
        assert!(app.choices.of("nestopia_libretro").is_none(), "nothing picked for this core any more");
        assert!(app.choices.of("mgba_libretro").is_some(), "the other cores keep theirs");
        assert_eq!(app.running.as_ref().unwrap().notice.as_deref(), Some(app.t.core_options_reset_done));
    }

    /// An option changed in the menu while online reaches the other device, which compares again.
    #[test]
    fn an_option_changed_online_reaches_the_other_device() {
        use anyconsole_winhost::netlink;
        struct Pipe;
        impl online::Commands for Pipe {
            fn cmd(&self, _: &str) -> Result<String, anyconsole_winhost::protocol::Error> {
                Ok("ok".into())
            }
        }
        // The other device listens; this one joins (and so waits for it to start the game).
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut app = app("graphite", true);
        running(&mut app, true);
        let r = app.running.as_mut().unwrap();
        r.options = core_options::parse(r#"ok [{"key":"r_region","desc":"Region","value":"PAL","values":["NTSC","PAL"]}]"#);
        let pal = vec![("r_region".to_string(), "PAL".to_string())];
        let link = Link {
            mode: Mode::Join { addr: format!("127.0.0.1:{port}") },
            game: "G".into(),
            name: "PC".into(),
            core: "c@1".into(),
            state_file: PathBuf::new(),
            delay: None,
            window: online::DEFAULT_WINDOW,
            options: pal.clone(),
        };
        r.online = Some(Online::start(link, Arc::new(Pipe)));
        let (mut phone, _) = listener.accept().unwrap();
        phone.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        netlink::write(&mut phone, &netlink::Message::Hello { protocol: netlink::PROTOCOL, core: "c".into(), game: "G".into(), name: "Phone".into() }).unwrap();
        netlink::write(&mut phone, &netlink::Message::Options { options: pal.clone() }).unwrap();
        let mut reader = std::io::BufReader::new(phone.try_clone().unwrap());
        assert!(matches!(netlink::read(&mut reader).unwrap(), netlink::Message::Hello { .. }));
        assert_eq!(netlink::read(&mut reader).unwrap(), netlink::Message::Options { options: pal });

        let _ = app.update(Message::Click(Target::CoreOption(0)));
        assert_eq!(options(&app)[0].value, "NTSC");
        let sent = loop {
            if let netlink::Message::Options { options } = netlink::read(&mut reader).unwrap() {
                break options;
            }
        };
        assert_eq!(sent, [("r_region".to_string(), "NTSC".to_string())]);
        let want = vec![online::OptionDiff { key: "r_region".into(), here: "NTSC".into(), there: "PAL".into() }];
        let end = Instant::now() + Duration::from_secs(10);
        while app.running.as_ref().unwrap().online.as_ref().unwrap().status().options != want {
            assert!(Instant::now() < end, "{:?}", app.running.as_ref().unwrap().online.as_ref().unwrap().status());
            std::thread::sleep(Duration::from_millis(10));
        }
        if let Some(o) = app.running.as_mut().unwrap().online.take() {
            o.stop();
        }
    }

    #[test]
    fn a_core_without_options_opens_on_the_button() {
        let mut app = app("graphite", true);
        running(&mut app, true);
        let _ = app.activate(Target::Menu(MenuItem::CoreOptions), true);
        assert_eq!(app.cursor, Some(Target::OptionsReset));
        press(&mut app, Code::ArrowDown);
        assert_eq!(app.cursor, Some(Target::OptionsReset), "nothing below it");
        press(&mut app, Code::Enter);
        assert!(app.running.as_ref().unwrap().menu.is_some());
    }

    #[test]
    fn a_long_list_follows_the_focus() {
        let mut app = app("graphite", true);
        running(&mut app, true);
        let n = 150;
        app.running.as_mut().unwrap().options = (0..n)
            .map(|i| CoreOption { key: format!("k{i}"), desc: format!("Option {i}"), value: "a".into(), values: vec!["a".into(), "b".into()] })
            .collect();
        let _ = app.activate(Target::Menu(MenuItem::CoreOptions), true);
        for _ in 0..n + 5 {
            press(&mut app, Code::ArrowDown);
        }
        assert_eq!(app.cursor, Some(Target::CoreOption(n - 1)), "down to the last one, and no further");
        assert_eq!(options_scroll(&Target::CoreOption(0), n), 0.0);
        assert_eq!(options_scroll(&Target::CoreOption(n - 1), n), 1.0);
        assert_eq!(options_scroll(&Target::CoreOption(75), n), 75.0 / 149.0);
        assert_eq!(options_scroll(&Target::OptionsReset, n), 0.0);
        assert_eq!(options_scroll(&Target::CoreOption(0), 1), 1.0);
    }

    #[test]
    fn a_game_starts_with_the_catalog_then_the_users_options() {
        let mut app = app("graphite", true);
        assert_eq!(app.start_options("nestopia_libretro"), [("nestopia_blargg_ntsc_filter".to_string(), "disabled".to_string())]);
        app.choices.set("nestopia_libretro", "nestopia_blargg_ntsc_filter", "composite");
        app.choices.set("nestopia_libretro", "nestopia_region", "PAL");
        assert_eq!(
            app.start_options("nestopia_libretro"),
            [("nestopia_blargg_ntsc_filter".to_string(), "composite".to_string()), ("nestopia_region".into(), "PAL".into())]
        );
        assert_eq!(app.start_options("mgba_libretro"), []);
    }

    fn key_index(b: &str) -> usize {
        keymap::BUTTONS.iter().position(|x| *x == b).unwrap()
    }

    fn settings_app() -> App {
        let mut app = app("graphite", true);
        let _ = app.activate(Target::Rail(Screen::Settings), true);
        app
    }

    #[test]
    fn options_sits_after_theme_and_takes_the_focus() {
        let mut app = app("graphite", true);
        app.cursor = Some(Target::Rail(Screen::Theme));
        press(&mut app, Code::ArrowDown);
        assert_eq!(app.cursor, Some(Target::Rail(Screen::Settings)));
        press(&mut app, Code::Enter);
        assert_eq!(app.screen, Screen::Settings);
        press(&mut app, Code::ArrowRight);
        assert_eq!(app.cursor, Some(Target::Language(None)), "in on the first choice");
        press(&mut app, Code::ArrowRight);
        assert_eq!(app.cursor, Some(Target::Language(Some(Lang::En))));
        press(&mut app, Code::ArrowDown);
        assert_eq!(app.cursor, Some(Target::KeysReset));
        press(&mut app, Code::ArrowDown);
        assert_eq!(app.cursor, Some(Target::GameKey(0)));
        press(&mut app, Code::ArrowRight);
        assert_eq!(app.cursor, Some(Target::GameKey(7)), "the second column");
        for _ in 0..10 {
            press(&mut app, Code::ArrowDown);
        }
        assert_eq!(app.cursor, Some(Target::GameKey(13)), "down to the last button, and no further");
        press(&mut app, Code::ArrowLeft);
        assert_eq!(app.cursor, Some(Target::GameKey(6)));
        press(&mut app, Code::ArrowLeft);
        assert_eq!(app.cursor, Some(Target::Rail(Screen::Settings)), "from the first column to the rail");
        // Q and W go round the four screens.
        press(&mut app, Code::KeyW);
        assert_eq!(app.screen, Screen::Library);
        press(&mut app, Code::KeyQ);
        assert_eq!(app.screen, Screen::Settings);
        // Every button is in the grid once.
        let keys: Vec<Target> = app.grid().into_iter().flatten().filter(|t| matches!(t, Target::GameKey(_))).collect();
        assert_eq!(keys.len(), keymap::BUTTONS.len());
    }

    #[test]
    fn options_remaps_a_game_key_and_the_game_gets_it() {
        let mut app = settings_app();
        let b = key_index("B");
        let _ = app.set_cursor(Target::GameKey(b));
        press(&mut app, Code::Enter);
        assert_eq!(app.waiting_key, Some(b));
        // A's key: the two swap. Z is the new key, not "confirm".
        press(&mut app, Code::KeyZ);
        assert_eq!(app.waiting_key, None);
        assert_eq!(app.cursor, Some(Target::GameKey(b)));
        assert_eq!(app.settings.keys.button("KeyZ"), Some("B"));
        assert_eq!(app.settings.keys.button("KeyX"), Some("A"));
        // A free key; Z still confirms in the app (the app's keys don't change).
        press(&mut app, Code::KeyZ);
        assert_eq!(app.waiting_key, Some(b));
        press(&mut app, Code::KeyK);
        assert_eq!(app.settings.keys.button("KeyK"), Some("B"));
        assert_eq!(app.settings.keys.button("KeyZ"), None);
        // In game, the new key plays the button and the old one plays nothing.
        running(&mut app, false);
        press(&mut app, Code::KeyK);
        assert_eq!(app.input.keyboard.load(Ordering::Relaxed), button("B"));
        release(&mut app, Code::KeyK);
        assert_eq!(app.input.keyboard.load(Ordering::Relaxed), 0);
        press(&mut app, Code::KeyZ);
        assert_eq!(app.input.keyboard.load(Ordering::Relaxed), 0, "Z plays nothing now");
        press(&mut app, Code::KeyX);
        assert_eq!(app.input.keyboard.load(Ordering::Relaxed), button("A"));
    }

    #[test]
    fn reserved_keys_and_cancelling_while_waiting() {
        let mut app = settings_app();
        let _ = app.set_cursor(Target::GameKey(0));
        press(&mut app, Code::Enter);
        press(&mut app, Code::Space);
        assert_eq!(app.waiting_key, Some(0), "Space stays with the app: still waiting");
        assert_eq!(app.toast.as_deref(), Some(app.t.key_reserved));
        key(&mut app, Code::Enter, keyboard::Modifiers::ALT, event::Status::Ignored);
        assert!(app.fullscreen, "Alt+Enter is still full screen");
        assert_eq!(app.waiting_key, Some(0));
        press(&mut app, Code::CapsLock);
        assert_eq!(app.waiting_key, Some(0), "a key no button takes is ignored");
        press(&mut app, Code::Escape);
        assert_eq!(app.waiting_key, None, "Esc cancels");
        assert_eq!(app.screen, Screen::Settings);
        assert_eq!(app.settings.keys, keymap::Keymap::default(), "nothing changed");
        // The controller's B cancels too, and so does a click elsewhere.
        press(&mut app, Code::Enter);
        let _ = app.pad(button("B"));
        assert_eq!(app.waiting_key, None);
        assert_eq!(app.cursor, Some(Target::GameKey(0)));
        let _ = app.update(Message::Click(Target::GameKey(3)));
        assert_eq!(app.waiting_key, Some(3));
        let _ = app.update(Message::Click(Target::Language(None)));
        assert_eq!(app.waiting_key, None);
        // Leaving the screen stops waiting.
        let _ = app.update(Message::Click(Target::GameKey(3)));
        let _ = app.update(Message::Click(Target::Rail(Screen::Library)));
        assert_eq!(app.waiting_key, None);
    }

    #[test]
    fn options_restores_the_keys_and_switches_the_language() {
        let mut app = settings_app();
        app.settings.keys.assign(key_index("UP"), "KeyI");
        let _ = app.update(Message::Click(Target::KeysReset));
        assert_eq!(app.settings.keys, keymap::Keymap::default());
        assert_eq!(app.toast.as_deref(), Some(app.t.keys_reset_done));
        // The language changes right away.
        let _ = app.update(Message::Click(Target::Language(Some(Lang::En))));
        assert_eq!(app.settings.language, Some(Lang::En));
        assert_eq!(app.rows()[0].name, "Recently played");
        let _ = app.update(Message::Click(Target::Language(Some(Lang::Pt))));
        assert_eq!(app.settings.language, Some(Lang::Pt));
        assert_eq!(app.rows()[0].name, "Jogados recentemente");
    }

    #[test]
    fn the_speed_goes_with_the_game() {
        let mut app = app("graphite", true);
        running(&mut app, true);
        let _ = app.activate(Target::Speed(3), false);
        assert_eq!(speed_now(&app), 4.0);
        app.stop_game();
        assert!(app.running.is_none());
        let _ = app.activate(Target::Speed(3), false);
        assert!(app.running.is_none(), "no game: nothing to speed up");
    }
}
