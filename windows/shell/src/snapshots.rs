//! Screens rendered without a window (iced_test), to check the layout:
//! `cargo test -- --ignored snapshots` writes PNGs to `target/snapshots`
//! (with `ICED_TEST_BACKEND=tiny-skia` no GPU is needed).

use std::time::Duration;

use crate::app::testing::{self, running};
use crate::app::{App, Dialog, MenuItem, Screen, Target};
use crate::theme::{self, Palette, Slot};
use crate::{MANROPE_BOLD, MANROPE_EXTRABOLD, MANROPE_MEDIUM, states, style};

fn shoot(app: &App, name: &str) {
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
#[ignore = "grava PNGs; rodar com --ignored"]
fn snapshots() {
    let mut app = testing::app("graphite", true);
    settle(&mut app);
    shoot(&app, "library");

    // Keyboard: focus on Play, then on a tile in the second row.
    app.cursor = Some(Target::Play);
    shoot(&app, "library-play");
    app.cursor = Some(Target::Tile(app.rows()[1].1[0].path.clone()));
    app.selected = Some(app.rows()[1].1[0].path.clone());
    app.show("2 jogos adicionados");
    shoot(&app, "library-focus");
    app.toast = None;
    app.cursor = None;

    // Cross-fade halfway.
    app.hero_prev = Some(app.library.games[0].path.clone());
    app.selected = Some(app.library.games[3].path.clone());
    app.hero_at = app.now - Duration::from_millis(110);
    shoot(&app, "library-crossfade");
    settle(&mut app);

    app.dialog = Some(Dialog::Details(app.library.games[0].path.clone()));
    app.cursor = Some(Target::DialogPlay);
    shoot(&app, "details");
    app.dialog = None;
    app.cursor = None;

    app.screen = Screen::Cores;
    shoot(&app, "cores");
    app.screen = Screen::Theme;
    shoot(&app, "theme");

    // User palette in use, with the editor open on top of it.
    let mine = app.store.put(Palette { id: String::new(), name: "Minha paleta 1".into(), ..theme::presets()[3].clone() });
    app.colors = theme::derive(&app.store.active);
    app.cursor = Some(Target::Palette(mine.id.clone()));
    shoot(&app, "theme-custom");
    app.cursor = Some(Target::ThemeMain);
    let _ = app.update(crate::app::Message::Click(Target::ThemeMain));
    app.cursor = Some(Target::Hue);
    shoot(&app, "editor");
    {
        let e = testing::editor(&mut app);
        e.slot = Slot::Text;
        e.hex = "15171B".into();
        e.draft = e.draft.clone().with(Slot::Text, 0x15171B);
    }
    shoot(&app, "editor-unreadable");
    app.editor = None;
    app.dialog = Some(Dialog::DeletePalette(mine.id.clone()));
    app.cursor = Some(Target::DeleteNo);
    shoot(&app, "delete-palette");
    app.dialog = None;

    let mut paper = testing::app("paper", true);
    settle(&mut paper);
    shoot(&paper, "library-paper");
    let mut empty = testing::app("midnight", false);
    settle(&mut empty);
    shoot(&empty, "empty");
    empty.cores.clear();
    shoot(&empty, "no-cores");

    // Game menu, with the slots row open (one occupied, one asking for confirmation).
    let mut game = testing::app("graphite", true);
    running(&mut game, true);
    settle(&mut game);
    shoot(&game, "game-menu");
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
    shoot(&game, "game-slots");
    game.running.as_mut().unwrap().expanded = Some(MenuItem::SwitchCore);
    game.cursor = Some(Target::SwitchCore("mgba_libretro"));
    shoot(&game, "game-cores");
    game.running.as_mut().unwrap().menu = None;
    shoot(&game, "game");
}
