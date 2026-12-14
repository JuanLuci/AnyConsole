//! The game in the window and the pause menu (with save state slots and core
//! switching opening to the right of the menu).

use anyconsole_winhost::online;
use iced::widget::{Space, button, column, container, image, row, scrollable, stack, text_input};
use iced::{Alignment, ContentFit, Length, Padding};
use iced::alignment::Horizontal;

use super::{El, alpha, label, ring};
use crate::app::{self, App, MENU, MenuItem, Message, Running, Target};
use crate::catalog;
use crate::i18n::Ago;
use crate::speed::SPEEDS;
use crate::states;
use crate::style::{self, BOLD, EXTRA_BOLD, MEDIUM, size};

/// Width of the menu panel.
const PANEL: f32 = 320.0;

/// The core options list (scrolled to follow the focus, see `App::scroll_to_focus`).
pub const OPTIONS_ID: &str = "core-options";

pub fn view(app: &App) -> El<'_> {
    let Some(r) = &app.running else { return Space::new().into() };
    // Menu opening: the picture shrinks to the right and darkens (200 ms).
    let t = match r.menu {
        Some(at) => ease(app::progress(app.now, at, app::MENU_OPEN)),
        None => 0.0,
    };
    let screen: El = match &r.frame {
        Some(h) => image(h.clone())
            .content_fit(ContentFit::Contain)
            .filter_method(image::FilterMethod::Nearest)
            .width(Length::Fill)
            .height(Length::Fill)
            .opacity(1.0 - 0.6 * t)
            .into(),
        None => Space::new().width(Length::Fill).height(Length::Fill).into(),
    };
    let pad = Padding { top: 48.0 * t, bottom: 48.0 * t, left: (PANEL + 40.0) * t, right: 32.0 * t };
    let frame = container(container(screen).center(Length::Fill).padding(pad)).width(Length::Fill).height(Length::Fill).style(style::black);
    // Playing online: what is going on, in the corner of the picture.
    let base: El = match &r.online {
        Some(o) => {
            let c = app.colors;
            let badge = container(label(app.t.online_status(&o.status()), size::CAPTION, MEDIUM, c.text)).padding([6, 10]).style(style::toast(c));
            stack![frame, container(badge).padding(12)].into()
        }
        None => frame.into(),
    };
    // Fast forward or slow motion: the speed, in the other corner.
    let base: El = if r.speed_now != 1.0 {
        let c = app.colors;
        let badge = container(label((app.t.speed)(r.speed_now), size::CAPTION, BOLD, c.text)).padding([6, 10]).style(style::toast(c));
        stack![base, container(badge).padding(12).width(Length::Fill).align_x(Horizontal::Right)].into()
    } else {
        base
    };
    if r.menu.is_none() {
        return base;
    }
    let mut layer = row![menu_panel(app, r)].spacing(12).height(Length::Fill);
    if let Some(m) = r.expanded {
        layer = layer.push(match m {
            MenuItem::SwitchCore => cores_panel(app, r),
            MenuItem::Speed => speed_panel(app, r),
            MenuItem::CoreOptions => options_panel(app, r),
            MenuItem::Online => online_panel(app, r),
            _ => slots_panel(app, r, m),
        });
    }
    stack![base, container(layer).padding(16).height(Length::Fill)].into()
}

fn net_button<'a>(app: &App, t: Target, name: &'static str) -> El<'a> {
    let c = app.colors;
    let b = button(label(name, size::LABEL, BOLD, c.text)).on_press(Message::Click(t.clone())).padding([10, 14]).style(style::chip(c, false));
    ring(app, &t, style::RADIUS_BUTTON, b)
}

/// "Play online": host or join another AnyConsole (a phone, or another PC) with the same core and game.
fn online_panel<'a>(app: &'a App, r: &'a Running) -> El<'a> {
    let c = app.colors;
    let t = app.t;
    let (status, lines) = match &r.online {
        Some(o) => {
            let s = o.status();
            (t.online_status(&s), t.online_option_lines(&s))
        }
        None => (t.online_intro.to_string(), Vec::new()),
    };
    let address = text_input(t.online_address, &app.net_addr)
        .id("net-addr")
        .on_input(Message::NetAddr)
        .font(style::font(MEDIUM))
        .size(size::BODY)
        .padding([10, 12])
        .style(style::text_field(c));
    let mut body = column![
        label(t.menu_online, size::HEADING, BOLD, c.text),
        label((t.online_host_hint)(online::DEFAULT_PORT), size::CAPTION, MEDIUM, c.text_secondary),
        net_button(app, Target::NetHost, t.online_host),
        label(t.online_join_hint, size::CAPTION, MEDIUM, c.text_secondary),
        address,
        row![net_button(app, Target::NetJoin, t.online_join), net_button(app, Target::NetStop, t.online_stop)].spacing(4),
        label(status, size::BODY, MEDIUM, alpha(c.text, 0.9)),
    ]
    .spacing(10)
    .width(380);
    // The core options that differ, with both values: here, not over the picture. A core with
    // many of them scrolls.
    let panel = if lines.is_empty() {
        container(body)
    } else {
        let mut list = column![].spacing(4);
        for line in lines {
            list = list.push(label(line, size::CAPTION, MEDIUM, c.text_secondary));
        }
        body = body.push(
            scrollable(list.padding(Padding { right: 12.0, ..Padding::ZERO }))
                .direction(scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(4).scroller_width(4)))
                .height(Length::Fill),
        );
        container(body).height(Length::Fill)
    };
    panel.padding(20).style(style::panel(c)).into()
}

/// "Game speed": slow motion, normal and fast forward; the key holds fast forward too.
fn speed_panel<'a>(app: &'a App, r: &'a Running) -> El<'a> {
    let c = app.colors;
    let tx = app.t;
    let chips = SPEEDS.iter().enumerate().map(|(i, &s)| {
        let t = Target::Speed(i);
        let current = s == r.speed;
        let b = button(label((tx.speed)(s), size::LABEL, BOLD, if current { c.text } else { c.text_secondary }))
            .on_press(Message::Click(t.clone()))
            .padding([10, 14])
            .style(style::chip(c, current));
        ring(app, &t, style::RADIUS_BUTTON, b)
    });
    let note = if r.online_now() { tx.speed_online } else { tx.speed_hint };
    container(
        column![label(tx.menu_speed, size::HEADING, BOLD, c.text), row(chips).spacing(4), label(note, size::CAPTION, MEDIUM, c.text_secondary)]
            .spacing(12)
            .width(360),
    )
    .padding(20)
    .style(style::panel(c))
    .into()
}

/// "Core options": every option the core declared, with its value. Some cores declare over a
/// hundred, so the list scrolls (and follows the focus); a long name wraps.
fn options_panel<'a>(app: &'a App, r: &'a Running) -> El<'a> {
    let c = app.colors;
    let tx = app.t;
    let reset = button(label(tx.core_options_reset, size::LABEL, BOLD, c.text))
        .on_press(Message::Click(Target::OptionsReset))
        .padding([10, 14])
        .style(style::chip(c, false));
    let mut list = column![].spacing(2);
    for (i, o) in r.options.iter().enumerate() {
        let t = Target::CoreOption(i);
        let line = row![
            label(o.desc.as_str(), size::BODY, MEDIUM, c.text).width(Length::FillPortion(3)),
            label(o.value.as_str(), size::BODY, BOLD, c.accent).width(Length::FillPortion(2)).align_x(Horizontal::Right),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        list = list.push(button(line).on_press(Message::Click(t.clone())).width(Length::Fill).padding([10, 14]).style(style::menu_item(c, app.focused(&t))));
    }
    let body: El = if r.options.is_empty() {
        label(tx.core_options_none, size::BODY, MEDIUM, c.text_secondary).into()
    } else {
        scrollable(list.padding(Padding { right: 12.0, ..Padding::ZERO }))
            .id(OPTIONS_ID)
            .direction(scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(4).scroller_width(4)))
            .height(Length::Fill)
            .into()
    };
    container(
        column![
            label(tx.menu_core_options, size::HEADING, BOLD, c.text),
            label(tx.core_options_hint, size::CAPTION, MEDIUM, c.text_secondary),
            ring(app, &Target::OptionsReset, style::RADIUS_BUTTON, reset),
            body,
        ]
        .spacing(12)
        .width(520),
    )
    .height(Length::Fill)
    .padding(20)
    .style(style::panel(c))
    .into()
}

fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t) * (1.0 - t)
}

fn menu_panel<'a>(app: &'a App, r: &'a Running) -> El<'a> {
    let c = app.colors;
    let console = catalog::console(&r.game.console).short;
    let mut items = column![
        label(r.game.title.as_str(), size::TITLE, EXTRA_BOLD, c.text),
        label(format!("{console} · {}", app.core_name(&r.game.core)), size::CAPTION, MEDIUM, c.text_secondary),
        Space::new().height(16),
    ]
    .spacing(4);
    for item in MENU {
        let t = Target::Menu(item);
        // Open to the right: stays highlighted even with focus on the slots.
        let active = app.focused(&t) || r.expanded == Some(item);
        items = items.push(
            button(label(item.label(app.t), size::BODY, BOLD, if item == MenuItem::Exit { c.danger } else { c.text }))
                .on_press(Message::Click(t))
                .width(Length::Fill)
                .padding([12, 16])
                .style(style::menu_item(c, active)),
        );
    }
    if let Some(n) = &r.notice {
        items = items.push(Space::new().height(8)).push(label(n.as_str(), size::CAPTION, MEDIUM, c.text_secondary));
    }
    items = items.push(Space::new().height(Length::Fill)).push(label(app.t.menu_keys, size::CAPTION, MEDIUM, c.text_muted));
    container(items).width(PANEL).height(Length::Fill).padding(24).style(style::panel(c)).into()
}

fn slots_panel<'a>(app: &'a App, r: &'a Running, m: MenuItem) -> El<'a> {
    let c = app.colors;
    let tx = app.t;
    let now = states::now();
    let saving = m == MenuItem::SaveState;
    let (w, h) = (168.0, 112.0);
    let cards = r.slots.iter().enumerate().map(|(i, s)| {
        let t = Target::StateSlot(i);
        let thumb: El = match &s.image {
            Some(img) => image(img.clone()).width(w).height(h).content_fit(ContentFit::Cover).border_radius(8.0).into(),
            None => container(label(tx.slot_empty, size::CAPTION, MEDIUM, c.text_muted)).center_x(w).center_y(h).style(style::fill(c.surface_raised, 8.0)).into(),
        };
        let when = match s.saved_at {
            Some(at) => (tx.ago)(Ago::between(at, now)),
            None => String::from("—"),
        };
        let confirm = r.confirm_slot == Some(i);
        let caption: El = if confirm {
            label(tx.slot_overwrite, size::CAPTION, BOLD, c.accent).into()
        } else {
            label(when, size::CAPTION, MEDIUM, c.text_secondary).into()
        };
        let body = column![thumb, label((tx.slot_name)(i + 1), size::LABEL, BOLD, c.text), caption].spacing(6).width(w);
        let b = button(body).on_press(Message::Click(t.clone())).padding(8).style(style::card_button(c));
        ring(app, &t, style::RADIUS_TILE, b)
    });
    let title = if saving { tx.save_which_slot } else { tx.load_which_slot };
    container(column![label(title, size::HEADING, BOLD, c.text), row(cards).spacing(6)].spacing(12))
        .padding(20)
        .style(style::panel(c))
        .into()
}

fn cores_panel<'a>(app: &'a App, r: &'a Running) -> El<'a> {
    let c = app.colors;
    let tx = app.t;
    let cands = catalog::candidates(&app.cores, &r.game.path);
    let chips = cands.into_iter().map(|k| {
        let t = Target::SwitchCore(k.file);
        let current = k.file == r.game.core;
        let text = if current { (tx.in_use)(k.name) } else { k.name.to_string() };
        let b = button(label(text, size::LABEL, BOLD, if current { c.text } else { c.text_secondary }))
            .on_press(Message::Click(t.clone()))
            .padding([10, 14])
            .style(style::chip(c, current));
        ring(app, &t, style::RADIUS_BUTTON, b)
    });
    let note = if catalog::candidates(&app.cores, &r.game.path).len() > 1 { tx.switch_core_note } else { tx.only_core_note };
    container(
        column![label(tx.open_with, size::HEADING, BOLD, c.text), row(chips).spacing(4), label(note, size::CAPTION, MEDIUM, alpha(c.text_secondary, 1.0))]
            .spacing(12)
            .width(360)
            .align_x(Alignment::Start),
    )
    .padding(20)
    .style(style::panel(c))
    .into()
}
