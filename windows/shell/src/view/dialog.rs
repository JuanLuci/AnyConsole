//! Dialogs: game details and palette delete confirmation.

use iced::widget::{Space, button, column, container, row};
use iced::{Alignment, Length};

use super::{El, Kind, action, label, ring};
use crate::app::{App, Dialog, Message, Target};
use crate::catalog;
use crate::i18n::Ago;
use crate::icons::Icon;
use crate::library;
use crate::style::{self, BOLD, EXTRA_BOLD, MEDIUM, size};

pub fn view<'a>(app: &'a App, d: &'a Dialog) -> El<'a> {
    let c = app.colors;
    let t = app.t;
    let body: El = match d {
        Dialog::Details(p) => {
            let Some(g) = app.game(p) else { return Space::new().into() };
            let line = |k: &'static str, v: String| -> El {
                row![label(k, size::CAPTION, MEDIUM, c.text_secondary).width(96), label(v, size::BODY, MEDIUM, c.text).width(Length::Fill)].spacing(12).into()
            };
            let added = (t.ago)(Ago::between(g.added_at, library::now()));
            let (star, fav) = if g.favorite { (Icon::StarFilled, t.unfavorite) } else { (Icon::Star, t.favorite) };
            let title = row![
                label(g.title.as_str(), size::TITLE, EXTRA_BOLD, c.text).width(Length::Fill),
                action(app, Target::DialogFavorite, Some(star), fav, Kind::Ghost),
            ]
            .spacing(12)
            .align_y(Alignment::Center);
            let mut col = column![
                title,
                Space::new().height(4),
                line(t.details_file, g.path.display().to_string()),
                line(t.details_console, app.console_full(&g.console).to_string()),
                line(t.details_core, app.core_name(&g.core).to_string()),
                line(t.details_added, added),
            ]
            .spacing(8);
            let cands = catalog::candidates(&app.cores, &g.path);
            if cands.len() > 1 {
                let chips = cands.into_iter().map(|k| {
                    let target = Target::DialogCore(k.file);
                    let selected = k.file == g.core;
                    let b = button(label(k.name, size::LABEL, BOLD, if selected { c.text } else { c.text_secondary }))
                        .on_press(Message::Click(target.clone()))
                        .padding([8, 12])
                        .style(style::chip(c, selected));
                    ring(app, &target, style::RADIUS_BUTTON, b)
                });
                col = col.push(Space::new().height(4)).push(label(t.open_with, size::CAPTION, MEDIUM, c.text_secondary)).push(row(chips).spacing(4));
            }
            col.push(Space::new().height(12))
                .push(
                    row![
                        action(app, Target::DialogPlay, Some(Icon::Play), if g.last_played.is_some() { t.resume_game } else { t.play }, Kind::Primary),
                        action(app, Target::DialogRemove, Some(Icon::Trash), t.remove_from_library, Kind::Ghost),
                        Space::new().width(Length::Fill),
                        action(app, Target::DialogClose, None, t.close, Kind::Ghost),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .width(560)
                .into()
        }
        Dialog::DeletePalette(id) => {
            let name = app.store.custom.iter().find(|p| &p.id == id).map(|p| p.name.clone()).unwrap_or_default();
            column![
                label((t.delete_palette_title)(&name), size::TITLE, EXTRA_BOLD, c.text),
                label(t.delete_palette_body, size::BODY, MEDIUM, c.text_secondary),
                Space::new().height(12),
                row![action(app, Target::DeleteYes, Some(Icon::Trash), t.delete, Kind::Danger), action(app, Target::DeleteNo, None, t.cancel, Kind::Ghost)].spacing(8),
            ]
            .spacing(8)
            .width(460)
            .into()
        }
    };
    container(body).padding(24).style(style::panel(c)).into()
}
