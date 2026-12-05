//! As telas: biblioteca (trilho, destaque, fileiras), cores, tema e o jogo
//! com o menu de pausa. Layout e tokens de `docs/design.md`.

use iced::widget::{Space, button, column, container, image, row, scrollable, stack, svg, text};
use iced::{Alignment, Color, ContentFit, Element, Length, Padding};

use crate::app::{App, MENU, MenuItem, Message, Screen};
use crate::catalog;
use crate::icons::{self, Icon};
use crate::library::{self, Game};
use crate::style::{self, BOLD, EXTRA_BOLD, MEDIUM, size};
use crate::theme::{self, Colors};

type El<'a> = Element<'a, Message>;

fn label<'a>(s: impl text::IntoFragment<'a>, sz: f32, weight: iced::font::Weight, color: Color) -> text::Text<'a> {
    text(s).size(sz).font(style::font(weight)).color(color)
}

fn icon<'a>(i: Icon, sz: f32, color: Color) -> El<'a> {
    svg(icons::handle(i))
        .width(sz)
        .height(sz)
        .style(move |_, _| svg::Style { color: Some(color) })
        .into()
}

pub fn view(app: &App) -> El<'_> {
    let c = app.colors;
    let screen: El = match &app.running {
        Some(_) => game(app),
        None => row![rail(app), content(app)].height(Length::Fill).into(),
    };
    let mut layers = vec![container(screen).width(Length::Fill).height(Length::Fill).style(style::background(c)).into()];
    if let Some(p) = &app.starting {
        let title = app.library.games.iter().find(|g| &g.path == p).map_or("", |g| g.title.as_str());
        layers.push(
            container(
                container(label(format!("Abrindo {title}…"), size::HEADING, BOLD, c.text))
                    .padding([14, 20])
                    .style(style::toast(c)),
            )
            .center(Length::Fill)
            .into(),
        );
    }
    if let Some(t) = &app.toast {
        layers.push(
            container(container(label(t.as_str(), size::BODY, MEDIUM, c.text)).padding([12, 18]).style(style::toast(c)))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::End)
                .padding(24)
                .into(),
        );
    }
    stack(layers).into()
}

// ---- trilho ----

fn rail(app: &App) -> El<'_> {
    let c = app.colors;
    let item = |i: Icon, name: &'static str, target: Screen| -> El {
        let active = app.screen == target;
        let content = column![icon(i, 24.0, if active { c.text } else { c.text_muted }), label(name, size::CAPTION, MEDIUM, if active { c.text } else { c.text_muted })]
            .spacing(6)
            .width(Length::Fill)
            .align_x(Alignment::Center);
        let bar: El = if active {
            container(Space::new().width(3).height(28)).style(style::accent_bar(c)).into()
        } else {
            Space::new().width(3).height(28).into()
        };
        row![
            bar,
            button(content)
                .on_press(Message::Nav(target))
                .padding([8, 0])
                .width(Length::Fill)
                .style(style::rail_item(c, active)),
        ]
        .align_y(Alignment::Center)
        .spacing(4)
        .into()
    };
    let add = button(
        column![icon(Icon::Add, 24.0, c.text_muted), label("Adicionar", size::CAPTION, MEDIUM, c.text_muted)]
            .spacing(6)
            .width(Length::Fill)
            .align_x(Alignment::Center),
    )
    .on_press(Message::AddGames)
    .padding([8, 0])
    .width(Length::Fill)
    .style(style::rail_item(c, false));
    container(
        column![
            item(Icon::Games, "Jogos", Screen::Library),
            item(Icon::Cores, "Cores", Screen::Cores),
            item(Icon::Theme, "Tema", Screen::Theme),
            Space::new().height(Length::Fill),
            row![Space::new().width(7), add],
        ]
        .spacing(12)
        .padding(Padding { top: 28.0, bottom: 20.0, left: 0.0, right: 4.0 }),
    )
    .width(style::RAIL_WIDTH)
    .height(Length::Fill)
    .into()
}

fn content(app: &App) -> El<'_> {
    match app.screen {
        Screen::Library => library_screen(app),
        Screen::Cores => cores_screen(app),
        Screen::Theme => theme_screen(app),
    }
}

// ---- biblioteca ----

fn empty_state<'a>(c: Colors, title: &'a str, body: String, action: Option<(&'a str, Message)>) -> El<'a> {
    let mut col = column![label(title, size::TITLE, EXTRA_BOLD, c.text), label(body, size::BODY, MEDIUM, c.text_secondary).width(480).center()]
        .spacing(10)
        .align_x(Alignment::Center);
    if let Some((name, msg)) = action {
        col = col.push(Space::new().height(8)).push(
            button(label(name, size::LABEL, BOLD, c.on_accent)).on_press(msg).padding([12, 20]).style(style::primary(c)),
        );
    }
    container(col).center(Length::Fill).into()
}

fn library_screen(app: &App) -> El<'_> {
    let c = app.colors;
    if app.cores.is_empty() {
        return empty_state(
            c,
            "Instale seu primeiro core",
            "Cada emulador é uma DLL libretro na pasta \"cores\", ao lado do AnyConsole. Coloque uma lá (ex.: mgba_libretro.dll) e abra o app de novo.".into(),
            None,
        );
    }
    if app.library.games.is_empty() {
        let exts: Vec<String> = catalog::extensions(&app.cores).iter().map(|e| format!(".{e}")).collect();
        return empty_state(
            c,
            "Adicione seu primeiro jogo",
            format!("Escolha um arquivo ou arraste pra janela. Os cores instalados abrem {}.", exts.join(" ")),
            Some(("Adicionar jogo", Message::AddGames)),
        );
    }

    // O destaque fica parado; as fileiras rolam embaixo dele, e a em foco
    // encosta no topo da lista (ver `App::scroll_to_focus`).
    let header: El = match app.featured() {
        Some(g) => featured(app, g),
        None => Space::new().into(),
    };
    let mut rows = column![];
    for (i, (name, games)) in app.rows().into_iter().enumerate() {
        let tiles = row(games.into_iter().map(|g| tile(app, g))).spacing(TILE_GAP);
        rows = rows.push(
            column![
                label(name, size::HEADING, BOLD, c.text),
                scrollable(tiles)
                    .id(row_id(i))
                    .direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::new().width(0).scroller_width(0))),
            ]
            .spacing(10)
            .height(ROW_HEIGHT),
        );
    }
    let list = scrollable(rows.padding(Padding { bottom: 32.0, ..Padding::ZERO }))
        .id(ROWS_ID)
        .direction(scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(0).scroller_width(0)))
        .height(Length::Fill)
        .width(Length::Fill);
    column![header, list]
        .spacing(24)
        .padding(Padding { top: 28.0, right: style::MARGIN, bottom: 0.0, left: style::MARGIN })
        .into()
}

/// Altura de uma fileira (título, tile com contorno, nome) e passo de um
/// tile na horizontal, pra rolar até o foco sem medir o layout.
pub const ROW_HEIGHT: f32 = 180.0;
const TILE_GAP: f32 = 16.0;
pub const TILE_PITCH: f32 = style::TILE.0 + 6.0 + TILE_GAP;
pub const ROWS_ID: &str = "rows";

pub fn row_id(i: usize) -> iced::widget::Id {
    iced::widget::Id::from(format!("row-{i}"))
}

fn featured<'a>(app: &'a App, g: &'a Game) -> El<'a> {
    let c = app.colors;
    let console = catalog::console(&g.console);
    let core = app.cores.iter().find(|k| k.file == g.core).map_or(g.core.as_str(), |k| k.name);
    let overline = format!("{} · {}", console.short, library::played_ago(g.last_played, library::now())).to_uppercase();
    let play = button(
        row![icon(Icon::Play, 16.0, c.on_accent), label(if g.last_played.is_some() { "Continuar" } else { "Jogar" }, size::LABEL, BOLD, c.on_accent)]
            .spacing(10)
            .align_y(Alignment::Center),
    )
    .on_press(Message::Play(g.path.clone()))
    .padding([12, 22])
    .style(style::primary(c));
    let remove = button(label("Remover", size::LABEL, BOLD, c.text))
        .on_press(Message::Remove(g.path.clone()))
        .padding([12, 22])
        .style(style::ghost(c));
    let texts = column![
        label(overline, size::OVERLINE, BOLD, c.text_secondary),
        label(g.title.as_str(), size::DISPLAY, EXTRA_BOLD, c.text),
        label(core, size::BODY, MEDIUM, c.text_secondary),
        Space::new().height(10),
        row![play, remove].spacing(12),
    ]
    .spacing(6)
    .width(Length::Fill);
    let art: El = match app.covers.get(&g.title) {
        Some(h) => image(h.clone()).width(352).height(198).border_radius(style::RADIUS_PANEL).into(),
        None => Space::new().width(352).height(198).into(),
    };
    row![texts, art].spacing(24).align_y(Alignment::Center).into()
}

fn tile<'a>(app: &'a App, g: &'a Game) -> El<'a> {
    let c = app.colors;
    let focused = app.focus.as_ref() == Some(&g.path);
    let (w, h) = style::TILE;
    let art: El = match app.covers.get(&g.title) {
        Some(handle) => image(handle.clone()).width(w).height(h).border_radius(style::RADIUS_TILE).into(),
        None => Space::new().width(w).height(h).into(),
    };
    let short = catalog::console(&g.console).short;
    let cover = stack![
        art,
        container(label(short, size::OVERLINE, BOLD, Color { a: 0.75, ..Color::WHITE }))
            .width(w)
            .height(h)
            .align_y(Alignment::End)
            .padding(10),
    ];
    let body = column![
        button(cover).on_press(Message::Tile(g.path.clone())).padding(3).style(style::tile(c, focused)),
        container(label(g.title.as_str(), size::LABEL, if focused { BOLD } else { MEDIUM }, if focused { c.text } else { c.text_secondary }))
            .width(w)
            .padding(Padding { left: 3.0, ..Padding::ZERO }),
    ]
    .spacing(6);
    body.into()
}

// ---- cores ----

fn cores_screen(app: &App) -> El<'_> {
    let c = app.colors;
    let mut col = column![
        label("Cores", size::TITLE, EXTRA_BOLD, c.text),
        label("Cada emulador é uma DLL libretro separada, que roda no próprio processo.", size::BODY, MEDIUM, c.text_secondary),
        Space::new().height(8),
    ]
    .spacing(6)
    .padding(Padding { top: 28.0, right: style::MARGIN, bottom: 32.0, left: style::MARGIN });
    for spec in catalog::CORES {
        let installed = app.cores.iter().find(|k| k.file == spec.file);
        let mut consoles: Vec<&str> = Vec::new();
        for (_, id) in spec.exts {
            let short = catalog::console(id).short;
            if !consoles.contains(&short) {
                consoles.push(short);
            }
        }
        let exts: Vec<String> = spec.exts.iter().map(|(e, _)| format!(".{e}")).collect();
        let (state, color) = match installed {
            Some(_) => ("Pronto".to_string(), c.success),
            None => (format!("Falta {}.dll", spec.file), c.text_muted),
        };
        let detail = match installed {
            Some(k) => k.path.display().to_string(),
            None => "Coloque a DLL na pasta \"cores\" ao lado do AnyConsole".to_string(),
        };
        col = col.push(
            container(
                row![
                    container(label(consoles.join(" · "), size::LABEL, EXTRA_BOLD, c.text)).width(96),
                    column![
                        label(spec.name, size::HEADING, BOLD, c.text),
                        label(exts.join(" "), size::CAPTION, MEDIUM, c.text_secondary),
                        label(detail, size::CAPTION, MEDIUM, c.text_muted),
                    ]
                    .spacing(4)
                    .width(Length::Fill),
                    label(state, size::LABEL, BOLD, color),
                ]
                .spacing(16)
                .align_y(Alignment::Center),
            )
            .padding(16)
            .style(style::card(c)),
        );
    }
    if app.corehost.is_none() {
        col = col.push(label("Não achei o anyconsole-corehost.exe: sem ele nenhum jogo abre.", size::BODY, BOLD, c.danger));
    }
    scrollable(col.spacing(12)).height(Length::Fill).width(Length::Fill).into()
}

// ---- tema ----

fn swatch(p: &theme::Palette) -> El<'static> {
    let d = theme::derive(p);
    let block = |color: Color, w: f32, h: f32, r: f32| -> El<'static> {
        container(Space::new().width(w).height(h))
            .style(move |_| container::Style {
                background: Some(color.into()),
                border: iced::Border { radius: r.into(), ..Default::default() },
                ..Default::default()
            })
            .into()
    };
    // Miniatura da biblioteca: trilho, título, botão e dois tiles.
    container(
        row![
            column![block(d.text_muted, 10.0, 10.0, 3.0), block(d.text_muted, 10.0, 10.0, 3.0)].spacing(6).width(22),
            column![
                block(d.text, 90.0, 10.0, 3.0),
                block(d.text_secondary, 60.0, 6.0, 3.0),
                block(d.accent, 44.0, 14.0, 4.0),
                row![block(d.surface_raised, 52.0, 30.0, 5.0), block(d.surface, 52.0, 30.0, 5.0)].spacing(6),
            ]
            .spacing(6),
        ]
        .spacing(8)
        .padding(12),
    )
    .style(move |_| container::Style {
        background: Some(d.background.into()),
        border: iced::Border { radius: style::RADIUS_TILE.into(), color: d.line, width: 1.0 },
        ..Default::default()
    })
    .into()
}

fn theme_screen(app: &App) -> El<'_> {
    let c = app.colors;
    let cards = theme::presets().into_iter().map(|p| {
        let current = p.id == app.palette.id;
        let name = theme::preset_name(&p.id);
        let caption = if current { format!("{name} · em uso") } else { name.to_string() };
        let id = p.id.clone();
        column![
            button(swatch(&p)).on_press(Message::SetPalette(id)).padding(3).style(style::tile(c, current)),
            container(label(caption, size::LABEL, BOLD, if current { c.text } else { c.text_secondary }))
                .padding(Padding { left: 3.0, ..Padding::ZERO }),
        ]
        .spacing(6)
        .into()
    });
    let grid = row(cards).spacing(16).wrap();
    scrollable(
        column![
            label("Tema", size::TITLE, EXTRA_BOLD, c.text),
            label("A paleta vale pro app inteiro e muda na hora.", size::BODY, MEDIUM, c.text_secondary),
            Space::new().height(8),
            grid,
        ]
        .spacing(6)
        .padding(Padding { top: 28.0, right: style::MARGIN, bottom: 32.0, left: style::MARGIN }),
    )
    .height(Length::Fill)
    .width(Length::Fill)
    .into()
}

// ---- jogo ----

fn game(app: &App) -> El<'_> {
    let c = app.colors;
    let Some(r) = &app.running else { return Space::new().into() };
    let screen: El = match &r.frame {
        Some(h) => image(h.clone())
            .content_fit(ContentFit::Contain)
            .filter_method(image::FilterMethod::Nearest)
            .width(Length::Fill)
            .height(Length::Fill)
            .opacity(if r.menu.is_some() { 0.4_f32 } else { 1.0 })
            .into(),
        None => Space::new().width(Length::Fill).height(Length::Fill).into(),
    };
    let frame = container(screen).center(Length::Fill).style(style::black);
    let Some(focus) = r.menu else { return frame.into() };

    let console = catalog::console(&r.game.console).short;
    let core = app.cores.iter().find(|k| k.file == r.game.core).map_or(r.game.core.as_str(), |k| k.name);
    let mut items = column![
        label(r.game.title.as_str(), size::TITLE, EXTRA_BOLD, c.text),
        label(format!("{console} · {core}"), size::CAPTION, MEDIUM, c.text_secondary),
        Space::new().height(16),
    ]
    .spacing(4);
    for (i, item) in MENU.iter().enumerate() {
        let name = match item {
            MenuItem::Continue => "Continuar",
            MenuItem::SaveState => "Salvar estado",
            MenuItem::LoadState => "Carregar estado",
            MenuItem::Reset => "Reiniciar",
            MenuItem::Exit => "Sair do jogo",
        };
        items = items.push(
            button(label(name, size::BODY, BOLD, if *item == MenuItem::Exit { c.danger } else { c.text }))
                .on_press(Message::Menu(*item))
                .width(Length::Fill)
                .padding([12, 16])
                .style(style::menu_item(c, i == focus)),
        );
    }
    if let Some(n) = &r.notice {
        items = items.push(Space::new().height(8)).push(label(n.as_str(), size::CAPTION, MEDIUM, c.text_secondary));
    }
    items = items.push(Space::new().height(Length::Fill)).push(label(
        "Esc ou Select + Start abre este menu",
        size::CAPTION,
        MEDIUM,
        c.text_muted,
    ));
    let panel = container(items).width(320).height(Length::Fill).padding(24).style(style::panel(c));
    stack![frame, container(panel).padding(16).height(Length::Fill)].into()
}
