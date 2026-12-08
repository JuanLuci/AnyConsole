//! Cores: the known ones, installed or not, and where to put the DLLs.

use iced::widget::{Space, column, container, row, scrollable};
use iced::{Alignment, Length};

use super::{El, Kind, action, header, label, page_padding};
use crate::app::{App, Target};
use crate::catalog;
use crate::icons::Icon;
use crate::style::{self, BOLD, EXTRA_BOLD, MEDIUM, size};

pub fn view(app: &App) -> El<'_> {
    let c = app.colors;
    let mut col = column![
        header(c, "Cores", "Cada emulador é uma DLL libretro separada, que roda no próprio processo."),
        Space::new().height(4),
        row![
            action(app, Target::Rescan, Some(Icon::Refresh), "Procurar de novo", Kind::Ghost),
            action(app, Target::OpenCoresFolder, Some(Icon::Folder), "Abrir pasta de cores", Kind::Ghost),
        ]
        .spacing(8),
        Space::new().height(4),
    ]
    .spacing(8)
    .padding(page_padding());
    // Installed first, in table order.
    for spec in app.core_order() {
        let installed = app.cores.iter().find(|k| k.file == spec.file);
        let mut consoles: Vec<&str> = Vec::new();
        for (_, id) in spec.exts {
            let short = catalog::console(id).short;
            if !consoles.contains(&short) {
                consoles.push(short);
            }
        }
        let exts: Vec<String> = spec.exts.iter().map(|(e, _)| format!(".{e}")).collect();
        let detail = match installed {
            Some(k) => k.path.display().to_string(),
            None => format!("Falta {}.dll", spec.file),
        };
        let side: El = match installed {
            Some(_) => row![
                label("Pronto", size::LABEL, BOLD, c.success),
                action(app, Target::ShowCore(spec.file), Some(Icon::Folder), "Mostrar arquivo", Kind::Ghost),
            ]
            .spacing(16)
            .align_y(Alignment::Center)
            .into(),
            None if app.installing.contains(&spec.file) => label("Baixando…", size::LABEL, BOLD, c.text_secondary).into(),
            // Downloads the DLL from the libretro buildbot into the user's folder (see store.rs).
            None => action(app, Target::InstallCore(spec.file), Some(Icon::Add), "Baixar", Kind::Primary),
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
                    side,
                ]
                .spacing(16)
                .align_y(Alignment::Center),
            )
            .padding([12, 16])
            .style(style::card(c)),
        );
    }
    if app.corehost.is_none() {
        col = col.push(label("Não achei o anyconsole-corehost.exe: sem ele nenhum jogo abre.", size::BODY, BOLD, c.danger));
    }
    col = col.push(
        container(
            column![
                label("O que é um core?", size::HEADING, BOLD, c.text),
                label(
                    "É o emulador de um console, no formato libretro. O AnyConsole abre cada jogo num processo só dele: \
                     se o core travar, o resto do app continua de pé. As DLLs vêm do projeto do próprio emulador \
                     (ou do buildbot do libretro) e ficam na pasta \"cores\" ao lado do AnyConsole ou em \
                     %APPDATA%\\AnyConsole\\cores.",
                    size::BODY,
                    MEDIUM,
                    c.text_secondary,
                ),
            ]
            .spacing(6),
        )
        .padding(16)
        .width(Length::Fill)
        .style(style::panel(c)),
    );
    scrollable(col.spacing(12)).height(Length::Fill).width(Length::Fill).into()
}
