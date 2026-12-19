//! Screens rendered without a window (iced_test), to check the layout:
//! `cargo test -- --ignored snapshots` writes PNGs to `target/snapshots`
//! (with `ICED_TEST_BACKEND=tiny-skia` no GPU is needed). Every screen is
//! shot in Portuguese and again in English (`en-` prefix), so a label that
//! doesn't fit in one language shows up next to the other.

use std::time::Duration;

use crate::app::testing::{self, running};
use crate::app::{App, Dialog, MenuItem, Screen, Shelf, Target};
use crate::i18n::Lang;
use crate::theme::{self, Palette, Slot};
use crate::{MANROPE_BOLD, MANROPE_EXTRABOLD, MANROPE_MEDIUM, states, style};

fn shoot(app: &App, prefix: &str, name: &str) {
    let name = format!("{prefix}{name}");
    let settings = iced::Settings {
        fonts: vec![MANROPE_MEDIUM.into(), MANROPE_BOLD.into(), MANROPE_EXTRABOLD.into()],
        default_font: style::font(style::MEDIUM),
        ..iced::Settings::default()
    };
    let mut ui = iced_test::Simulator::with_size(settings, (1280.0, 720.0), app.view());
    let snap = ui.snapshot(&app.theme()).expect("snapshot");
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/snapshots");
    for renderer in ["tiny-skia", "wgpu"] {
        let _ = std::fs::remove_file(dir.join(format!("{name}-{renderer}.png")));
    }
    assert!(snap.matches_image(dir.join(format!("{name}.png"))).expect("png"));
}

/// Animations already finished (the app "opened" a while ago).
fn settle(app: &mut App) {
    app.now += Duration::from_secs(5);
}

#[test]
#[ignore = "writes PNGs; run with --ignored"]
fn snapshots() {
    for (lang, prefix) in [(Lang::Pt, ""), (Lang::En, "en-")] {
        shoot_all(lang, prefix);
    }
}

fn shoot_all(lang: Lang, prefix: &str) {
    let mut app = testing::app_in(lang, "graphite", true);
    settle(&mut app);
    shoot(&app, prefix, "library");

    // Keyboard: focus on Play, then on a tile in the second row.
    app.cursor = Some(Target::Play);
    shoot(&app, prefix, "library-play");
    app.cursor = Some(Target::Tile(app.rows()[1].shelf.clone(), app.rows()[1].games[0].path.clone()));
    app.selected = Some(app.rows()[1].games[0].path.clone());
    app.show((app.t.games_added)(2));
    shoot(&app, prefix, "library-focus");
    app.toast = None;
    app.cursor = None;

    // Cross-fade halfway.
    app.hero_prev = Some(app.library.games[0].path.clone());
    app.selected = Some(app.library.games[3].path.clone());
    app.hero_at = app.now - Duration::from_millis(110);
    shoot(&app, prefix, "library-crossfade");
    settle(&mut app);

    app.dialog = Some(Dialog::Details(app.library.games[0].path.clone()));
    app.cursor = Some(Target::DialogPlay);
    shoot(&app, prefix, "details");
    app.dialog = None;
    app.cursor = None;

    // Search: typing in the field, then nothing found.
    app.query = "night".into();
    app.cursor = Some(Target::Search);
    shoot(&app, prefix, "library-search");
    app.query = "zzz".into();
    shoot(&app, prefix, "library-search-none");
    app.query.clear();
    app.cursor = None;

    // Two favorites: their row above the consoles, and the button in the details.
    for i in [0, 3] {
        let p = app.library.games[i].path.clone();
        app.library.set_favorite(&p, true);
    }
    app.cursor = Some(Target::Tile(Shelf::Favorites, app.library.games[3].path.clone()));
    shoot(&app, prefix, "library-favorites");
    app.dialog = Some(Dialog::Details(app.library.games[0].path.clone()));
    app.cursor = Some(Target::DialogFavorite);
    shoot(&app, prefix, "details-favorite");
    app.dialog = None;
    app.cursor = None;

    app.screen = Screen::Cores;
    shoot(&app, prefix, "cores");
    app.screen = Screen::Theme;
    shoot(&app, prefix, "theme");

    // User palette in use, with the editor open on top of it.
    let mine = app.store.put(Palette { id: String::new(), name: (app.t.theme_default_name)(1), ..theme::presets()[3].clone() });
    app.colors = theme::derive(&app.store.active);
    app.cursor = Some(Target::Palette(mine.id.clone()));
    shoot(&app, prefix, "theme-custom");
    app.cursor = Some(Target::ThemeMain);
    let _ = app.update(crate::app::Message::Click(Target::ThemeMain));
    app.cursor = Some(Target::Hue);
    shoot(&app, prefix, "editor");
    {
        let e = testing::editor(&mut app);
        e.slot = Slot::Text;
        e.hex = "15171B".into();
        e.draft = e.draft.clone().with(Slot::Text, 0x15171B);
    }
    shoot(&app, prefix, "editor-unreadable");
    app.editor = None;
    app.dialog = Some(Dialog::DeletePalette(mine.id.clone()));
    app.cursor = Some(Target::DeleteNo);
    shoot(&app, prefix, "delete-palette");
    app.dialog = None;

    // Options: the languages and the keys, then one button waiting for its new key.
    app.screen = Screen::Settings;
    app.cursor = None;
    shoot(&app, prefix, "settings");
    app.settings.keys.assign(5, "ShiftLeft");
    app.cursor = Some(Target::GameKey(4));
    app.waiting_key = Some(4);
    shoot(&app, prefix, "settings-waiting");
    app.waiting_key = None;
    app.settings = Default::default();

    let mut paper = testing::app_in(lang, "paper", true);
    settle(&mut paper);
    shoot(&paper, prefix, "library-paper");
    let mut empty = testing::app_in(lang, "midnight", false);
    settle(&mut empty);
    shoot(&empty, prefix, "empty");
    empty.cores.clear();
    shoot(&empty, prefix, "no-cores");

    // Game menu, with the slots row open (one occupied, one asking for confirmation).
    let mut game = testing::app_in(lang, "graphite", true);
    running(&mut game, true);
    settle(&mut game);
    shoot(&game, prefix, "game-menu");
    {
        let r = game.running.as_mut().unwrap();
        r.expanded = Some(MenuItem::SaveState);
        let frame = r.frame.clone();
        r.slots = (0..states::SLOTS)
            .map(|i| states::Slot {
                state: format!("slot{i}.state").into(),
                thumb: format!("slot{i}.png").into(),
                saved_at: (i < 2).then(|| states::now() - 3600 * (i as u64 + 1)),
                image: if i < 2 { frame.clone() } else { None },
            })
            .collect();
        r.confirm_slot = Some(1);
    }
    game.cursor = Some(Target::StateSlot(1));
    shoot(&game, prefix, "game-slots");
    game.running.as_mut().unwrap().expanded = Some(MenuItem::SwitchCore);
    game.cursor = Some(Target::SwitchCore("mgba_libretro"));
    shoot(&game, prefix, "game-cores");
    game.running.as_mut().unwrap().expanded = Some(MenuItem::Speed);
    game.cursor = Some(Target::Speed(2));
    shoot(&game, prefix, "game-speed");
    // Core options: a long list, scrolled to the focus, with a long name that wraps.
    {
        let r = game.running.as_mut().unwrap();
        r.expanded = Some(MenuItem::CoreOptions);
        r.options = (0..40)
            .map(|i| crate::core_options::CoreOption {
                key: format!("core_option_{i}"),
                desc: if i == 3 { "Internal resolution for the hardware renderer (needs a restart of the game)".into() } else { format!("Option {i}") },
                value: if i % 3 == 0 { "enabled".into() } else { "1x (native)".into() },
                values: vec!["enabled".into(), "1x (native)".into()],
            })
            .collect();
    }
    game.cursor = Some(Target::CoreOption(3));
    shoot(&game, prefix, "game-options");
    game.running.as_mut().unwrap().options.clear();
    game.cursor = Some(Target::OptionsReset);
    shoot(&game, prefix, "game-options-none");
    game.running.as_mut().unwrap().expanded = Some(MenuItem::Online);
    game.cursor = Some(Target::NetHost);
    shoot(&game, prefix, "game-online");
    game.running.as_mut().unwrap().menu = None;
    shoot(&game, prefix, "game");
    // Fast forward: the speed in the corner.
    game.running.as_mut().unwrap().speed_now = 3.0;
    shoot(&game, prefix, "game-fast");
}
