//! Estilos dos widgets a partir dos tokens ([`Colors`]), seguindo
//! `docs/design.md`: raios de 8 (botões), 12 (tiles e cartões) e 16
//! (painéis), contorno de foco de 2 px no destaque, nada de sombra.

use iced::font::{Family, Weight};
use iced::widget::{button, container, slider, text_input};
use iced::{Background, Border, Color, Font, Shadow, Theme};

use crate::theme::Colors;

pub const RADIUS_BUTTON: f32 = 8.0;
pub const RADIUS_TILE: f32 = 12.0;
pub const RADIUS_PANEL: f32 = 16.0;

pub const RAIL_WIDTH: f32 = 72.0;
pub const MARGIN: f32 = 24.0;
pub const TILE: (f32, f32) = (176.0, 99.0);

pub fn font(weight: Weight) -> Font {
    Font { family: Family::Name("Manrope"), weight, ..Font::DEFAULT }
}

pub const MEDIUM: Weight = Weight::Medium;
pub const BOLD: Weight = Weight::Bold;
pub const EXTRA_BOLD: Weight = Weight::ExtraBold;

/// Tamanhos da tabela de tipografia (sp viram px lógicos).
pub mod size {
    pub const DISPLAY: f32 = 34.0;
    pub const TITLE: f32 = 22.0;
    pub const HEADING: f32 = 15.0;
    pub const BODY: f32 = 14.0;
    pub const LABEL: f32 = 13.0;
    pub const OVERLINE: f32 = 11.0;
    pub const CAPTION: f32 = 12.0;
}

/// Tema do iced com a paleta (fundo e texto padrão dos widgets).
pub fn iced_theme(c: &Colors) -> Theme {
    Theme::custom(
        "AnyConsole",
        iced::theme::Palette {
            background: c.background,
            text: c.text,
            primary: c.accent,
            success: c.success,
            warning: c.accent,
            danger: c.danger,
        },
    )
}

fn border(color: Color, width: f32, radius: f32) -> Border {
    Border { color, width, radius: radius.into() }
}

pub fn background(c: Colors) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(c.background)),
        text_color: Some(c.text),
        ..container::Style::default()
    }
}

pub fn panel(c: Colors) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(c.surface)),
        text_color: Some(c.text),
        border: border(Color::TRANSPARENT, 0.0, RADIUS_PANEL),
        ..container::Style::default()
    }
}

pub fn card(c: Colors) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(c.surface)),
        text_color: Some(c.text),
        border: border(c.line, 1.0, RADIUS_TILE),
        ..container::Style::default()
    }
}

/// Faixa escura atrás do jogo (letterbox).
pub fn black(_: &Theme) -> container::Style {
    container::Style { background: Some(Background::Color(Color::BLACK)), ..container::Style::default() }
}

/// Botão principal: preenchido no destaque. Pressionado escurece um pouco.
pub fn primary(c: Colors) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Pressed => Color { a: 0.85, ..c.accent },
            button::Status::Disabled => Color { a: 0.4, ..c.accent },
            _ => c.accent,
        };
        let focus = matches!(status, button::Status::Hovered);
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: c.on_accent,
            border: border(if focus { c.text } else { Color::TRANSPARENT }, if focus { 2.0 } else { 0.0 }, RADIUS_BUTTON),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// Botão secundário ("ghost"): texto a 12%, 20% pressionado.
pub fn ghost(c: Colors) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Pressed => c.ghost_pressed,
            button::Status::Hovered => c.ghost_pressed,
            _ => c.ghost,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: c.text,
            border: border(Color::TRANSPARENT, 0.0, RADIUS_BUTTON),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// Item do menu do jogo: fundo só quando em foco.
pub fn menu_item(c: Colors, focused: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let on = focused || matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: on.then_some(Background::Color(c.surface_raised)),
            text_color: c.text,
            border: border(if focused { c.accent } else { Color::TRANSPARENT }, if focused { 2.0 } else { 0.0 }, RADIUS_BUTTON),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// Item do trilho: sem fundo; o ativo fica com o texto cheio.
pub fn rail_item(c: Colors, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: matches!(status, button::Status::Hovered).then_some(Background::Color(c.ghost)),
        text_color: if active { c.text } else { c.text_muted },
        border: border(Color::TRANSPARENT, 0.0, RADIUS_BUTTON),
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Tile de jogo: transparente, contorno de 2 px no destaque quando em foco
/// (o "afastado 3 px" vem do padding do botão).
pub fn tile(c: Colors, focused: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hover = matches!(status, button::Status::Hovered);
        let color = if focused {
            c.accent
        } else if hover {
            Color { a: 0.35, ..c.text }
        } else {
            Color::TRANSPARENT
        };
        button::Style {
            background: None,
            text_color: c.text,
            border: border(color, 2.0, RADIUS_TILE + 3.0),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

/// Barra de 3 px do item ativo do trilho.
pub fn accent_bar(c: Colors) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(c.accent)),
        border: border(Color::TRANSPARENT, 0.0, 2.0),
        ..container::Style::default()
    }
}

/// Aviso (toast) no rodapé.
pub fn toast(c: Colors) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(c.surface_raised)),
        text_color: Some(c.text),
        border: border(c.line, 1.0, RADIUS_BUTTON),
        ..container::Style::default()
    }
}

/// Contorno de foco: 2 px no destaque, afastado 3 px do alvo. O espaço do
/// contorno existe sempre (transparente sem foco), pra nada pular de lugar.
pub fn focus_ring(c: Colors, focused: bool, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        border: border(if focused { c.accent } else { Color::TRANSPARENT }, 2.0, radius + 4.0),
        ..container::Style::default()
    }
}

/// Botão de perigo (excluir): fundo `danger`.
pub fn danger(c: Colors) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: Some(Background::Color(match status {
            button::Status::Pressed | button::Status::Hovered => Color { a: 0.85, ..c.danger },
            _ => c.danger,
        })),
        text_color: if c.is_dark { Color::from_rgb8(0x10, 0x12, 0x16) } else { Color::WHITE },
        border: border(Color::TRANSPARENT, 0.0, RADIUS_BUTTON),
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Chip (cor do editor, core no diálogo): contorno quando escolhido.
pub fn chip(c: Colors, selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: Some(Background::Color(if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            c.ghost_pressed
        } else {
            c.ghost
        })),
        text_color: if selected { c.text } else { c.text_secondary },
        border: border(if selected { c.text } else { Color::TRANSPARENT }, 1.5, RADIUS_BUTTON),
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Cartão clicável (paleta, core): `surface` com linha.
pub fn card_button(c: Colors) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| button::Style {
        background: Some(Background::Color(if matches!(status, button::Status::Hovered) { c.surface_raised } else { c.surface })),
        text_color: c.text,
        border: border(c.line, 1.0, RADIUS_TILE),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn text_field(c: Colors) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| text_input::Style {
        background: Background::Color(c.surface_raised),
        border: border(if matches!(status, text_input::Status::Focused { .. }) { c.text_secondary } else { c.line }, 1.0, RADIUS_BUTTON),
        icon: c.text_muted,
        placeholder: c.text_muted,
        value: c.text,
        selection: Color { a: 0.35, ..c.accent },
    }
}

/// Barra de cor: o trilho é desenhado atrás (gradiente); aqui só a alça.
pub fn color_slider(c: Colors, thumb: Color) -> impl Fn(&Theme, slider::Status) -> slider::Style {
    move |_, _| slider::Style {
        rail: slider::Rail {
            backgrounds: (Background::Color(Color::TRANSPARENT), Background::Color(Color::TRANSPARENT)),
            width: 12.0,
            border: border(Color::TRANSPARENT, 0.0, 6.0),
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle { radius: 9.0 },
            background: Background::Color(thumb),
            border_width: 2.5,
            border_color: if c.is_dark { Color::WHITE } else { c.text },
        },
    }
}

/// Fundo escurecido atrás de um diálogo.
pub fn backdrop(_: &Theme) -> container::Style {
    container::Style { background: Some(Background::Color(Color { a: 0.6, ..Color::BLACK })), ..container::Style::default() }
}

/// Cor sólida qualquer (miniaturas, trilhos de cor).
pub fn fill(color: Color, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(color)),
        border: border(Color::TRANSPARENT, 0.0, radius),
        ..container::Style::default()
    }
}

/// Gradiente horizontal, da esquerda pra direita.
pub fn gradient(stops: Vec<Color>, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let n = stops.len().max(2) - 1;
        let lin = stops.iter().enumerate().fold(iced::gradient::Linear::new(iced::Radians(std::f32::consts::FRAC_PI_2)), |g, (i, c)| {
            g.add_stop(i as f32 / n as f32, *c)
        });
        container::Style {
            background: Some(Background::Gradient(iced::Gradient::Linear(lin))),
            border: border(Color::TRANSPARENT, 0.0, radius),
            ..container::Style::default()
        }
    }
}
