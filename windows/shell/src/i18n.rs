//! Every text the user reads, in English and Brazilian Portuguese.
//!
//! [`Strings`] has one field per text and the two languages are two values of
//! it, so a text missing in one of them doesn't build. Texts with values in
//! them (and plurals) are functions. The words follow the Android app
//! (`shell/src/main/res/values` and `values-pt-rBR`). Log messages stay out.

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
    /// otherwise the language Windows shows.
    pub fn from_env() -> Lang {
        Lang::pick(std::env::args().skip(1), system)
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
    pub nav_add: &'static str,
    pub nav_folder: &'static str,

    // ---- library ----
    pub row_recent: &'static str,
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
}

pub static EN: Strings = Strings {
    nav_games: "Games",
    nav_cores: "Cores",
    nav_theme: "Theme",
    nav_add: "Add",
    nav_folder: "Folder",

    row_recent: "Recently played",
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
};

pub static PT: Strings = Strings {
    nav_games: "Jogos",
    nav_cores: "Cores",
    nav_theme: "Tema",
    nav_add: "Adicionar",
    nav_folder: "Pasta",

    row_recent: "Jogados recentemente",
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
    }

    #[test]
    fn windows_language() {
        assert_eq!(Lang::from_langid(0x0416), Lang::Pt, "pt-BR");
        assert_eq!(Lang::from_langid(0x0816), Lang::Pt, "pt-PT");
        assert_eq!(Lang::from_langid(0x0409), Lang::En, "en-US");
        assert_eq!(Lang::from_langid(0x0C0A), Lang::En, "es-ES: English");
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
