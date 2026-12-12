//! Theme: palette in use, presets, the user's ones and the editor.

use iced::widget::{Space, button, column, container, row, scrollable, slider, stack, text_input};
use iced::{Alignment, Color, Length, Padding};

use super::{El, Kind, action, action_enabled, header, label, page_padding, ring};
use crate::app::{App, Editor, Message, Target, text_input_id};
use crate::i18n::Strings;
use crate::icons::Icon;
use crate::style::{self, BOLD, EXTRA_BOLD, MEDIUM, size};
use crate::theme::{self, Colors, Palette, Slot};

pub fn view(app: &App) -> El<'_> {
    if let Some(e) = &app.editor {
        return editor(app, e);
    }
    let c = app.colors;
    let tx = app.t;
    let active = &app.store.active;

    let mut actions = row![].spacing(8);
    actions = actions.push(if active.is_preset() {
        action(app, Target::ThemeMain, Some(Icon::Edit), tx.theme_customize, Kind::Primary)
    } else {
        action(app, Target::ThemeMain, Some(Icon::Edit), tx.theme_edit, Kind::Primary)
    });
    if !active.is_preset() {
        actions = actions.push(action(app, Target::ThemeDelete, Some(Icon::Trash), tx.delete, Kind::Ghost));
    }
    if active.id != theme::presets()[0].id {
        actions = actions.push(action(app, Target::ThemeReset, None, tx.theme_reset, Kind::Ghost));
    }
    let using = container(
        row![
            miniature(active, 200.0),
            column![
                label(tx.theme_using, size::OVERLINE, BOLD, c.text_secondary),
                label(active.display_name(tx), size::TITLE, EXTRA_BOLD, c.text),
                Space::new().height(6),
                actions,
            ]
            .spacing(4),
        ]
        .spacing(20)
        .align_y(Alignment::Center),
    )
    .padding(16)
    .width(Length::Fill)
    .style(style::card(c));

    let presets = row(theme::presets().into_iter().map(|p| palette_card(app, p))).spacing(12).wrap();
    let mut yours = vec![new_card(app)];
    yours.extend(app.store.custom.iter().cloned().map(|p| palette_card(app, p)));

    scrollable(
        column![
            header(c, tx.theme_title, tx.theme_subtitle),
            using,
            label(tx.theme_presets, size::HEADING, BOLD, c.text),
            presets,
            label(tx.theme_yours, size::HEADING, BOLD, c.text),
            row(yours).spacing(12).wrap(),
        ]
        .spacing(14)
        .padding(page_padding()),
    )
    .height(Length::Fill)
    .width(Length::Fill)
    .into()
}

fn palette_card(app: &App, p: Palette) -> El<'static> {
    let c = app.colors;
    let current = p.id == app.store.active.id;
    let name = p.display_name(app.t);
    let caption = if current { (app.t.in_use)(&name) } else { name };
    let t = Target::Palette(p.id.clone());
    let focused = app.focused(&t) || (app.cursor.is_none() && current);
    column![
        button(miniature(&p, 170.0)).on_press(Message::Click(t)).padding(3).style(style::tile(c, focused)),
        container(label(caption, size::LABEL, BOLD, if current { c.text } else { c.text_secondary })).padding(Padding { left: 3.0, ..Padding::ZERO }),
    ]
    .spacing(6)
    .into()
}

fn new_card(app: &App) -> El<'static> {
    let c = app.colors;
    let t = Target::NewPalette;
    let inner = container(column![super::icon(Icon::Add, 24.0, c.text_secondary), label(app.t.theme_new, size::LABEL, BOLD, c.text_secondary)].spacing(6).align_x(Alignment::Center))
        .center_x(170)
        .center_y(102)
        .style(style::fill(c.ghost, style::RADIUS_TILE));
    column![
        button(inner).on_press(Message::Click(t.clone())).padding(3).style(style::tile(c, app.focused(&t))),
        Space::new().height(18),
    ]
    .spacing(6)
    .into()
}

/// Library thumbnail painted with the palette: rail, hero with a
/// button, and the row of tiles with the first one focused.
fn miniature(p: &Palette, w: f32) -> El<'static> {
    let d = theme::derive(p);
    let k = w / 170.0;
    let block = |color: Color, bw: f32, bh: f32, r: f32| -> El<'static> {
        container(Space::new().width(bw * k).height(bh * k)).style(style::fill(color, r * k)).into()
    };
    let focus_tile = container(block(d.surface_raised, 40.0, 24.0, 4.0)).padding(2.0 * k).style(move |_: &iced::Theme| container::Style {
        border: iced::Border { color: d.accent, width: 1.5, radius: (6.0 * k).into() },
        ..Default::default()
    });
    container(
        row![
            column![block(d.text, 9.0, 9.0, 3.0), block(d.text_muted, 9.0, 9.0, 3.0), block(d.text_muted, 9.0, 9.0, 3.0)].spacing(6.0 * k).width(18.0 * k),
            column![
                block(d.text_secondary, 40.0, 5.0, 2.0),
                block(d.text, 84.0, 9.0, 3.0),
                row![block(d.accent, 34.0, 12.0, 4.0), block(d.ghost, 30.0, 12.0, 4.0)].spacing(4.0 * k),
                row![focus_tile, block(d.surface, 40.0, 24.0, 4.0), block(d.surface, 30.0, 24.0, 4.0)].spacing(4.0 * k).align_y(Alignment::Center),
            ]
            .spacing(5.0 * k),
        ]
        .spacing(8.0 * k)
        .padding(10.0 * k),
    )
    .width(w)
    .height(w * 0.6)
    .style(move |_| container::Style {
        background: Some(d.background.into()),
        border: iced::Border { radius: style::RADIUS_TILE.into(), color: d.line, width: 1.0 },
        ..Default::default()
    })
    .into()
}

// ---- editor ----

fn editor<'a>(app: &'a App, e: &'a Editor) -> El<'a> {
    let c = app.colors;
    let tx = app.t;
    let [h, s, v] = e.hsv;
    let title = if e.id.is_empty() { tx.editor_new_title } else { tx.editor_edit_title };

    let name = ring(
        app,
        &Target::EditorName,
        style::RADIUS_BUTTON,
        text_input(&e.default_name, &e.name)
            .id(text_input_id(&Target::EditorName))
            .on_input(Message::EditorName)
            .font(style::font(MEDIUM))
            .size(size::BODY)
            .padding([10, 12])
            .style(style::text_field(c)),
    );
    let chips = row(Slot::ALL.iter().map(|&slot| {
        let t = Target::EditorSlot(slot);
        let selected = e.slot == slot;
        let dot = container(Space::new().width(14).height(14)).style({
            let col = theme::color(e.draft.get(slot));
            let line = c.line;
            move |_: &iced::Theme| container::Style {
                background: Some(col.into()),
                border: iced::Border { color: line, width: 1.0, radius: 7.0.into() },
                ..Default::default()
            }
        });
        let b = button(row![dot, label(slot.label(tx), size::CAPTION, BOLD, if selected { c.text } else { c.text_secondary })].spacing(6).align_y(Alignment::Center))
            .on_press(Message::Click(t.clone()))
            .padding([8, 10])
            .style(style::chip(c, selected));
        ring(app, &t, style::RADIUS_BUTTON, b)
    }))
    .spacing(2)
    .wrap();

    let hue_stops: Vec<Color> = (0..=6).map(|i| theme::color(theme::from_hsv(i as f32 * 60.0, 1.0, 1.0))).collect();
    let current = theme::color(e.draft.get(e.slot));
    let hue = color_bar(app, Target::Hue, tx.editor_hue, format!("{}°", h.round()), hue_stops, 0.0..=360.0, h, Message::Hue, theme::color(theme::from_hsv(h, 1.0, 1.0)));
    let sat = color_bar(
        app,
        Target::Saturation,
        tx.editor_saturation,
        percent(s),
        vec![theme::color(theme::from_hsv(h, 0.0, v)), theme::color(theme::from_hsv(h, 1.0, v))],
        0.0..=1.0,
        s,
        Message::Saturation,
        current,
    );
    let bri = color_bar(
        app,
        Target::Brightness,
        tx.editor_brightness,
        percent(v),
        vec![Color::BLACK, theme::color(theme::from_hsv(h, s, 1.0))],
        0.0..=1.0,
        v,
        Message::Brightness,
        current,
    );
    let hex = row![
        label(tx.editor_hex, size::CAPTION, MEDIUM, c.text_secondary).width(78),
        ring(
            app,
            &Target::Hex,
            style::RADIUS_BUTTON,
            text_input("RRGGBB", &e.hex)
                .id(text_input_id(&Target::Hex))
                .on_input(Message::EditorHex)
                .font(style::font(BOLD))
                .size(size::BODY)
                .padding([10, 12])
                .width(132)
                .style(style::text_field(c)),
        ),
    ]
    .align_y(Alignment::Center);

    let left = column![
        label(title, size::OVERLINE, BOLD, c.text_secondary),
        name,
        Space::new().height(4),
        chips,
        Space::new().height(4),
        hue,
        sat,
        bri,
        Space::new().height(4),
        hex,
    ]
    .spacing(8)
    // The four color chips fit on one line in both languages.
    .width(372);

    let issues = theme::issues(&e.draft);
    let mut notes = column![].spacing(4);
    if issues.is_empty() {
        notes = notes.push(label(tx.issue_none, size::CAPTION, MEDIUM, c.text_secondary));
    }
    for i in &issues {
        notes = notes.push(label(i.message(tx), size::CAPTION, MEDIUM, if i.blocks_save() { c.danger } else { c.text_secondary }));
    }
    let right = column![
        label(tx.editor_preview, size::OVERLINE, BOLD, c.text_secondary),
        preview(tx, &e.draft, if e.name.trim().is_empty() { &e.default_name } else { &e.name }),
        container(notes).height(40),
        row![
            action_enabled(app, Target::EditorSave, Some(Icon::Check), tx.save, Kind::Primary, e.can_save()),
            action(app, Target::EditorCancel, None, tx.cancel, Kind::Ghost),
        ]
        .spacing(8),
    ]
    .spacing(10)
    .width(Length::Fill);

    scrollable(row![left, right].spacing(28).padding(Padding { top: 24.0, right: style::MARGIN, bottom: 16.0, left: style::MARGIN }))
        .height(Length::Fill)
        .width(Length::Fill)
        .into()
}

fn percent(v: f32) -> String {
    format!("{}%", (v * 100.0).round())
}

#[allow(clippy::too_many_arguments)]
fn color_bar<'a>(
    app: &App,
    t: Target,
    name: &'a str,
    value_text: String,
    stops: Vec<Color>,
    range: std::ops::RangeInclusive<f32>,
    value: f32,
    on_change: fn(f32) -> Message,
    thumb: Color,
) -> El<'a> {
    let c = app.colors;
    let step = if *range.end() > 1.0 { 1.0_f32 } else { 0.005 };
    let track = container(Space::new().width(Length::Fill).height(12)).style(style::gradient(stops, 6.0));
    let bar = stack![
        container(track).height(22).align_y(Alignment::Center).padding(Padding { left: 2.0, right: 2.0, ..Padding::ZERO }),
        slider(range, value, on_change).step(step).height(22).style(style::color_slider(c, thumb)),
    ];
    let line = row![
        label(name, size::CAPTION, MEDIUM, c.text_secondary).width(78),
        container(bar).width(Length::Fill),
        label(value_text, size::CAPTION, BOLD, c.text).width(44).align_x(iced::alignment::Horizontal::Right),
    ]
    .spacing(10)
    .align_y(Alignment::Center);
    ring(app, &t, style::RADIUS_BUTTON, container(line).padding([2, 6]))
}

/// Preview with real text: the library in miniature and a card.
fn preview(t: &'static Strings, p: &Palette, name: &str) -> El<'static> {
    let d: Colors = theme::derive(p);
    let name = name.to_string();
    let chip = |text: &'static str, bg: Color, fg: Color| -> El<'static> {
        container(label(text, size::LABEL, BOLD, fg)).padding([8, 14]).style(style::fill(bg, style::RADIUS_BUTTON)).into()
    };
    let tile = |focused: bool| -> El<'static> {
        let inner = container(Space::new().width(104).height(58)).style(style::fill(d.surface_raised, 8.0));
        container(inner)
            .padding(3)
            .style(move |_: &iced::Theme| container::Style {
                border: iced::Border { color: if focused { d.accent } else { Color::TRANSPARENT }, width: 2.0, radius: 11.0.into() },
                ..Default::default()
            })
            .into()
    };
    let library = column![
        label(t.preview_meta, size::OVERLINE, BOLD, d.text_secondary),
        label("Lunar Drift", 26.0, EXTRA_BOLD, d.text),
        label("mGBA", size::CAPTION, MEDIUM, d.text_secondary),
        Space::new().height(4),
        row![chip(t.play, d.accent, d.on_accent), chip(t.details, d.ghost, d.text)].spacing(8),
        Space::new().height(8),
        label(t.row_recent, size::LABEL, BOLD, d.text),
        row![tile(true), tile(false), tile(false)].spacing(6),
    ]
    .spacing(4);
    let card = container(
        column![
            label(name, size::HEADING, BOLD, d.text),
            label(format!("{}  lunar_drift.gba", t.details_file), size::CAPTION, MEDIUM, d.text_secondary),
            label(format!("{}  Game Boy Advance", t.details_console), size::CAPTION, MEDIUM, d.text_secondary),
            Space::new().height(4),
            row![
                container(label(t.remove, size::CAPTION, BOLD, d.danger)).padding([6, 10]).style(style::fill(d.ghost, 6.0)),
                container(label(t.core_ready, size::CAPTION, BOLD, d.success)).padding([6, 10]),
            ]
            .spacing(6),
        ]
        .spacing(4),
    )
    .padding(12)
    .width(220)
    .style(move |_: &iced::Theme| container::Style {
        background: Some(d.surface.into()),
        border: iced::Border { color: d.line, width: 1.0, radius: style::RADIUS_TILE.into() },
        ..Default::default()
    });
    container(row![library.width(Length::Fill), card].spacing(16).align_y(Alignment::Start))
        .padding(18)
        .width(Length::Fill)
        .style(move |_: &iced::Theme| container::Style {
            background: Some(d.background.into()),
            border: iced::Border { color: d.line, width: 1.0, radius: style::RADIUS_PANEL.into() },
            ..Default::default()
        })
        .into()
}
