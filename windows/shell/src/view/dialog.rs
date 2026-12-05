//! Diálogos: detalhes do jogo e confirmação de excluir paleta.

use iced::widget::{Space, button, column, container, row};
use iced::{Alignment, Length};

use super::{El, Kind, action, label, ring};
use crate::app::{App, Dialog, Message, Target};
use crate::catalog;
use crate::icons::Icon;
use crate::library;
use crate::style::{self, BOLD, EXTRA_BOLD, MEDIUM, size};

pub fn view<'a>(app: &'a App, d: &'a Dialog) -> El<'a> {
    let c = app.colors;
    let body: El = match d {
        Dialog::Details(p) => {
            let Some(g) = app.game(p) else { return Space::new().into() };
            let console = catalog::console(&g.console);
            let line = |k: &'static str, v: String| -> El {
                row![label(k, size::CAPTION, MEDIUM, c.text_secondary).width(96), label(v, size::BODY, MEDIUM, c.text).width(Length::Fill)].spacing(12).into()
            };
            let added = library::played_ago(Some(g.added_at), library::now()).replace("jogado ", "");
            let mut col = column![
                label(g.title.as_str(), size::TITLE, EXTRA_BOLD, c.text),
                Space::new().height(4),
                line("Arquivo", g.path.display().to_string()),
                line("Console", console.full.to_string()),
                line("Core", app.core_name(&g.core).to_string()),
                line("Adicionado", added),
            ]
            .spacing(8);
            let cands = catalog::candidates(&app.cores, &g.path);
            if cands.len() > 1 {
                let chips = cands.into_iter().map(|k| {
                    let t = Target::DialogCore(k.file);
                    let selected = k.file == g.core;
                    let b = button(label(k.name, size::LABEL, BOLD, if selected { c.text } else { c.text_secondary }))
                        .on_press(Message::Click(t.clone()))
                        .padding([8, 12])
                        .style(style::chip(c, selected));
                    ring(app, &t, style::RADIUS_BUTTON, b)
                });
                col = col.push(Space::new().height(4)).push(label("Abrir com", size::CAPTION, MEDIUM, c.text_secondary)).push(row(chips).spacing(4));
            }
            col.push(Space::new().height(12))
                .push(
                    row![
                        action(app, Target::DialogPlay, Some(Icon::Play), if g.last_played.is_some() { "Continuar" } else { "Jogar" }, Kind::Primary),
                        action(app, Target::DialogRemove, Some(Icon::Trash), "Remover da biblioteca", Kind::Ghost),
                        Space::new().width(Length::Fill),
                        action(app, Target::DialogClose, None, "Fechar", Kind::Ghost),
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
                label(format!("Excluir {name}?"), size::TITLE, EXTRA_BOLD, c.text),
                label("Não dá pra desfazer. Se ela estiver em uso, o AnyConsole volta pra Grafite.", size::BODY, MEDIUM, c.text_secondary),
                Space::new().height(12),
                row![action(app, Target::DeleteYes, Some(Icon::Trash), "Excluir", Kind::Danger), action(app, Target::DeleteNo, None, "Cancelar", Kind::Ghost)].spacing(8),
            ]
            .spacing(8)
            .width(460)
            .into()
        }
    };
    container(body).padding(24).style(style::panel(c)).into()
}
