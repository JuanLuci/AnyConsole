//! Library: the search field and the hero game fixed on top, and the rows
//! scrolling below (the focused one sits at the top, see `App::scroll_to_focus`).

use iced::widget::{Space, button, column, container, image, row, scrollable, stack, text_input};
use iced::{Alignment, Color, Length, Padding};

use super::{El, Kind, action, alpha, icon, label, ring};
use crate::app::{self, App, Message, Shelf, Target, text_input_id};
use crate::catalog;
use crate::icons::Icon;
use crate::library::{self, Game};
use crate::style::{self, BOLD, EXTRA_BOLD, MEDIUM, size};

/// Height of a row (title, tile with outline, name) and horizontal step of a
/// tile, to scroll to the focus without measuring the layout.
pub const ROW_HEIGHT: f32 = 180.0;
const TILE_GAP: f32 = 16.0;
pub const TILE_PITCH: f32 = style::TILE.0 + 6.0 + TILE_GAP;
pub const ROWS_ID: &str = "rows";
const ART: (f32, f32) = (352.0, 198.0);

pub fn row_id(i: usize) -> iced::widget::Id {
    iced::widget::Id::from(format!("row-{i}"))
}

pub fn view(app: &App) -> El<'_> {
    let c = app.colors;
    let t = app.t;
    if app.cores.is_empty() {
        return empty_state(
            app,
            t.no_cores_title,
            t.no_cores_body.into(),
            action(app, Target::Rescan, Some(Icon::Refresh), t.rescan, Kind::Primary),
        );
    }
    if app.library.games.is_empty() {
        let exts: Vec<String> = catalog::extensions(&app.cores).iter().map(|e| format!(".{e}")).collect();
        return empty_state(
            app,
            t.no_games_title,
            (t.no_games_body)(&exts.join(" ")),
            row![
                action(app, Target::AddGame, Some(Icon::Add), t.add_game, Kind::Primary),
                action(app, Target::AddFolder, Some(Icon::Folder), t.add_folder, Kind::Ghost),
            ]
            .spacing(12)
            .into(),
        );
    }

    let header: El = match app.featured() {
        Some(g) => hero(app, g),
        None => Space::new().into(),
    };
    let mut rows = column![];
    let found = app.rows();
    if found.is_empty() {
        // Only a search gets here: without one, every game is in its console's row.
        rows = rows.push(label(t.search_none, size::BODY, MEDIUM, c.text_secondary));
    }
    for (i, r) in found.into_iter().enumerate() {
        let shelf = r.shelf;
        let tiles = row(r.games.into_iter().map(|g| tile(app, &shelf, g))).spacing(TILE_GAP);
        rows = rows.push(
            column![
                label(r.name, size::HEADING, BOLD, c.text),
                scrollable(tiles).id(row_id(i)).direction(scrollable::Direction::Horizontal(scrollable::Scrollbar::new().width(0).scroller_width(0))),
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
    column![search(app), header, list].spacing(24).padding(Padding { top: 28.0, right: style::MARGIN, bottom: 0.0, left: style::MARGIN }).into()
}

/// Filters the rows by title as you type (see `App::rows`).
fn search(app: &App) -> El<'_> {
    let c = app.colors;
    let field = text_input(app.t.search_hint, &app.query)
        .id(text_input_id(&Target::Search))
        .on_input(Message::Query)
        .font(style::font(MEDIUM))
        .size(size::BODY)
        .padding([10, 12])
        .style(style::text_field(c));
    // The magnifier gets the same room from the outline as the text has.
    let content = row![icon(Icon::Search, 18.0, c.text_muted), field]
        .spacing(10)
        .align_y(Alignment::Center)
        .padding(Padding { left: 12.0, ..Padding::ZERO })
        .width(420);
    ring(app, &Target::Search, style::RADIUS_BUTTON, content)
}

fn empty_state<'a>(app: &App, title: &'a str, body: String, button: El<'a>) -> El<'a> {
    let c = app.colors;
    let col = column![
        iced::widget::svg(crate::icons::handle(Icon::Illustration))
            .width(240)
            .height(140)
            .style(move |_, _| iced::widget::svg::Style { color: Some(c.text_muted) }),
        Space::new().height(12),
        label(title, size::TITLE, EXTRA_BOLD, c.text),
        label(body, size::BODY, MEDIUM, c.text_secondary).width(520).center(),
        Space::new().height(8),
        button,
    ]
    .spacing(10)
    .align_x(Alignment::Center);
    container(col).center(Length::Fill).into()
}

/// Hero text (overline, title, core) with opacity `a`.
fn hero_text<'a>(app: &'a App, g: &'a Game, a: f32) -> El<'a> {
    let c = app.colors;
    let console = catalog::console(&g.console);
    let overline = format!("{} · {}", console.short, library::played_ago(app.t, g.last_played, library::now())).to_uppercase();
    column![
        label(overline, size::OVERLINE, BOLD, alpha(c.text_secondary, a)),
        label(g.title.as_str(), size::DISPLAY, EXTRA_BOLD, alpha(c.text, a)),
        label(app.core_name(&g.core), size::BODY, MEDIUM, alpha(c.text_secondary, a)),
    ]
    .spacing(6)
    .into()
}

fn hero_art<'a>(app: &'a App, g: &'a Game, a: f32) -> El<'a> {
    match app.covers.get(&g.title) {
        Some(h) => image(h.clone()).width(ART.0).height(ART.1).border_radius(style::RADIUS_PANEL).opacity(a).into(),
        None => Space::new().width(ART.0).height(ART.1).into(),
    }
}

fn hero<'a>(app: &'a App, g: &'a Game) -> El<'a> {
    // Hero switch: 220 ms cross-fade on the text and the art.
    let t = app::progress(app.now, app.hero_at, app::HERO_FADE);
    let prev = app.hero_prev.as_ref().and_then(|p| app.game(p)).filter(|_| t < 1.0);
    let (text, art): (El, El) = match prev {
        Some(p) => (stack![hero_text(app, p, 1.0 - t), hero_text(app, g, t)].into(), stack![hero_art(app, p, 1.0 - t), hero_art(app, g, t)].into()),
        None => (hero_text(app, g, 1.0), hero_art(app, g, 1.0)),
    };
    let play = if g.last_played.is_some() { app.t.resume_game } else { app.t.play };
    let buttons = row![
        action(app, Target::Play, Some(Icon::Play), play, Kind::Primary),
        action(app, Target::Details, Some(Icon::Info), app.t.details, Kind::Ghost),
    ]
    .spacing(8);
    let texts = column![text, Space::new().height(8), buttons].width(Length::Fill);
    row![texts, art].spacing(24).align_y(Alignment::Center).into()
}

fn tile<'a>(app: &'a App, shelf: &Shelf, g: &'a Game) -> El<'a> {
    let c = app.colors;
    let t = Target::Tile(shelf.clone(), g.path.clone());
    // Focused: the cursor's tile, or (without keyboard) the hero's.
    let focused = app.focused(&t) || (app.cursor.is_none() && app.selected.as_ref() == Some(&g.path));
    let (w, h) = style::TILE;
    let art: El = match app.covers.get(&g.title) {
        Some(handle) => image(handle.clone()).width(w).height(h).border_radius(style::RADIUS_TILE).into(),
        None => Space::new().width(w).height(h).into(),
    };
    let short = catalog::console(&g.console).short;
    let cover = stack![
        art,
        container(label(short, size::OVERLINE, BOLD, Color { a: 0.75, ..Color::WHITE })).width(w).height(h).align_y(Alignment::End).padding(10),
    ];
    column![
        button(cover).on_press(app::Message::Click(t)).padding(3).style(style::tile(c, focused)),
        container(label(g.title.as_str(), size::LABEL, if focused { BOLD } else { MEDIUM }, if focused { c.text } else { c.text_secondary }))
            .width(w)
            .padding(Padding { left: 3.0, ..Padding::ZERO }),
    ]
    .spacing(6)
    .into()
}
