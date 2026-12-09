//! The game in the window and the pause menu (with save state slots and core
//! switching opening to the right of the menu).

use iced::widget::{Space, button, column, container, image, row, stack, text_input};
use iced::{Alignment, ContentFit, Length, Padding};

use super::{El, alpha, label, ring};
use crate::app::{self, App, MENU, MenuItem, Message, Running, Target};
use crate::catalog;
use crate::states;
use crate::style::{self, BOLD, EXTRA_BOLD, MEDIUM, size};

/// Width of the menu panel.
const PANEL: f32 = 320.0;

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
            let badge = container(label(o.status().text, size::CAPTION, MEDIUM, c.text)).padding([6, 10]).style(style::toast(c));
            stack![frame, container(badge).padding(12)].into()
        }
        None => frame.into(),
    };
    if r.menu.is_none() {
        return base;
    }
    let mut layer = row![menu_panel(app, r)].spacing(12).height(Length::Fill);
    if let Some(m) = r.expanded {
        layer = layer.push(match m {
            MenuItem::SwitchCore => cores_panel(app, r),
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

/// "Jogar online": host or join another AnyConsole (a phone, or another PC) with the same core and game.
fn online_panel<'a>(app: &'a App, r: &'a Running) -> El<'a> {
    let c = app.colors;
    let status = match &r.online {
        Some(o) => o.status().text,
        None => "Dois aparelhos, mesmo core e mesmo jogo. Quem hospeda começa o jogo pros dois.".to_string(),
    };
    let address = text_input("Endereço do anfitrião (ex.: 192.168.1.13)", &app.net_addr)
        .id("net-addr")
        .on_input(Message::NetAddr)
        .font(style::font(MEDIUM))
        .size(size::BODY)
        .padding([10, 12])
        .style(style::text_field(c));
    container(
        column![
            label("Jogar online", size::HEADING, BOLD, c.text),
            label("Hospedar: você é o jogador 1 e o outro aparelho entra neste PC (porta 55435).", size::CAPTION, MEDIUM, c.text_secondary),
            net_button(app, Target::NetHost, "Hospedar"),
            label("Ou entre no jogo de outro aparelho (você será o jogador 2; em jogo de um jogador só, quem joga é o 1):", size::CAPTION, MEDIUM, c.text_secondary),
            address,
            row![net_button(app, Target::NetJoin, "Entrar"), net_button(app, Target::NetStop, "Parar")].spacing(4),
            label(status, size::BODY, MEDIUM, alpha(c.text, 0.9)),
        ]
        .spacing(10)
        .width(380),
    )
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
            button(label(item.label(), size::BODY, BOLD, if item == MenuItem::Exit { c.danger } else { c.text }))
                .on_press(Message::Click(t))
                .width(Length::Fill)
                .padding([12, 16])
                .style(style::menu_item(c, active)),
        );
    }
    if let Some(n) = &r.notice {
        items = items.push(Space::new().height(8)).push(label(n.as_str(), size::CAPTION, MEDIUM, c.text_secondary));
    }
    items = items.push(Space::new().height(Length::Fill)).push(label("Esc ou Select + Start · F11 tela cheia", size::CAPTION, MEDIUM, c.text_muted));
    container(items).width(PANEL).height(Length::Fill).padding(24).style(style::panel(c)).into()
}

fn slots_panel<'a>(app: &'a App, r: &'a Running, m: MenuItem) -> El<'a> {
    let c = app.colors;
    let now = states::now();
    let saving = m == MenuItem::SaveState;
    let (w, h) = (168.0, 112.0);
    let cards = r.slots.iter().enumerate().map(|(i, s)| {
        let t = Target::StateSlot(i);
        let thumb: El = match &s.image {
            Some(img) => image(img.clone()).width(w).height(h).content_fit(ContentFit::Cover).border_radius(8.0).into(),
            None => container(label("vazio", size::CAPTION, MEDIUM, c.text_muted)).center_x(w).center_y(h).style(style::fill(c.surface_raised, 8.0)).into(),
        };
        let when = match s.saved_at {
            Some(at) => states::ago(at, now),
            None => String::from("—"),
        };
        let confirm = r.confirm_slot == Some(i);
        let caption: El = if confirm {
            label("Substituir? Aperte de novo", size::CAPTION, BOLD, c.accent).into()
        } else {
            label(when, size::CAPTION, MEDIUM, c.text_secondary).into()
        };
        let body = column![thumb, label(format!("Slot {}", i + 1), size::LABEL, BOLD, c.text), caption].spacing(6).width(w);
        let b = button(body).on_press(Message::Click(t.clone())).padding(8).style(style::card_button(c));
        ring(app, &t, style::RADIUS_TILE, b)
    });
    let title = if saving { "Salvar em qual slot?" } else { "Carregar qual slot?" };
    container(column![label(title, size::HEADING, BOLD, c.text), row(cards).spacing(6)].spacing(12))
        .padding(20)
        .style(style::panel(c))
        .into()
}

fn cores_panel<'a>(app: &'a App, r: &'a Running) -> El<'a> {
    let c = app.colors;
    let cands = catalog::candidates(&app.cores, &r.game.path);
    let chips = cands.into_iter().map(|k| {
        let t = Target::SwitchCore(k.file);
        let current = k.file == r.game.core;
        let text = if current { format!("{} · em uso", k.name) } else { k.name.to_string() };
        let b = button(label(text, size::LABEL, BOLD, if current { c.text } else { c.text_secondary }))
            .on_press(Message::Click(t.clone()))
            .padding([10, 14])
            .style(style::chip(c, current));
        ring(app, &t, style::RADIUS_BUTTON, b)
    });
    let note = if catalog::candidates(&app.cores, &r.game.path).len() > 1 {
        "Trocar de core reinicia o jogo. Save state não passa de um core pro outro."
    } else {
        "Só esse core instalado abre este jogo."
    };
    container(
        column![label("Abrir com", size::HEADING, BOLD, c.text), row(chips).spacing(4), label(note, size::CAPTION, MEDIUM, alpha(c.text_secondary, 1.0))]
            .spacing(12)
            .width(360)
            .align_x(Alignment::Start),
    )
    .padding(20)
    .style(style::panel(c))
    .into()
}
