//! The screens. Layout and tokens from `docs/design.md`; each screen in its own file.

mod cores;
mod dialog;
mod game;
mod library;
mod settings;
mod themes;

use iced::widget::{Space, button, column, container, mouse_area, opaque, row, stack, svg, text};
use iced::{Alignment, Color, Element, Length, Padding};

use crate::app::{self, App, Message, Screen, Target};
use crate::icons::{self, Icon};
use crate::style::{self, MEDIUM, size};
use crate::theme::Colors;

pub use game::OPTIONS_ID;
pub use library::{ROW_HEIGHT, ROWS_ID, TILE_PITCH, row_id};

pub type El<'a> = Element<'a, Message>;

pub fn label<'a>(s: impl text::IntoFragment<'a>, sz: f32, weight: iced::font::Weight, color: Color) -> text::Text<'a> {
    text(s).size(sz).font(style::font(weight)).color(color)
}

pub fn icon<'a>(i: Icon, sz: f32, color: Color) -> El<'a> {
    svg(icons::handle(i)).width(sz).height(sz).style(move |_, _| svg::Style { color: Some(color) }).into()
}

/// Focus outline around any target.
pub fn ring<'a>(app: &App, t: &Target, radius: f32, content: impl Into<El<'a>>) -> El<'a> {
    container(content).padding(3).style(style::focus_ring(app.colors, app.focused(t), radius)).into()
}

#[derive(Clone, Copy)]
pub enum Kind {
    Primary,
    Ghost,
    Danger,
}

/// Button with icon and text, already with the focus outline.
pub fn action<'a>(app: &App, t: Target, i: Option<Icon>, name: &'a str, kind: Kind) -> El<'a> {
    action_enabled(app, t, i, name, kind, true)
}

pub fn action_enabled<'a>(app: &App, t: Target, i: Option<Icon>, name: &'a str, kind: Kind, enabled: bool) -> El<'a> {
    let c = app.colors;
    let fg = match kind {
        Kind::Primary => c.on_accent,
        Kind::Danger if c.is_dark => Color::from_rgb8(0x10, 0x12, 0x16),
        Kind::Danger => Color::WHITE,
        Kind::Ghost => c.text,
    };
    let fg = if enabled { fg } else { alpha(fg, 0.5) };
    let mut content = row![].spacing(10).align_y(Alignment::Center);
    if let Some(i) = i {
        content = content.push(icon(i, 16.0, fg));
    }
    content = content.push(label(name, size::LABEL, style::BOLD, fg));
    let b = button(content).on_press_maybe(enabled.then(|| Message::Click(t.clone()))).padding([12, 20]);
    let b = match kind {
        Kind::Primary => b.style(style::primary(c)),
        Kind::Ghost => b.style(style::ghost(c)),
        Kind::Danger => b.style(style::danger(c)),
    };
    ring(app, &t, style::RADIUS_BUTTON, b)
}

/// Color with multiplied opacity (fades).
pub fn alpha(c: Color, a: f32) -> Color {
    Color { a: c.a * a, ..c }
}

pub fn view(app: &App) -> El<'_> {
    let c = app.colors;
    let base: El = match &app.running {
        Some(_) => game::view(app),
        None => {
            let content = match app.screen {
                Screen::Library => library::view(app),
                Screen::Cores => cores::view(app),
                Screen::Theme => themes::view(app),
                Screen::Settings => settings::view(app),
            };
            // Screen switch: the new content shows up under a veil in the
            // background color that fades out in 180 ms.
            let t = app::progress(app.now, app.screen_at, app::SCREEN_FADE);
            let content: El = if t < 1.0 {
                let veil = container(Space::new()).width(Length::Fill).height(Length::Fill).style(style::fill(alpha(c.background, 1.0 - t), 0.0));
                stack![content, veil].into()
            } else {
                content
            };
            row![rail(app), content].height(Length::Fill).into()
        }
    };
    let mut layers = vec![container(base).width(Length::Fill).height(Length::Fill).style(style::background(c)).into()];
    if let Some(d) = &app.dialog {
        layers.push(
            mouse_area(container(opaque(dialog::view(app, d))).center(Length::Fill).style(style::backdrop))
                .on_press(Message::CloseDialog)
                .into(),
        );
    }
    if let Some(p) = &app.starting {
        let title = app.game(p).map_or("", |g| g.title.as_str());
        layers.push(
            container(container(label((app.t.opening_game)(title), size::HEADING, style::BOLD, c.text)).padding([14, 20]).style(style::toast(c)))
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

fn rail(app: &App) -> El<'_> {
    let c = app.colors;
    let tx = app.t;
    let item = |i: Icon, name: &'static str, t: Target, active: bool| -> El {
        let fg = if active { c.text } else { c.text_muted };
        let content = column![icon(i, 24.0, fg), label(name, size::CAPTION, MEDIUM, fg)].spacing(6).width(Length::Fill).align_x(Alignment::Center);
        let bar: El = if active {
            container(Space::new().width(3).height(28)).style(style::accent_bar(c)).into()
        } else {
            Space::new().width(3).height(28).into()
        };
        let b = button(content).on_press(Message::Click(t.clone())).padding([8, 0]).width(Length::Fill).style(style::rail_item(c, active));
        row![bar, ring(app, &t, style::RADIUS_BUTTON, b)].align_y(Alignment::Center).spacing(1).into()
    };
    container(
        column![
            item(Icon::Games, tx.nav_games, Target::Rail(Screen::Library), app.screen == Screen::Library),
            item(Icon::Cores, tx.nav_cores, Target::Rail(Screen::Cores), app.screen == Screen::Cores),
            item(Icon::Theme, tx.nav_theme, Target::Rail(Screen::Theme), app.screen == Screen::Theme),
            item(Icon::Settings, tx.nav_settings, Target::Rail(Screen::Settings), app.screen == Screen::Settings),
            Space::new().height(Length::Fill),
            item(Icon::Add, tx.nav_add, Target::RailAdd, false),
            item(Icon::Folder, tx.nav_folder, Target::RailAddFolder, false),
        ]
        .spacing(8)
        .padding(Padding { top: 24.0, bottom: 16.0, left: 0.0, right: 2.0 }),
    )
    .width(style::RAIL_WIDTH)
    .height(Length::Fill)
    .into()
}

/// Title and subtitle of a screen.
pub fn header<'a>(c: Colors, title: &'a str, subtitle: &'a str) -> El<'a> {
    column![label(title, size::TITLE, style::EXTRA_BOLD, c.text), label(subtitle, size::BODY, MEDIUM, c.text_secondary)].spacing(6).into()
}

pub fn page_padding() -> Padding {
    Padding { top: 28.0, right: style::MARGIN, bottom: 32.0, left: style::MARGIN }
}
