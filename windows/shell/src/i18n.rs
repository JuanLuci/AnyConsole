//! Every text the user reads, in English and Brazilian Portuguese.
//!
//! [`Strings`] has one field per text and the two languages are two values of
//! it, so a text missing in one of them doesn't build. Texts with values in
//! them (and plurals) are functions. The words follow the Android app
//! (`shell/src/main/res/values` and `values-pt-rBR`). Log messages stay out.
//! The corehost and the online thread (`anyconsole_winhost`) only send codes and
//! states; their texts are here.

use anyconsole_winhost::netlink;
use anyconsole_winhost::online::{self, State};
use anyconsole_winhost::protocol::{self, ErrorCode};

use crate::keymap::{self, Side};

/// The interface language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Pt,
}

impl Lang {
    pub fn strings(self) -> &'static Strings {
        match self {
            Lang::En => &EN,
            Lang::Pt => &PT,
        }
    }

    /// `--lang en` / `--lang pt` (or `--lang=pt`) on the command line wins;
    /// otherwise the one picked in Options (`saved`), or else the language Windows shows.
    pub fn from_env(saved: Option<Lang>) -> Lang {
        Lang::pick(std::env::args().skip(1), || Lang::chosen(saved))
    }

    /// The language picked in Options; `None` is the language Windows shows.
    pub fn chosen(choice: Option<Lang>) -> Lang {
        choice.unwrap_or_else(system)
    }

    /// The flag in `args`, or else `system()`.
    pub fn pick(args: impl IntoIterator<Item = String>, system: impl FnOnce() -> Lang) -> Lang {
        let mut args = args.into_iter();
        while let Some(a) = args.next() {
            let value = match a.strip_prefix("--lang") {
                Some("") => args.next(),
                Some(v) => v.strip_prefix('=').map(str::to_string),
                None => None,
            };
            if let Some(lang) = value.as_deref().and_then(Lang::parse) {
                return lang;
            }
        }
        system()
    }

    /// "pt", "pt-BR", "pt_PT", "en", "en-US"... Other languages: `None`.
    pub fn parse(s: &str) -> Option<Lang> {
        let primary = s.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase();
        match primary.as_str() {
            "pt" => Some(Lang::Pt),
            "en" => Some(Lang::En),
            _ => None,
        }
    }

    /// The tag [`Lang::parse`] reads back ("en", "pt").
    pub fn tag(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Pt => "pt",
        }
    }

    /// Portuguese (Brazil or Portugal) for a Windows LANGID, English otherwise.
    pub fn from_langid(id: u16) -> Lang {
        const LANG_PORTUGUESE: u16 = 0x16;
        if id & 0x3FF == LANG_PORTUGUESE { Lang::Pt } else { Lang::En }
    }
}

/// The language of Windows' interface (the one the user picked in Settings).
#[cfg(windows)]
fn system() -> Lang {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // SAFETY: no arguments, only reads the user's setting.
    Lang::from_langid(unsafe { GetUserDefaultUILanguage() })
}

/// Outside Windows (only `cargo check` gets here): the usual variables.
#[cfg(not(windows))]
fn system() -> Lang {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
        .and_then(|s| Lang::parse(&s))
        .unwrap_or(Lang::En)
}

/// How long ago something happened, as the screens round it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ago {
    Now,
    Minutes(u64),
    Hours(u64),
    Yesterday,
    Days(u64),
}

impl Ago {
    /// From `t` to `now`, in seconds since the epoch.
    pub fn between(t: u64, now: u64) -> Ago {
        let s = now.saturating_sub(t);
        match s {
            0..60 => Ago::Now,
            60..3600 => Ago::Minutes(s / 60),
            3600..86_400 => Ago::Hours(s / 3600),
            86_400..172_800 => Ago::Yesterday,
            _ => Ago::Days(s / 86_400),
        }
    }
}

pub struct Strings {
    // ---- rail ----
    pub nav_games: &'static str,
    pub nav_cores: &'static str,
    pub nav_theme: &'static str,
    pub nav_settings: &'static str,
    pub nav_add: &'static str,
    pub nav_folder: &'static str,

    // ---- library ----
    pub row_recent: &'static str,
    pub row_favorites: &'static str,
    /// What was searched, trimmed.
    pub row_results: fn(&str) -> String,
    pub search_hint: &'static str,
    pub search_none: &'static str,
    pub no_cores_title: &'static str,
    pub no_cores_body: &'static str,
    pub rescan: &'static str,
    pub no_games_title: &'static str,
    /// The extensions the installed cores open, already joined.
    pub no_games_body: fn(&str) -> String,
    pub add_game: &'static str,
    pub add_folder: &'static str,
    pub play: &'static str,
    /// Play, for a game that was already played.
    pub resume_game: &'static str,
    pub details: &'static str,
    pub never_played: &'static str,
    pub played: fn(Ago) -> String,
    pub ago: fn(Ago) -> String,
    /// Console the catalog doesn't know.
    pub other_console: &'static str,
    /// Game title.
    pub opening_game: fn(&str) -> String,

    // ---- details dialog ----
    pub details_file: &'static str,
    pub details_console: &'static str,
    pub details_core: &'static str,
    pub details_added: &'static str,
    pub open_with: &'static str,
    pub remove_from_library: &'static str,
    pub favorite: &'static str,
    pub unfavorite: &'static str,
    pub close: &'static str,

    // ---- cores ----
    pub cores_title: &'static str,
    pub cores_subtitle: &'static str,
    pub open_cores_folder: &'static str,
    /// The core's file, without `.dll`.
    pub dll_missing: fn(&str) -> String,
    pub core_ready: &'static str,
    pub show_file: &'static str,
    pub downloading: &'static str,
    pub download: &'static str,
    pub corehost_missing_note: &'static str,
    pub cores_about_title: &'static str,
    pub cores_about_body: &'static str,

    // ---- theme ----
    pub theme_title: &'static str,
    pub theme_subtitle: &'static str,
    pub theme_customize: &'static str,
    pub theme_edit: &'static str,
    pub delete: &'static str,
    pub theme_reset: &'static str,
    /// Overline, already in capitals.
    pub theme_using: &'static str,
    pub theme_presets: &'static str,
    pub theme_yours: &'static str,
    pub theme_new: &'static str,
    /// The lowest free number.
    pub theme_default_name: fn(usize) -> String,
    pub preset_graphite: &'static str,
    pub preset_midnight: &'static str,
    pub preset_ember: &'static str,
    pub preset_moss: &'static str,
    pub preset_arcade: &'static str,
    pub preset_paper: &'static str,
    /// A preset id the app doesn't know.
    pub preset_unknown: &'static str,
    /// A name with "in use" after it (palettes, cores).
    pub in_use: fn(&str) -> String,
    pub delete_palette_title: fn(&str) -> String,
    pub delete_palette_body: &'static str,
    pub cancel: &'static str,

    // ---- options ----
    pub settings_title: &'static str,
    pub settings_subtitle: &'static str,
    pub settings_language: &'static str,
    /// Follow the language Windows shows.
    pub language_system: &'static str,
    /// Each language in its own words (the same in every language).
    pub language_en: &'static str,
    pub language_pt: &'static str,
    pub keys_title: &'static str,
    pub keys_hint: &'static str,
    /// The game keys don't touch the app's; the reserved ones.
    pub keys_note: &'static str,
    /// In place of the key while waiting for the new one.
    pub key_press: &'static str,
    pub keys_reset: &'static str,
    pub keys_reset_done: &'static str,
    pub key_reserved: &'static str,
    /// The game buttons with a name in words (the others are letters).
    pub button_up: &'static str,
    pub button_down: &'static str,
    pub button_left: &'static str,
    pub button_right: &'static str,
    /// A key that comes in pairs (Shift, Ctrl), on the left or on the right.
    pub key_left: fn(&str) -> String,
    pub key_right: fn(&str) -> String,
    pub settings_save_failed: fn(&str) -> String,

    // ---- palette editor ----
    /// Overlines, already in capitals.
    pub editor_new_title: &'static str,
    pub editor_edit_title: &'static str,
    pub editor_preview: &'static str,
    pub slot_background: &'static str,
    pub slot_surface: &'static str,
    pub slot_accent: &'static str,
    pub slot_text: &'static str,
    pub editor_hue: &'static str,
    pub editor_saturation: &'static str,
    pub editor_brightness: &'static str,
    pub editor_hex: &'static str,
    pub issue_none: &'static str,
    pub issue_text_unreadable: &'static str,
    pub issue_text_low: &'static str,
    pub issue_focus: &'static str,
    pub save: &'static str,
    /// The preview's overline ("GBA · played yesterday"), already in capitals.
    pub preview_meta: &'static str,
    pub remove: &'static str,

    // ---- game menu ----
    pub menu_resume: &'static str,
    pub menu_save: &'static str,
    pub menu_load: &'static str,
    pub menu_switch_core: &'static str,
    pub menu_online: &'static str,
    /// Game speed (fast forward and slow motion).
    pub menu_speed: &'static str,
    pub menu_reset: &'static str,
    pub menu_exit: &'static str,
    pub menu_keys: &'static str,
    pub slot_empty: &'static str,
    /// Slot number, from 1.
    pub slot_name: fn(usize) -> String,
    pub slot_overwrite: &'static str,
    pub save_which_slot: &'static str,
    pub load_which_slot: &'static str,
    pub switch_core_note: &'static str,
    pub only_core_note: &'static str,
    pub online_intro: &'static str,
    /// A game speed: "Normal" at 1, else "×2", "×0.5" (with the language's decimal mark).
    pub speed: fn(f32) -> String,
    pub speed_hint: &'static str,
    pub speed_online: &'static str,
    /// The core's own options (region, resolution...).
    pub menu_core_options: &'static str,
    pub core_options_hint: &'static str,
    pub core_options_none: &'static str,
    pub core_options_reset: &'static str,
    pub core_options_reset_done: &'static str,
    pub core_options_save_failed: fn(&str) -> String,
    pub online_address: &'static str,
    /// The port the host listens on.
    pub online_host_hint: fn(u16) -> String,
    pub online_host: &'static str,
    pub online_join_hint: &'static str,
    pub online_join: &'static str,
    pub online_stop: &'static str,

    // ---- file pickers ----
    pub pick_games_title: &'static str,
    pub pick_games_filter: &'static str,
    pub pick_folder_title: &'static str,

    // ---- notices (toasts and the game menu's line) ----
    /// The error.
    pub library_save_failed: fn(&str) -> String,
    pub theme_save_failed: fn(&str) -> String,
    pub cores_found: fn(usize) -> String,
    /// Core name.
    pub core_downloading: fn(&str) -> String,
    pub core_installed: fn(&str) -> String,
    /// Game title.
    pub game_removed: fn(&str) -> String,
    /// Palette name.
    pub palette_deleted: fn(&str) -> String,
    pub palette_saved: fn(&str) -> String,
    pub close_emulator_first: &'static str,
    /// File path.
    pub file_not_found: fn(&str) -> String,
    /// Extensions with the dot, already joined (".gba, .nes").
    pub no_core_opens: fn(&str) -> String,
    pub corehost_missing: &'static str,
    /// Emulator name, then the error.
    pub external_failed: fn(&str, &str) -> String,
    /// Emulator name.
    pub external_playing: fn(&str) -> String,
    /// Emulator name, then its exit code.
    pub external_exit_code: fn(&str, i32) -> String,
    /// The error.
    pub game_open_failed: fn(&str) -> String,
    pub online_already: &'static str,
    pub online_need_address: &'static str,
    pub online_stopped: &'static str,
    pub online_not_playing: &'static str,
    pub game_reset: &'static str,
    /// Slot number, from 1.
    pub slot_saved: fn(usize) -> String,
    pub slot_is_empty: fn(usize) -> String,
    pub slot_loaded: fn(usize) -> String,
    /// Core name.
    pub opening_with: fn(&str) -> String,
    pub games_added: fn(usize) -> String,
    pub folder_empty: &'static str,
    pub core_closed: &'static str,

    // ---- errors (after "couldn't open the game:" or a core's name) ----
    pub err_core_crashed_opening: &'static str,
    pub err_download_stopped: &'static str,
    pub err_core_closed: &'static str,
    /// The command sent to the core.
    pub err_core_no_reply: fn(&str) -> String,
    pub err_input_channel: &'static str,
    pub err_frame_region: &'static str,
    pub err_frame_event: &'static str,
    pub err_input_share: &'static str,
    pub err_handles: &'static str,
    /// "stdin", "stdout" or "stderr".
    pub err_no_pipe: fn(&str) -> String,
    /// Folder or file, then the error.
    pub err_create: fn(&str, &str) -> String,
    pub err_write: fn(&str, &str) -> String,
    /// Core file, then the error.
    pub err_download: fn(&str, &str) -> String,
    pub err_unzip: fn(&str, &str) -> String,
    /// Core file, then the DLL's name.
    pub err_zip_without: fn(&str, &str) -> String,
    /// DLL name.
    pub err_dll_in_use: fn(&str) -> String,
    /// Core file, without `.dll`.
    pub err_dll_gone: fn(&str) -> String,
    /// How a tool exited.
    pub err_exited: fn(&str) -> String,

    // ---- the corehost's `err <code>` replies (see `Strings::core_error`) ----
    pub err_core_rom: &'static str,
    pub err_core_no_states: &'static str,
    pub err_core_state: &'static str,
    pub err_core_no_reset: &'static str,
    /// The corehost's technical detail (in English), possibly empty.
    pub err_core_other: fn(&str) -> String,

    // ---- online play, the corner badge (see `Strings::online_status`) ----
    pub online_starting: &'static str,
    /// Port.
    pub online_waiting: fn(u16) -> String,
    /// Address.
    pub online_connecting: fn(&str) -> String,
    pub online_introducing: &'static str,
    /// The other device's name.
    pub online_connected: fn(&str) -> String,
    /// The other device's name, then the ping in ms when known.
    pub online_playing: fn(&str, Option<i64>) -> String,
    /// Added to `online_playing`: the frame where the games stopped matching.
    pub online_desync: fn(u32) -> String,
    /// Added to `online_desync`: the keys of the core options that differed, already joined.
    pub online_desync_options: fn(&str) -> String,
    /// Added to `online_connected` and `online_playing` in the corner: how many core options
    /// differ on the two devices (the list is in the "Play online" panel).
    pub online_options_count: fn(usize) -> String,
    /// The "Play online" panel, above the options that differ.
    pub online_options_differ: &'static str,
    /// One option that differs: key, value here, value on the other device.
    pub online_option_diff: fn(&str, &str, &str) -> String,
    /// How many more keys differed than the corner names.
    pub online_options_more: fn(usize) -> String,
    pub online_ended: &'static str,
    /// The other device's name.
    pub online_peer_left: fn(&str) -> String,
    pub online_other_game: fn(&str) -> String,
    /// The other device's protocol, then this one's.
    pub online_other_protocol: fn(i32, i32) -> String,
    /// The other PC's name, its core, then this one's (each `<name>@<version>`).
    pub online_other_core: fn(&str, &str, &str) -> String,
    pub online_no_hello: &'static str,
    /// Technical detail.
    pub online_unexpected: fn(&str) -> String,
    /// Technical detail, possibly empty.
    pub online_lost: fn(&str) -> String,
    /// Port, then a technical detail.
    pub online_cant_listen: fn(u16, &str) -> String,
    /// Address.
    pub online_bad_address: fn(&str) -> String,
    /// Address, then a technical detail.
    pub online_cant_connect: fn(&str, &str) -> String,
    /// The core's error, already as text.
    pub online_join_failed: fn(&str) -> String,
    pub online_start_failed: fn(&str) -> String,
    pub online_core_failed: fn(&str) -> String,
    /// Technical detail.
    pub online_failed: fn(&str) -> String,
}

/// Keys and values come from the other device and can be very long: on screen they are cut
/// to this many characters.
const KEY_MAX: usize = 40;
const VALUE_MAX: usize = 24;
/// The keys the corner names after a desync; the panel names all.
const CORNER_KEYS: usize = 3;

/// `text` cut to `max` characters, the last one an ellipsis when something was cut.
pub fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(max.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

impl Strings {
    /// A game button (`ICore` name) as Options shows it.
    pub fn button_name(&self, button: &str) -> &'static str {
        match button {
            "UP" => self.button_up,
            "DOWN" => self.button_down,
            "LEFT" => self.button_left,
            "RIGHT" => self.button_right,
            "L" => "L1",
            "R" => "R1",
            "L2" => "L2",
            "R2" => "R2",
            "START" => "Start",
            "SELECT" => "Select",
            "A" => "A",
            "B" => "B",
            "X" => "X",
            "Y" => "Y",
            _ => "?",
        }
    }

    /// A key (`keymap` name) as Options shows it.
    pub fn key_name(&self, key: &str) -> String {
        let (text, side) = keymap::label(key);
        match side {
            Side::None => text,
            Side::Left => (self.key_left)(&text),
            Side::Right => (self.key_right)(&text),
        }
    }

    /// An `err <code>` reply from the corehost. The detail only shows for the general error:
    /// the others say all the user needs.
    pub fn core_error(&self, e: &protocol::Error) -> String {
        match e.code {
            ErrorCode::Rom => self.err_core_rom.into(),
            ErrorCode::NoStates => self.err_core_no_states.into(),
            ErrorCode::State => self.err_core_state.into(),
            ErrorCode::NoReset => self.err_core_no_reset.into(),
            ErrorCode::Other => (self.err_core_other)(&e.detail),
        }
    }

    /// The warning in the corner about core options that differ between the two devices: only
    /// how many ("" when none do), so it stays small over the picture.
    fn online_options(&self, s: &online::Status) -> String {
        if s.options.is_empty() { String::new() } else { (self.online_options_count)(s.options.len()) }
    }

    /// The keys of the options that differed in the session, shortened: `shown` of them at most,
    /// then how many more (all of them when `None`).
    fn differed_keys(&self, s: &online::Status, shown: Option<usize>) -> String {
        let shown = shown.unwrap_or(s.differed.len());
        let mut keys: Vec<String> = s.differed.iter().take(shown).map(|k| shorten(k, KEY_MAX)).collect();
        if s.differed.len() > shown {
            keys.push((self.online_options_more)(s.differed.len() - shown));
        }
        keys.join(", ")
    }

    /// The "Play online" panel, under [`Strings::online_status`]: every option that differs
    /// now, with both values, under a line that says so; after a desync, every option that
    /// differed in the session. Nothing when there is nothing to say.
    pub fn online_option_lines(&self, s: &online::Status) -> Vec<String> {
        let mut lines = Vec::new();
        if !s.options.is_empty() {
            lines.push(self.online_options_differ.to_string());
            for d in &s.options {
                lines.push((self.online_option_diff)(&shorten(&d.key, KEY_MAX), &shorten(&d.here, VALUE_MAX), &shorten(&d.there, VALUE_MAX)));
            }
        }
        if s.desync.is_some() && !s.differed.is_empty() {
            // The corner's words, on a line of their own.
            let text = (self.online_desync_options)(&self.differed_keys(s, None));
            let mut text = text.trim_start_matches(" · ").chars();
            lines.push(text.next().map(|c| c.to_uppercase().chain(text).collect()).unwrap_or_default());
        }
        lines
    }

    /// What online play is doing, for the badge in the corner of the game.
    pub fn online_status(&self, s: &online::Status) -> String {
        match &s.state {
            State::Starting => self.online_starting.into(),
            State::Waiting { port } => (self.online_waiting)(*port),
            State::Connecting { addr } => (self.online_connecting)(addr),
            State::Introducing => self.online_introducing.into(),
            State::Connected { peer } => (self.online_connected)(peer) + &self.online_options(s),
            State::Playing { peer, ping_ms } => {
                let text = (self.online_playing)(peer, *ping_ms);
                match s.desync {
                    // After a desync the options that differed at any point are its likely reason:
                    // the first keys here, all of them in the panel.
                    Some(frame) if !s.differed.is_empty() => {
                        text + &(self.online_desync)(frame) + &(self.online_desync_options)(&self.differed_keys(s, Some(CORNER_KEYS)))
                    }
                    Some(frame) => text + &(self.online_desync)(frame),
                    None => text + &self.online_options(s),
                }
            }
            State::Stopped => self.online_ended.into(),
            State::PeerLeft { peer } => (self.online_peer_left)(peer),
            State::OtherGame { peer } => (self.online_other_game)(peer),
            State::OtherProtocol { protocol } => (self.online_other_protocol)(*protocol, netlink::PROTOCOL),
            State::OtherCore { peer, theirs, ours } => (self.online_other_core)(peer, theirs, ours),
            State::NoHello => self.online_no_hello.into(),
            State::Unexpected { detail } => (self.online_unexpected)(detail),
            State::Lost { detail } => (self.online_lost)(detail),
            State::CantListen { port, detail } => (self.online_cant_listen)(*port, detail),
            State::BadAddress { addr, .. } => (self.online_bad_address)(addr),
            State::CantConnect { addr, detail } => (self.online_cant_connect)(addr, detail),
            State::JoinFailed(e) => (self.online_join_failed)(&self.core_error(e)),
            State::StartFailed(e) => (self.online_start_failed)(&self.core_error(e)),
            State::CoreFailed(e) => (self.online_core_failed)(&self.core_error(e)),
            State::Failed { detail } => (self.online_failed)(detail),
        }
    }
}

pub static EN: Strings = Strings {
    nav_games: "Games",
    nav_cores: "Cores",
    nav_theme: "Theme",
    nav_settings: "Options",
    nav_add: "Add",
    nav_folder: "Folder",

    row_recent: "Recently played",
    row_favorites: "Favorites",
    row_results: |q| format!("Results for “{q}”"),
    search_hint: "Search by name (Ctrl+F)",
    search_none: "No game found.",
    no_cores_title: "Install your first core",
    no_cores_body: "Each emulator is a separate libretro DLL that runs in its own process. Put one (e.g. mgba_libretro.dll) in the \"cores\" folder next to AnyConsole or in %APPDATA%\\AnyConsole\\cores.",
    rescan: "Check again",
    no_games_title: "Add your first game",
    no_games_body: |exts| format!("Pick a file or a folder, or drag it into the window. The installed cores open {exts}."),
    add_game: "Add game",
    add_folder: "Add folder",
    play: "Play",
    resume_game: "Continue",
    details: "Details",
    never_played: "not played yet",
    played: |a| match a {
        Ago::Now => "played just now".into(),
        a => format!("played {}", (EN.ago)(a)),
    },
    ago: |a| match a {
        Ago::Now => "just now".into(),
        Ago::Minutes(n) => format!("{n} min ago"),
        Ago::Hours(n) => format!("{n} h ago"),
        Ago::Yesterday => "yesterday".into(),
        Ago::Days(1) => "1 day ago".into(),
        Ago::Days(n) => format!("{n} days ago"),
    },
    other_console: "Other",
    opening_game: |title| format!("Opening {title}…"),

    details_file: "File",
    details_console: "Console",
    details_core: "Core",
    details_added: "Added",
    open_with: "Open with",
    remove_from_library: "Remove from library",
    favorite: "Favorite",
    unfavorite: "Unfavorite",
    close: "Close",

    cores_title: "Cores",
    cores_subtitle: "Each emulator is a separate libretro DLL that runs in its own process.",
    open_cores_folder: "Open cores folder",
    dll_missing: |file| format!("{file}.dll is missing"),
    core_ready: "Ready",
    show_file: "Show file",
    downloading: "Downloading…",
    download: "Download",
    corehost_missing_note: "Couldn't find anyconsole-corehost.exe: no game opens without it.",
    cores_about_title: "What's a core?",
    cores_about_body: "It's the emulator of a console, in the libretro format. AnyConsole opens each game in a process of its own: \
                       if the core crashes, the rest of the app stays up. The DLLs come from the emulator's own project \
                       (or from the libretro buildbot) and go in the \"cores\" folder next to AnyConsole or in \
                       %APPDATA%\\AnyConsole\\cores.",

    theme_title: "Theme",
    theme_subtitle: "Pick a palette or make your own. It applies to the whole app right away.",
    theme_customize: "Customize",
    theme_edit: "Edit",
    delete: "Delete",
    theme_reset: "Restore default",
    theme_using: "IN USE",
    theme_presets: "Ready-made",
    theme_yours: "Your palettes",
    theme_new: "New palette",
    theme_default_name: |n| format!("My palette {n}"),
    preset_graphite: "Graphite",
    preset_midnight: "Midnight",
    preset_ember: "Ember",
    preset_moss: "Moss",
    preset_arcade: "Arcade",
    preset_paper: "Paper",
    preset_unknown: "Palette",
    in_use: |name| format!("{name} · in use"),
    delete_palette_title: |name| format!("Delete {name}?"),
    delete_palette_body: "This can't be undone. If it's in use, AnyConsole goes back to Graphite.",
    cancel: "Cancel",

    settings_title: "Options",
    settings_subtitle: "The app's language and the keys the game uses.",
    settings_language: "Language",
    language_system: "Same as Windows",
    language_en: "English",
    language_pt: "Português",
    keys_title: "Game keys",
    keys_hint: "Pick a button, then press the new key for it. A key already in use swaps places. Esc cancels.",
    keys_note: "They only apply in the game: the keys that move around the app don't change. Esc, F11, Alt+Enter and Space stay with the app.",
    key_press: "Press a key…",
    keys_reset: "Restore defaults",
    keys_reset_done: "Default keys restored",
    key_reserved: "That key belongs to the app: pick another",
    button_up: "Up",
    button_down: "Down",
    button_left: "Left",
    button_right: "Right",
    key_left: |k| format!("Left {k}"),
    key_right: |k| format!("Right {k}"),
    settings_save_failed: |e| format!("Couldn't save the options: {e}"),

    editor_new_title: "NEW PALETTE",
    editor_edit_title: "EDIT PALETTE",
    editor_preview: "PREVIEW",
    slot_background: "Background",
    slot_surface: "Cards",
    slot_accent: "Accent",
    slot_text: "Text",
    editor_hue: "Hue",
    editor_saturation: "Saturation",
    editor_brightness: "Brightness",
    editor_hex: "Hex",
    issue_none: "Easy to read.",
    issue_text_unreadable: "Text can't be read on this background. Change the text or background color to save.",
    issue_text_low: "Text is hard to read on this background.",
    issue_focus: "The focus outline barely shows on this background. Try an accent that stands out more.",
    save: "Save",
    preview_meta: "GBA · PLAYED YESTERDAY",
    remove: "Remove",

    menu_resume: "Resume",
    menu_save: "Save state",
    menu_load: "Load state",
    menu_switch_core: "Switch core",
    menu_online: "Play online",
    menu_speed: "Game speed",
    menu_reset: "Reset",
    menu_exit: "Quit game",
    menu_keys: "Esc or Select + Start · F11 full screen",
    slot_empty: "empty",
    slot_name: |n| format!("Slot {n}"),
    slot_overwrite: "Overwrite? Press again",
    save_which_slot: "Save to which slot?",
    load_which_slot: "Load which slot?",
    switch_core_note: "Switching cores restarts the game. Save states don't carry over from one core to another.",
    only_core_note: "Only this installed core opens this game.",
    online_intro: "Two devices, same core and same game. The host starts the game for both.",
    speed: |x| if x == 1.0 { "Normal".into() } else { format!("×{x}") },
    speed_hint: "Hold Space to fast forward.",
    speed_online: "Online, the game runs at normal speed.",
    menu_core_options: "Core options",
    core_options_hint: "Some options only take effect after restarting the game.",
    core_options_none: "This core has no options.",
    core_options_reset: "Restore defaults",
    core_options_reset_done: "Defaults restored",
    core_options_save_failed: |e| format!("Couldn't save the core options: {e}"),
    online_address: "Host's address (e.g. 192.168.1.13)",
    online_host_hint: |port| format!("Host: you are player 1 and the other device joins this PC (port {port})."),
    online_host: "Host",
    online_join_hint: "Or join another device's game (you'll be player 2; in a one-player game, player 1 is the one who plays):",
    online_join: "Join",
    online_stop: "Stop",

    pick_games_title: "Add games",
    pick_games_filter: "Games",
    pick_folder_title: "Add a folder of games",

    library_save_failed: |e| format!("Couldn't save the library: {e}"),
    theme_save_failed: |e| format!("Couldn't save the theme: {e}"),
    cores_found: |n| match n {
        0 => "No cores found".into(),
        1 => "1 core found".into(),
        n => format!("{n} cores found"),
    },
    core_downloading: |name| format!("Downloading {name}…"),
    core_installed: |name| format!("{name} installed"),
    game_removed: |title| format!("{title} removed"),
    palette_deleted: |name| format!("{name} deleted"),
    palette_saved: |name| format!("{name} saved"),
    close_emulator_first: "Close the open emulator before opening another game",
    file_not_found: |path| format!("Couldn't find the file: {path}"),
    no_core_opens: |exts| format!("No installed core opens {exts}"),
    corehost_missing: "Couldn't find anyconsole-corehost.exe next to AnyConsole",
    external_failed: |name, e| format!("Couldn't open {name}: {e}"),
    external_playing: |name| format!("Playing in {name}; close the emulator to come back"),
    external_exit_code: |name, code| format!("{name} closed with an error (code {code})"),
    game_open_failed: |e| format!("Couldn't open the game: {e}"),
    online_already: "Already playing online; stop before starting again",
    online_need_address: "Type the host's address",
    online_stopped: "Stopped playing online",
    online_not_playing: "Not playing online",
    game_reset: "Game reset",
    slot_saved: |n| format!("Saved to slot {n}"),
    slot_is_empty: |n| format!("Slot {n} is empty"),
    slot_loaded: |n| format!("Loaded slot {n}"),
    opening_with: |name| format!("Opening with {name}"),
    games_added: |n| match n {
        1 => "1 game added".into(),
        n => format!("{n} games added"),
    },
    folder_empty: "No game your installed cores open in this folder",
    core_closed: "The core closed by itself",

    err_core_crashed_opening: "the core crashed while opening the game",
    err_download_stopped: "the download stopped halfway",
    err_core_closed: "the core closed",
    err_core_no_reply: |line| format!("the core didn't answer '{line}'"),
    err_input_channel: "couldn't create the input channel",
    err_frame_region: "couldn't create the frame region",
    err_frame_event: "couldn't create the frame event",
    err_input_share: "couldn't duplicate the input channel",
    err_handles: "couldn't duplicate the core's handles",
    err_no_pipe: |pipe| format!("no {pipe} from the corehost"),
    err_create: |path, e| format!("couldn't create {path}: {e}"),
    err_write: |path, e| format!("couldn't write {path}: {e}"),
    err_download: |file, e| format!("download of {file} failed: {e}"),
    err_unzip: |file, e| format!("couldn't open the zip of {file}: {e}"),
    err_zip_without: |file, dll| format!("the zip of {file} has no {dll}"),
    err_dll_in_use: |dll| format!("{dll} is in use: close the game and try again"),
    err_dll_gone: |file| format!("{file}.dll is in use or doesn't exist"),
    err_exited: |status| format!("exited with {status}"),

    err_core_rom: "the core couldn't open this game",
    err_core_no_states: "this core doesn't support save states",
    err_core_state: "the core refused the save state",
    err_core_no_reset: "this core can't restart the game",
    err_core_other: |detail| if detail.is_empty() { "the core failed".into() } else { format!("the core failed: {detail}") },

    online_starting: "Starting…",
    online_waiting: |port| format!("Waiting for the other device on port {port}…"),
    online_connecting: |addr| format!("Connecting to {addr}…"),
    online_introducing: "Connected; introducing…",
    online_connected: |peer| format!("Connected to {peer}; waiting for the game to start…"),
    online_playing: |peer, ping| match ping {
        Some(ms) => format!("Playing with {peer} · ping {ms} ms"),
        None => format!("Playing with {peer}"),
    },
    online_desync: |frame| format!(" · the games drifted apart at frame {frame}; stop and start again"),
    online_desync_options: |keys| format!(" · core options that differed: {keys}"),
    online_options_count: |n| match n {
        1 => " · 1 core option differs".into(),
        n => format!(" · {n} core options differ"),
    },
    online_options_differ: "The core options differ on the two devices, the games may drift apart:",
    online_option_diff: |key, here, there| format!("{key}: {here} here, {there} there"),
    online_options_more: |n| format!("{n} more"),
    online_ended: "Stopped",
    online_peer_left: |peer| format!("{peer} stopped playing"),
    online_other_game: |peer| format!("{peer} opened another game (or another version of the ROM)"),
    online_other_protocol: |theirs, ours| format!("The other device runs another version of AnyConsole (protocol {theirs}, this one {ours})"),
    online_other_core: |peer, theirs, ours| format!("{peer} runs another core or core version ({theirs}, this one {ours})"),
    online_no_hello: "The other device didn't introduce itself in time",
    online_unexpected: |detail| format!("The other device sent something unexpected ({detail})"),
    online_lost: |detail| if detail.is_empty() { "The connection dropped".into() } else { format!("The connection dropped: {detail}") },
    online_cant_listen: |port, detail| format!("Couldn't listen on port {port}: {detail}"),
    online_bad_address: |addr| format!("{addr} isn't a valid address"),
    online_cant_connect: |addr, detail| format!("Couldn't connect to {addr}: {detail}"),
    online_join_failed: |e| format!("Couldn't join the game: {e}"),
    online_start_failed: |e| format!("Couldn't start the game: {e}"),
    online_core_failed: |e| format!("Online play stopped: {e}"),
    online_failed: |detail| format!("Online play failed: {detail}"),
};

pub static PT: Strings = Strings {
    nav_games: "Jogos",
    nav_cores: "Cores",
    nav_theme: "Tema",
    nav_settings: "Opções",
    nav_add: "Adicionar",
    nav_folder: "Pasta",

    row_recent: "Jogados recentemente",
    row_favorites: "Favoritos",
    row_results: |q| format!("Resultados pra “{q}”"),
    search_hint: "Busque pelo nome (Ctrl+F)",
    search_none: "Nenhum jogo encontrado.",
    no_cores_title: "Instale seu primeiro core",
    no_cores_body: "Cada emulador é uma DLL libretro à parte, que roda no próprio processo. Coloque uma (ex.: mgba_libretro.dll) na pasta \"cores\" ao lado do AnyConsole ou em %APPDATA%\\AnyConsole\\cores.",
    rescan: "Procurar de novo",
    no_games_title: "Adicione seu primeiro jogo",
    no_games_body: |exts| format!("Escolha um arquivo ou uma pasta, ou arraste pra janela. Os cores instalados abrem {exts}."),
    add_game: "Adicionar jogo",
    add_folder: "Adicionar pasta",
    play: "Jogar",
    resume_game: "Continuar",
    details: "Detalhes",
    never_played: "nunca jogado",
    played: |a| format!("jogado {}", (PT.ago)(a)),
    ago: |a| match a {
        Ago::Now => "agora".into(),
        Ago::Minutes(n) => format!("há {n} min"),
        Ago::Hours(n) => format!("há {n} h"),
        Ago::Yesterday => "ontem".into(),
        Ago::Days(1) => "há 1 dia".into(),
        Ago::Days(n) => format!("há {n} dias"),
    },
    other_console: "Outro",
    opening_game: |title| format!("Abrindo {title}…"),

    details_file: "Arquivo",
    details_console: "Console",
    details_core: "Core",
    details_added: "Adicionado",
    open_with: "Abrir com",
    remove_from_library: "Remover da biblioteca",
    favorite: "Favoritar",
    unfavorite: "Tirar dos favoritos",
    close: "Fechar",

    cores_title: "Cores",
    cores_subtitle: "Cada emulador é uma DLL libretro separada, que roda no próprio processo.",
    open_cores_folder: "Abrir pasta de cores",
    dll_missing: |file| format!("Falta {file}.dll"),
    core_ready: "Pronto",
    show_file: "Mostrar arquivo",
    downloading: "Baixando…",
    download: "Baixar",
    corehost_missing_note: "Não achei o anyconsole-corehost.exe: sem ele nenhum jogo abre.",
    cores_about_title: "O que é um core?",
    cores_about_body: "É o emulador de um console, no formato libretro. O AnyConsole abre cada jogo num processo só dele: \
                       se o core travar, o resto do app continua de pé. As DLLs vêm do projeto do próprio emulador \
                       (ou do buildbot do libretro) e ficam na pasta \"cores\" ao lado do AnyConsole ou em \
                       %APPDATA%\\AnyConsole\\cores.",

    theme_title: "Tema",
    theme_subtitle: "Escolha uma paleta ou monte a sua. Ela vale pro app inteiro na hora.",
    theme_customize: "Personalizar",
    theme_edit: "Editar",
    delete: "Excluir",
    theme_reset: "Voltar ao padrão",
    theme_using: "EM USO",
    theme_presets: "Prontas",
    theme_yours: "Suas paletas",
    theme_new: "Nova paleta",
    theme_default_name: |n| format!("Minha paleta {n}"),
    preset_graphite: "Grafite",
    preset_midnight: "Meia-noite",
    preset_ember: "Brasa",
    preset_moss: "Musgo",
    preset_arcade: "Fliperama",
    preset_paper: "Papel",
    preset_unknown: "Paleta",
    in_use: |name| format!("{name} · em uso"),
    delete_palette_title: |name| format!("Excluir {name}?"),
    delete_palette_body: "Não dá pra desfazer. Se ela estiver em uso, o AnyConsole volta pra Grafite.",
    cancel: "Cancelar",

    settings_title: "Opções",
    settings_subtitle: "O idioma do app e as teclas que o jogo usa.",
    settings_language: "Idioma",
    language_system: "Igual ao Windows",
    language_en: "English",
    language_pt: "Português",
    keys_title: "Teclas do jogo",
    keys_hint: "Escolha um botão e aperte a nova tecla pra ele. Uma tecla já em uso troca de lugar. Esc cancela.",
    keys_note: "Elas só valem no jogo: as teclas que navegam no app não mudam. Esc, F11, Alt+Enter e Espaço ficam com o app.",
    key_press: "Aperte uma tecla…",
    keys_reset: "Restaurar padrão",
    keys_reset_done: "Teclas padrão restauradas",
    key_reserved: "Essa tecla é do app: escolha outra",
    button_up: "Cima",
    button_down: "Baixo",
    button_left: "Esquerda",
    button_right: "Direita",
    key_left: |k| format!("{k} esquerdo"),
    key_right: |k| format!("{k} direito"),
    settings_save_failed: |e| format!("Não consegui salvar as opções: {e}"),

    editor_new_title: "NOVA PALETA",
    editor_edit_title: "EDITAR PALETA",
    editor_preview: "PRÉVIA",
    slot_background: "Fundo",
    slot_surface: "Cartões",
    slot_accent: "Destaque",
    slot_text: "Texto",
    editor_hue: "Matiz",
    editor_saturation: "Saturação",
    editor_brightness: "Brilho",
    editor_hex: "Hex",
    issue_none: "Boa leitura.",
    issue_text_unreadable: "O texto não dá pra ler sobre esse fundo. Mude a cor do texto ou do fundo pra salvar.",
    issue_text_low: "O texto fica difícil de ler sobre esse fundo.",
    issue_focus: "O contorno de foco quase não aparece nesse fundo. Tente um destaque que chame mais atenção.",
    save: "Salvar",
    preview_meta: "GBA · JOGADO ONTEM",
    remove: "Remover",

    menu_resume: "Continuar",
    menu_save: "Salvar estado",
    menu_load: "Carregar estado",
    menu_switch_core: "Trocar core",
    menu_online: "Jogar online",
    menu_speed: "Velocidade do jogo",
    menu_reset: "Reiniciar",
    menu_exit: "Sair do jogo",
    menu_keys: "Esc ou Select + Start · F11 tela cheia",
    slot_empty: "vazio",
    slot_name: |n| format!("Slot {n}"),
    slot_overwrite: "Substituir? Aperte de novo",
    save_which_slot: "Salvar em qual slot?",
    load_which_slot: "Carregar qual slot?",
    switch_core_note: "Trocar de core reinicia o jogo. Save state não passa de um core pro outro.",
    only_core_note: "Só esse core instalado abre este jogo.",
    online_intro: "Dois aparelhos, mesmo core e mesmo jogo. Quem hospeda começa o jogo pros dois.",
    speed: |x| if x == 1.0 { "Normal".into() } else { format!("×{x}").replace('.', ",") },
    speed_hint: "Segure Espaço para acelerar.",
    speed_online: "Online, o jogo roda na velocidade normal.",
    menu_core_options: "Opções do core",
    core_options_hint: "Algumas opções só valem depois de reiniciar o jogo.",
    core_options_none: "Este core não tem opções.",
    core_options_reset: "Restaurar padrão",
    core_options_reset_done: "Padrão restaurado",
    core_options_save_failed: |e| format!("Não consegui salvar as opções do core: {e}"),
    online_address: "Endereço do anfitrião (ex.: 192.168.1.13)",
    online_host_hint: |port| format!("Hospedar: você é o jogador 1 e o outro aparelho entra neste PC (porta {port})."),
    online_host: "Hospedar",
    online_join_hint: "Ou entre no jogo de outro aparelho (você será o jogador 2; em jogo de um jogador só, quem joga é o 1):",
    online_join: "Entrar",
    online_stop: "Parar",

    pick_games_title: "Adicionar jogos",
    pick_games_filter: "Jogos",
    pick_folder_title: "Adicionar uma pasta de jogos",

    library_save_failed: |e| format!("Não consegui salvar a biblioteca: {e}"),
    theme_save_failed: |e| format!("Não consegui salvar o tema: {e}"),
    cores_found: |n| match n {
        0 => "Nenhum core encontrado".into(),
        1 => "1 core encontrado".into(),
        n => format!("{n} cores encontrados"),
    },
    core_downloading: |name| format!("Baixando {name}…"),
    core_installed: |name| format!("{name} instalado"),
    game_removed: |title| format!("{title} removido"),
    palette_deleted: |name| format!("{name} excluída"),
    palette_saved: |name| format!("{name} salva"),
    close_emulator_first: "Feche o emulador aberto antes de abrir outro jogo",
    file_not_found: |path| format!("Não achei o arquivo: {path}"),
    no_core_opens: |exts| format!("Nenhum core instalado abre {exts}"),
    corehost_missing: "Não achei o anyconsole-corehost.exe ao lado do AnyConsole",
    external_failed: |name, e| format!("Não deu pra abrir o {name}: {e}"),
    external_playing: |name| format!("Jogando no {name}; feche o emulador pra voltar"),
    external_exit_code: |name, code| format!("O {name} fechou com erro (código {code})"),
    game_open_failed: |e| format!("Não deu pra abrir o jogo: {e}"),
    online_already: "Já está jogando online; pare antes de começar de novo",
    online_need_address: "Digite o endereço do anfitrião",
    online_stopped: "Parou de jogar online",
    online_not_playing: "Não está jogando online",
    game_reset: "Jogo reiniciado",
    slot_saved: |n| format!("Salvo no slot {n}"),
    slot_is_empty: |n| format!("O slot {n} está vazio"),
    slot_loaded: |n| format!("Slot {n} carregado"),
    opening_with: |name| format!("Abrindo com o {name}"),
    games_added: |n| match n {
        1 => "1 jogo adicionado".into(),
        n => format!("{n} jogos adicionados"),
    },
    folder_empty: "Nenhum jogo que os cores instalados abrem nessa pasta",
    core_closed: "O core fechou sozinho",

    err_core_crashed_opening: "o core caiu ao abrir o jogo",
    err_download_stopped: "o download parou no meio",
    err_core_closed: "o core fechou",
    err_core_no_reply: |line| format!("o core não respondeu a '{line}'"),
    err_input_channel: "não consegui criar o canal de input",
    err_frame_region: "não consegui criar a região de frames",
    err_frame_event: "não consegui criar o evento de frame",
    err_input_share: "não consegui duplicar o canal de input",
    err_handles: "não consegui duplicar os handles do core",
    err_no_pipe: |pipe| format!("sem {pipe} do corehost"),
    err_create: |path, e| format!("não deu pra criar {path}: {e}"),
    err_write: |path, e| format!("não deu pra gravar {path}: {e}"),
    err_download: |file, e| format!("download de {file} falhou: {e}"),
    err_unzip: |file, e| format!("não deu pra abrir o zip de {file}: {e}"),
    err_zip_without: |file, dll| format!("o zip de {file} não tem {dll}"),
    err_dll_in_use: |dll| format!("{dll} está em uso: feche o jogo e tente de novo"),
    err_dll_gone: |file| format!("{file}.dll está em uso ou não existe"),
    err_exited: |status| format!("saiu com {status}"),

    err_core_rom: "o core não abriu este jogo",
    err_core_no_states: "este core não suporta save state",
    err_core_state: "o core recusou o save state",
    err_core_no_reset: "este core não consegue reiniciar o jogo",
    err_core_other: |detail| if detail.is_empty() { "o core falhou".into() } else { format!("o core falhou: {detail}") },

    online_starting: "Iniciando…",
    online_waiting: |port| format!("Esperando o outro aparelho na porta {port}…"),
    online_connecting: |addr| format!("Conectando em {addr}…"),
    online_introducing: "Conectado; se apresentando…",
    online_connected: |peer| format!("Conectado a {peer}; esperando o jogo começar…"),
    online_playing: |peer, ping| match ping {
        Some(ms) => format!("Jogando com {peer} · ping {ms} ms"),
        None => format!("Jogando com {peer}"),
    },
    online_desync: |frame| format!(" · os jogos se separaram no quadro {frame}; pare e comece de novo"),
    online_desync_options: |keys| format!(" · opções do core que eram diferentes: {keys}"),
    online_options_count: |n| match n {
        1 => " · 1 opção do core é diferente".into(),
        n => format!(" · {n} opções do core são diferentes"),
    },
    online_options_differ: "As opções do core são diferentes nos dois aparelhos, os jogos podem se separar:",
    online_option_diff: |key, here, there| format!("{key}: {here} aqui, {there} lá"),
    online_options_more: |n| format!("mais {n}"),
    online_ended: "Parado",
    online_peer_left: |peer| format!("{peer} parou de jogar"),
    online_other_game: |peer| format!("{peer} abriu outro jogo (ou outra versão da ROM)"),
    online_other_protocol: |theirs, ours| format!("O outro aparelho roda outra versão do AnyConsole (protocolo {theirs}, este {ours})"),
    online_other_core: |peer, theirs, ours| format!("{peer} roda outro core ou outra versão do core ({theirs}, este {ours})"),
    online_no_hello: "O outro aparelho não se apresentou a tempo",
    online_unexpected: |detail| format!("O outro aparelho mandou algo inesperado ({detail})"),
    online_lost: |detail| if detail.is_empty() { "A conexão caiu".into() } else { format!("A conexão caiu: {detail}") },
    online_cant_listen: |port, detail| format!("Não consegui escutar na porta {port}: {detail}"),
    online_bad_address: |addr| format!("{addr} não é um endereço válido"),
    online_cant_connect: |addr, detail| format!("Não consegui conectar em {addr}: {detail}"),
    online_join_failed: |e| format!("Não consegui entrar no jogo: {e}"),
    online_start_failed: |e| format!("Não consegui começar o jogo: {e}"),
    online_core_failed: |e| format!("O jogo online parou: {e}"),
    online_failed: |detail| format!("O jogo online falhou: {detail}"),
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_wins_over_the_system() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(Lang::pick(args(&["--lang", "en"]), || Lang::Pt), Lang::En);
        assert_eq!(Lang::pick(args(&["--lang=pt-BR"]), || Lang::En), Lang::Pt);
        assert_eq!(Lang::pick(args(&["--lang", "fr"]), || Lang::Pt), Lang::Pt, "unknown: the system's");
        assert_eq!(Lang::pick(args(&["--lang"]), || Lang::En), Lang::En);
        assert_eq!(Lang::pick(args(&[]), || Lang::Pt), Lang::Pt);
        // The language picked in Options stands in for the system's; the flag still wins.
        assert_eq!(Lang::pick(args(&[]), || Lang::chosen(Some(Lang::En))), Lang::En);
        assert_eq!(Lang::pick(args(&["--lang", "pt"]), || Lang::chosen(Some(Lang::En))), Lang::Pt);
        assert_eq!(Lang::parse(Lang::En.tag()), Some(Lang::En));
        assert_eq!(Lang::parse(Lang::Pt.tag()), Some(Lang::Pt));
    }

    #[test]
    fn button_and_key_names() {
        assert_eq!(EN.button_name("UP"), "Up");
        assert_eq!(PT.button_name("LEFT"), "Esquerda");
        assert_eq!(PT.button_name("L"), "L1");
        assert_eq!(EN.button_name("START"), "Start");
        for b in keymap::BUTTONS {
            assert_ne!(EN.button_name(b), "?", "{b}");
            assert_ne!(PT.button_name(b), "?", "{b}");
        }
        assert_eq!(EN.key_name("KeyZ"), "Z");
        assert_eq!(PT.key_name("ArrowUp"), "↑");
        assert_eq!(EN.key_name("ShiftLeft"), "Left Shift");
        assert_eq!(PT.key_name("ShiftLeft"), "Shift esquerdo");
        assert_eq!(PT.key_name("ControlRight"), "Ctrl direito");
    }

    #[test]
    fn windows_language() {
        assert_eq!(Lang::from_langid(0x0416), Lang::Pt, "pt-BR");
        assert_eq!(Lang::from_langid(0x0816), Lang::Pt, "pt-PT");
        assert_eq!(Lang::from_langid(0x0409), Lang::En, "en-US");
        assert_eq!(Lang::from_langid(0x0C0A), Lang::En, "es-ES: English");
    }

    #[test]
    fn speed_labels() {
        assert_eq!((EN.speed)(1.0), "Normal");
        assert_eq!((EN.speed)(2.0), "×2");
        assert_eq!((EN.speed)(0.5), "×0.5");
        assert_eq!((PT.speed)(0.5), "×0,5");
        assert_eq!((PT.speed)(4.0), "×4");
    }

    #[test]
    fn ago_buckets() {
        assert_eq!(Ago::between(100, 130), Ago::Now);
        assert_eq!(Ago::between(0, 300), Ago::Minutes(5));
        assert_eq!(Ago::between(0, 7200), Ago::Hours(2));
        assert_eq!(Ago::between(0, 90_000), Ago::Yesterday);
        assert_eq!(Ago::between(0, 3 * 86_400), Ago::Days(3));
        assert_eq!(Ago::between(500, 100), Ago::Now, "clock went back");
    }

    #[test]
    fn values_and_plurals() {
        assert_eq!((PT.played)(Ago::Now), "jogado agora");
        assert_eq!((PT.played)(Ago::Hours(2)), "jogado há 2 h");
        assert_eq!((PT.played)(Ago::Yesterday), "jogado ontem");
        assert_eq!((PT.ago)(Ago::Days(3)), "há 3 dias");
        assert_eq!((EN.played)(Ago::Now), "played just now");
        assert_eq!((EN.played)(Ago::Minutes(5)), "played 5 min ago");
        assert_eq!((EN.ago)(Ago::Days(1)), "1 day ago");
        assert_eq!((PT.cores_found)(0), "Nenhum core encontrado");
        assert_eq!((PT.cores_found)(1), "1 core encontrado");
        assert_eq!((PT.cores_found)(3), "3 cores encontrados");
        assert_eq!((EN.cores_found)(1), "1 core found");
        assert_eq!((EN.cores_found)(3), "3 cores found");
        assert_eq!((PT.games_added)(2), "2 jogos adicionados");
        assert_eq!((EN.games_added)(1), "1 game added");
        assert_eq!((PT.theme_default_name)(1), "Minha paleta 1");
        assert_eq!((EN.theme_default_name)(2), "My palette 2");
        assert_eq!((PT.online_host_hint)(55435), "Hospedar: você é o jogador 1 e o outro aparelho entra neste PC (porta 55435).");
        assert_eq!((EN.external_exit_code)("Dolphin", 3), "Dolphin closed with an error (code 3)");
        assert_eq!((PT.row_results)("zelda"), "Resultados pra “zelda”");
        assert_eq!((EN.row_results)("zelda"), "Results for “zelda”");
    }

    /// One of each, so a new state has to be added here (the match doesn't build without it).
    fn every_state() -> Vec<State> {
        let core = protocol::Error::new(ErrorCode::State, "");
        let all = vec![
            State::Starting,
            State::Waiting { port: 55435 },
            State::Connecting { addr: "192.168.1.13".into() },
            State::Introducing,
            State::Connected { peer: "Phone".into() },
            State::Playing { peer: "Phone".into(), ping_ms: Some(12) },
            State::Playing { peer: "Phone".into(), ping_ms: None },
            State::Stopped,
            State::PeerLeft { peer: "Phone".into() },
            State::OtherGame { peer: "Phone".into() },
            State::OtherProtocol { protocol: 9 },
            State::OtherCore { peer: "PC".into(), theirs: "mgba@0.9.0".into(), ours: "mgba@0.10.3".into() },
            State::NoHello,
            State::Unexpected { detail: "Ping".into() },
            State::Lost { detail: String::new() },
            State::Lost { detail: "reset".into() },
            State::CantListen { port: 55435, detail: "in use".into() },
            State::BadAddress { addr: "x:y".into(), detail: "invalid port value".into() },
            State::CantConnect { addr: "192.168.1.13".into(), detail: "refused".into() },
            State::JoinFailed(core.clone()),
            State::StartFailed(core.clone()),
            State::CoreFailed(core),
            State::Failed { detail: "disk full".into() },
        ];
        for s in &all {
            match s {
                State::Starting
                | State::Waiting { .. }
                | State::Connecting { .. }
                | State::Introducing
                | State::Connected { .. }
                | State::Playing { .. }
                | State::Stopped
                | State::PeerLeft { .. }
                | State::OtherGame { .. }
                | State::OtherProtocol { .. }
                | State::OtherCore { .. }
                | State::NoHello
                | State::Unexpected { .. }
                | State::Lost { .. }
                | State::CantListen { .. }
                | State::BadAddress { .. }
                | State::CantConnect { .. }
                | State::JoinFailed(_)
                | State::StartFailed(_)
                | State::CoreFailed(_)
                | State::Failed { .. } => {}
            }
        }
        all
    }

    fn status(state: State) -> online::Status {
        online::Status { state, ..online::Status::default() }
    }

    #[test]
    fn every_online_state_has_its_own_text_in_both_languages() {
        for t in [&EN, &PT] {
            let texts: Vec<String> = every_state().into_iter().map(|s| t.online_status(&status(s))).collect();
            for (i, a) in texts.iter().enumerate() {
                assert!(!a.is_empty());
                assert!(texts[i + 1..].iter().all(|b| b != a), "{a:?} twice");
            }
        }
        for s in every_state() {
            // The detail and the names pass through; the words are translated.
            if s != State::NoHello && !matches!(s, State::OtherProtocol { .. }) {
                assert_ne!(EN.online_status(&status(s.clone())), PT.online_status(&status(s.clone())), "{s:?}");
            }
        }
        assert_eq!(EN.online_status(&status(State::Waiting { port: 55435 })), "Waiting for the other device on port 55435…");
        assert_eq!(PT.online_status(&status(State::PeerLeft { peer: "Phone".into() })), "Phone parou de jogar");
        assert_eq!(EN.online_status(&status(State::Lost { detail: String::new() })), "The connection dropped");
        assert_eq!(
            PT.online_status(&status(State::OtherCore { peer: "PC".into(), theirs: "mgba@0.9.0".into(), ours: "mgba@0.10.3".into() })),
            "PC roda outro core ou outra versão do core (mgba@0.9.0, este mgba@0.10.3)"
        );
        assert_eq!(PT.online_status(&status(State::CantConnect { addr: "pc".into(), detail: "refused".into() })), "Não consegui conectar em pc: refused");
        assert_eq!(
            PT.online_status(&status(State::JoinFailed(protocol::Error::new(ErrorCode::State, "retro_unserialize failed")))),
            "Não consegui entrar no jogo: o core recusou o save state",
            "the code's text, not the detail"
        );
    }

    #[test]
    fn desync_and_ping_in_the_playing_text() {
        let mut s = status(State::Playing { peer: "Phone".into(), ping_ms: Some(40) });
        s.playing = true;
        assert_eq!(EN.online_status(&s), "Playing with Phone · ping 40 ms");
        s.desync = Some(120);
        assert_eq!(PT.online_status(&s), "Jogando com Phone · ping 40 ms · os jogos se separaram no quadro 120; pare e comece de novo");
    }

    #[test]
    fn the_corner_counts_the_options_and_the_panel_lists_them() {
        let diff = |key: &str, here: &str, there: &str| online::OptionDiff { key: key.into(), here: here.into(), there: there.into() };
        let mut s = status(State::Connected { peer: "Phone".into() });
        assert_eq!(EN.online_status(&s), "Connected to Phone; waiting for the game to start…", "no options differ: no warning");
        assert!(EN.online_option_lines(&s).is_empty());
        s.options = vec![diff("region", "NTSC", "PAL")];
        s.differed = vec!["region".into()];
        assert_eq!(EN.online_status(&s), "Connected to Phone; waiting for the game to start… · 1 core option differs");
        assert_eq!(EN.online_option_lines(&s), ["The core options differ on the two devices, the games may drift apart:", "region: NTSC here, PAL there"]);
        s.state = State::Playing { peer: "Phone".into(), ping_ms: Some(40) };
        s.options.push(diff("bios", "on", "off"));
        assert_eq!(PT.online_status(&s), "Jogando com Phone · ping 40 ms · 2 opções do core são diferentes");
        assert_eq!(
            PT.online_option_lines(&s),
            ["As opções do core são diferentes nos dois aparelhos, os jogos podem se separar:", "region: NTSC aqui, PAL lá", "bios: on aqui, off lá"]
        );
        // However many differ, the corner stays one count; the panel has them all.
        s.options = (0..20).map(|i| diff(&format!("k{i}"), "1", "2")).collect();
        assert_eq!(EN.online_status(&s), "Playing with Phone · ping 40 ms · 20 core options differ");
        assert_eq!(EN.online_option_lines(&s).len(), 21);
    }

    #[test]
    fn the_desync_names_every_option_that_differed() {
        let mut s = status(State::Playing { peer: "Phone".into(), ping_ms: Some(40) });
        // Differed at some point, all the same again now.
        s.differed = ["a", "b", "c", "d", "e"].map(String::from).to_vec();
        assert_eq!(EN.online_status(&s), "Playing with Phone · ping 40 ms", "nothing differs now: no warning");
        s.desync = Some(120);
        assert_eq!(
            EN.online_status(&s),
            "Playing with Phone · ping 40 ms · the games drifted apart at frame 120; stop and start again · core options that differed: a, b, c, 2 more"
        );
        assert!(PT.online_status(&s).ends_with(" · opções do core que eram diferentes: a, b, c, mais 2"), "{}", PT.online_status(&s));
        assert_eq!(EN.online_option_lines(&s), ["Core options that differed: a, b, c, d, e"]);
        assert_eq!(PT.online_option_lines(&s), ["Opções do core que eram diferentes: a, b, c, d, e"]);
    }

    #[test]
    fn long_keys_and_values_are_cut_on_screen() {
        assert_eq!(shorten("NTSC", 24), "NTSC");
        assert_eq!(shorten(&"x".repeat(24), 24), "x".repeat(24));
        assert_eq!(shorten(&"é".repeat(30), 24), "é".repeat(23) + "…");
        let mut s = status(State::Connected { peer: "Phone".into() });
        s.options = vec![online::OptionDiff { key: "k".repeat(100), here: "v".repeat(1000), there: "w".into() }];
        let line = &EN.online_option_lines(&s)[1];
        assert_eq!(*line, format!("{}…: {}… here, w there", "k".repeat(39), "v".repeat(23)));
    }

    #[test]
    fn every_core_error_code_has_a_text() {
        for t in [&EN, &PT] {
            let texts: Vec<String> = ErrorCode::ALL.into_iter().map(|c| t.core_error(&protocol::Error::new(c, "secret detail"))).collect();
            for (code, text) in ErrorCode::ALL.into_iter().zip(&texts) {
                assert!(!text.is_empty());
                // Only the general error shows the corehost's (English) detail.
                assert_eq!(text.contains("secret detail"), code == ErrorCode::Other, "{code:?}: {text}");
            }
            for (i, a) in texts.iter().enumerate() {
                assert!(texts[i + 1..].iter().all(|b| b != a), "{a:?} twice");
            }
        }
        for c in ErrorCode::ALL {
            let e = protocol::Error::new(c, "");
            assert_ne!(EN.core_error(&e), PT.core_error(&e), "{c:?}");
        }
    }

    #[test]
    fn core_replies_become_text() {
        let text = |t: &Strings, reply: &str| t.core_error(&protocol::parse_reply(reply).unwrap_err());
        assert_eq!(text(&PT, "err rom mGBA refused the ROM"), "o core não abriu este jogo");
        assert_eq!(text(&EN, "err no-reset"), "this core can't restart the game");
        assert_eq!(text(&EN, "err other x.state: access denied"), "the core failed: x.state: access denied");
        assert_eq!(text(&PT, "err"), "o core falhou", "empty message");
        assert_eq!(text(&EN, "err sparkle too shiny"), "the core failed: sparkle too shiny", "unknown code: the general error");
    }

    /// Capitals in the fields that the screens show as written (overlines).
    #[test]
    fn overlines_are_capitals() {
        for s in [&EN, &PT] {
            for o in [s.theme_using, s.editor_new_title, s.editor_edit_title, s.editor_preview, s.preview_meta] {
                assert_eq!(o, o.to_uppercase());
            }
        }
    }
}
