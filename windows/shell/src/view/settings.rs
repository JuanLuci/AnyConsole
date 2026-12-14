//! Options: the interface language and the game keys.

use iced::widget::{button, column, container, row, scrollable};
use iced::{Alignment, Length};

use super::{El, Kind, action, header, label, page_padding, ring};
use crate::app::{App, LANGUAGES, Message, Target};
use crate::i18n::Lang;
use crate::keymap::BUTTONS;
use crate::style::{self, BOLD, MEDIUM, size};

pub fn view(app: &App) -> El<'_> {
    let c = app.colors;
    let tx = app.t;

    let languages = row(LANGUAGES.iter().map(|&choice| {
        let t = Target::Language(choice);
        let current = app.settings.language == choice;
        let name = match choice {
            None => tx.language_system,
            Some(Lang::En) => tx.language_en,
            Some(Lang::Pt) => tx.language_pt,
        };
        let b = button(label(name, size::LABEL, BOLD, if current { c.text } else { c.text_secondary }))
            .on_press(Message::Click(t.clone()))
            .padding([10, 14])
            .style(style::chip(c, current));
        ring(app, &t, style::RADIUS_BUTTON, b)
    }))
    .spacing(4);

    // Two columns, so the fourteen buttons fit without scrolling.
    let key_row = |i: usize| -> El {
        let t = Target::GameKey(i);
        let waiting = app.waiting_key == Some(i);
        let key = if waiting {
            label(tx.key_press, size::BODY, BOLD, c.accent)
        } else {
            label(tx.key_name(app.settings.keys.key(i)), size::BODY, BOLD, c.text)
        };
        let line = row![label(tx.button_name(BUTTONS[i]), size::BODY, MEDIUM, c.text_secondary).width(Length::Fill), key]
            .spacing(12)
            .align_y(Alignment::Center);
        button(line).on_press(Message::Click(t.clone())).width(Length::Fill).padding([10, 14]).style(style::menu_item(c, app.focused(&t) || waiting)).into()
    };
    let half = BUTTONS.len().div_ceil(2);
    let keys = container(
        row![
            column((0..half).map(key_row)).spacing(2).width(Length::Fill),
            column((half..BUTTONS.len()).map(key_row)).spacing(2).width(Length::Fill),
        ]
        .spacing(16),
    )
    .padding(12)
    .width(Length::Fill)
    .style(style::card(c));

    let keys_head = row![
        column![
            label(tx.keys_title, size::HEADING, BOLD, c.text),
            label(tx.keys_hint, size::CAPTION, MEDIUM, c.text_secondary),
            label(tx.keys_note, size::CAPTION, MEDIUM, c.text_muted),
        ]
        .spacing(4)
        .width(Length::Fill),
        action(app, Target::KeysReset, None, tx.keys_reset, Kind::Ghost),
    ]
    .spacing(16)
    .align_y(Alignment::End);

    scrollable(
        column![
            header(c, tx.settings_title, tx.settings_subtitle),
            label(tx.settings_language, size::HEADING, BOLD, c.text),
            languages,
            keys_head,
            keys,
        ]
        .spacing(12)
        .padding(page_padding()),
    )
    .height(Length::Fill)
    .width(Length::Fill)
    .into()
}
