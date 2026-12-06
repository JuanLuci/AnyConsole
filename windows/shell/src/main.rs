//! AnyConsole no Windows: a biblioteca de jogos e a tela de jogo.
//!
//! Cada jogo roda num `anyconsole-corehost.exe` à parte (num Job Object, ver
//! `anyconsole_winhost::spawn`): o shell escreve o input no canal de shared
//! memory, recebe os frames por outra região e um evento, e mostra cada frame
//! como imagem na própria janela. O áudio sai pelo corehost (WASAPI).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod catalog;
mod cover;
mod icons;
mod input;
mod library;
mod paths;
mod session;
#[cfg(test)]
mod snapshots;
mod states;
mod store;
mod style;
mod theme;
mod view;

const MANROPE_MEDIUM: &[u8] = include_bytes!("../../../shell/src/main/res/font/manrope_medium.ttf");
const MANROPE_BOLD: &[u8] = include_bytes!("../../../shell/src/main/res/font/manrope_bold.ttf");
const MANROPE_EXTRABOLD: &[u8] = include_bytes!("../../../shell/src/main/res/font/manrope_extrabold.ttf");

/// Ícone da janela, 64x64 RGBA (gerado por `assets/make-icon.py`).
const ICON_RGBA: &[u8] = include_bytes!("../assets/anyconsole-64.rgba");

fn main() -> iced::Result {
    let icon = iced::window::icon::from_rgba(ICON_RGBA.to_vec(), 64, 64).ok();
    iced::application(app::App::new, app::App::update, app::App::view)
        .window(iced::window::Settings { icon, ..Default::default() })
        .title(app::App::title)
        .subscription(app::App::subscription)
        .theme(app::App::theme)
        .font(MANROPE_MEDIUM)
        .font(MANROPE_BOLD)
        .font(MANROPE_EXTRABOLD)
        .default_font(style::font(style::MEDIUM))
        .window_size((1280.0, 720.0))
        .exit_on_close_request(false)
        .run()
}
