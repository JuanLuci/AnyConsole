//! Estado, mensagens e lógica do shell (o `view` fica em `view.rs`).

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use iced::futures::channel::{mpsc, oneshot};
use iced::futures::{SinkExt, Stream};
use iced::keyboard::key::{Code, Physical};
use iced::widget::image;
use iced::{Element, Event, Subscription, Task, Theme, event, keyboard, window};

use crate::catalog::{self, Core};
use crate::input::{self, Repeat, button};
use crate::library::{self, Added, Game, Library};
use crate::session::{self, Feed, Session};
use crate::theme::{self, Colors, Palette};
use crate::{cover, paths, style, view};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Library,
    Cores,
    Theme,
}

/// Itens do menu do jogo, na ordem da tela.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuItem {
    Continue,
    SaveState,
    LoadState,
    Reset,
    Exit,
}

pub const MENU: [MenuItem; 5] = [MenuItem::Continue, MenuItem::SaveState, MenuItem::LoadState, MenuItem::Reset, MenuItem::Exit];

/// Um jogo rodando.
pub struct Running {
    pub session: Option<Session>,
    pub game: Game,
    pub frame: Option<image::Handle>,
    pub feed: FeedKey,
    /// Menu do jogo aberto, com o item em foco.
    pub menu: Option<usize>,
    pub notice: Option<String>,
}

pub struct App {
    pub palette: Palette,
    pub colors: Colors,
    pub cores: Vec<Core>,
    pub corehost: Option<PathBuf>,
    pub library: Library,
    pub covers: HashMap<String, image::Handle>,
    pub screen: Screen,
    /// Jogo em foco na biblioteca (mouse, setas ou controle).
    pub focus: Option<PathBuf>,
    pub running: Option<Running>,
    /// Abrindo um jogo (o corehost carregando).
    pub starting: Option<PathBuf>,
    pub toast: Option<String>,
    toast_ticks: u32,
    pub input: Arc<input::Shared>,
    next_feed: u64,
}

#[derive(Clone)]
pub enum Message {
    Nav(Screen),
    /// Clique num tile: foca; clique no que já está em foco: joga.
    Tile(PathBuf),
    Play(PathBuf),
    Started(PathBuf, Once<Result<Session, String>>),
    Frame(image::Handle),
    FeedEnded,
    Event(Event),
    /// A cada ~16 ms, da thread dos controles: botões apertados agora.
    Pad(u32),
    AddGames,
    Picked(Vec<PathBuf>),
    Remove(PathBuf),
    Menu(MenuItem),
    SetPalette(String),
}

/// Valor que não é `Clone` (a sessão) dentro de uma mensagem, que o iced
/// exige `Clone`: quem tratar primeiro leva.
pub struct Once<T>(Arc<Mutex<Option<T>>>);

impl<T> Clone for Once<T> {
    fn clone(&self) -> Self {
        Once(self.0.clone())
    }
}

impl<T> Once<T> {
    pub fn new(v: T) -> Self {
        Once(Arc::new(Mutex::new(Some(v))))
    }

    pub fn take(&self) -> Option<T> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}

/// Chave da assinatura dos frames de um jogo: a região e o evento ficam
/// guardados aqui até a thread pegar.
#[derive(Clone)]
pub struct FeedKey {
    id: u64,
    slot: Arc<Mutex<Option<Feed>>>,
    stop: Arc<AtomicBool>,
}

impl Hash for FeedKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}

/// Lado de 16:9 das capas geradas, em pixels (2x o tile, pra ficar nítido).
const COVER_PX: (u32, u32) = (352, 198);

fn load_palette() -> Palette {
    let id = std::fs::read_to_string(paths::theme_file()).unwrap_or_default();
    theme::presets().into_iter().find(|p| p.id == id.trim()).unwrap_or_else(|| theme::presets().remove(0))
}

impl App {
    pub fn new() -> (App, Task<Message>) {
        let palette = load_palette();
        let input = Arc::new(input::Shared::default());
        let shared = input.clone();
        let _ = std::thread::Builder::new().name("controles".into()).spawn(move || input::run(shared));
        let mut app = App {
            colors: theme::derive(&palette),
            palette,
            cores: catalog::scan(&paths::core_dirs()),
            corehost: paths::corehost(),
            library: Library::load(&paths::library_file()),
            covers: HashMap::new(),
            screen: Screen::Library,
            focus: None,
            running: None,
            starting: None,
            toast: None,
            toast_ticks: 0,
            input,
            next_feed: 0,
        };
        app.refresh_covers();
        app.focus = app.library.featured().map(|g| g.path.clone());
        (app, Task::none())
    }

    pub fn title(&self) -> String {
        match &self.running {
            Some(r) => format!("{} · AnyConsole", r.game.title),
            None => "AnyConsole".into(),
        }
    }

    pub fn theme(&self) -> Theme {
        style::iced_theme(&self.colors)
    }

    fn refresh_covers(&mut self) {
        for g in &self.library.games {
            self.covers.entry(g.title.clone()).or_insert_with(|| {
                image::Handle::from_rgba(COVER_PX.0, COVER_PX.1, cover::render(&g.title, COVER_PX.0, COVER_PX.1))
            });
        }
    }

    fn save_library(&mut self) {
        if let Err(e) = self.library.save(&paths::library_file()) {
            self.show(format!("Não consegui salvar a biblioteca: {e}"));
        }
    }

    fn show(&mut self, msg: impl Into<String>) {
        self.toast = Some(msg.into());
        self.toast_ticks = 0;
    }

    /// Jogos na ordem da tela (fileiras de cima pra baixo), pra navegar.
    pub fn rows(&self) -> Vec<(String, Vec<&Game>)> {
        let mut rows = Vec::new();
        let recent = self.library.recent(10);
        if !recent.is_empty() {
            rows.push(("Jogados recentemente".to_string(), recent));
        }
        for (console, games) in self.library.by_console() {
            rows.push((catalog::console(&console).full.to_string(), games));
        }
        rows
    }

    /// O jogo do destaque: o em foco, ou o último jogado.
    pub fn featured(&self) -> Option<&Game> {
        self.focus.as_ref().and_then(|p| self.library.games.iter().find(|g| &g.path == p)).or_else(|| self.library.featured())
    }

    fn move_focus(&mut self, dr: i32, dc: i32) {
        let rows: Vec<Vec<PathBuf>> = self.rows().into_iter().map(|(_, g)| g.into_iter().map(|g| g.path.clone()).collect()).collect();
        if rows.is_empty() {
            return;
        }
        // Posição atual: a primeira ocorrência do jogo em foco.
        let (r, c) = self
            .focus
            .as_ref()
            .and_then(|f| rows.iter().enumerate().find_map(|(r, row)| row.iter().position(|p| p == f).map(|c| (r, c))))
            .unwrap_or((0, 0));
        let r = (r as i32 + dr).clamp(0, rows.len() as i32 - 1) as usize;
        let c = (c as i32 + dc).clamp(0, rows[r].len() as i32 - 1) as usize;
        self.focus = Some(rows[r][c].clone());
    }

    fn core_for(&self, game: &Game) -> Option<Core> {
        // O core gravado, se ainda existe; senão o melhor pra extensão.
        self.cores
            .iter()
            .find(|c| c.file == game.core)
            .cloned()
            .or_else(|| catalog::match_core(&self.cores, &game.path).map(|(c, _)| c.clone()))
    }

    fn play(&mut self, path: PathBuf) -> Task<Message> {
        if self.running.is_some() || self.starting.is_some() {
            return Task::none();
        }
        let Some(game) = self.library.games.iter().find(|g| g.path == path).cloned() else { return Task::none() };
        if !game.path.is_file() {
            self.show(format!("Não achei o arquivo: {}", game.path.display()));
            return Task::none();
        }
        let Some(core) = self.core_for(&game) else {
            self.show(format!("Nenhum core instalado abre .{}", catalog::extension(&game.path)));
            return Task::none();
        };
        let Some(corehost) = self.corehost.clone() else {
            self.show("Não achei o anyconsole-corehost.exe ao lado do AnyConsole");
            return Task::none();
        };
        self.starting = Some(path.clone());
        let rom = game.path.clone();
        Task::perform(
            async move {
                // O load pode demorar (o core lê a ROM): numa thread à parte.
                let (tx, rx) = oneshot::channel();
                std::thread::spawn(move || {
                    let (save, system) = (paths::save_dir(), paths::system_dir());
                    let r = Session::start(
                        session::Paths { corehost: &corehost, core: &core.path, save_dir: &save, system_dir: &system },
                        &rom,
                    );
                    let _ = tx.send(r);
                });
                rx.await.unwrap_or_else(|_| Err("o core caiu ao abrir o jogo".into()))
            },
            move |r| Message::Started(path.clone(), Once::new(r)),
        )
    }

    fn started(&mut self, path: PathBuf, result: Result<Session, String>) {
        self.starting = None;
        let mut session = match result {
            Ok(s) => s,
            Err(e) => {
                self.show(format!("Não deu pra abrir o jogo: {e}"));
                return;
            }
        };
        let Some(game) = self.library.games.iter().find(|g| g.path == path).cloned() else { return };
        self.library.played(&path);
        self.save_library();
        self.next_feed += 1;
        let feed = FeedKey { id: self.next_feed, slot: Arc::new(Mutex::new(session.take_feed())), stop: Arc::new(AtomicBool::new(false)) };
        self.input.keyboard.store(0, Ordering::Relaxed);
        self.input.paused.store(false, Ordering::Relaxed);
        self.input.menu.store(false, Ordering::Relaxed);
        *self.input.channel.lock().unwrap_or_else(|e| e.into_inner()) = Some(session.channel());
        self.running = Some(Running { session: Some(session), game, frame: None, feed, menu: None, notice: None });
    }

    fn stop_game(&mut self) {
        *self.input.channel.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.input.paused.store(false, Ordering::Relaxed);
        if let Some(mut r) = self.running.take() {
            r.feed.stop.store(true, Ordering::Relaxed);
            if let Some(s) = r.session.take() {
                // `quit` grava o SRAM; numa thread pra não travar a janela.
                std::thread::spawn(move || s.quit());
            }
            self.focus = Some(r.game.path);
        }
    }

    fn state_file(game: &Game) -> PathBuf {
        let name: String = game.title.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
        paths::states_dir().join(format!("{name}-{}.state", library::path_id(&game.path)))
    }

    fn open_menu(&mut self) {
        if let Some(r) = &mut self.running
            && r.menu.is_none()
        {
            if let Some(s) = &mut r.session {
                let _ = s.pause();
            }
            self.input.paused.store(true, Ordering::Relaxed);
            r.menu = Some(0);
            r.notice = None;
        }
    }

    fn close_menu(&mut self) {
        if let Some(r) = &mut self.running
            && r.menu.is_some()
        {
            r.menu = None;
            self.input.paused.store(false, Ordering::Relaxed);
            if let Some(s) = &mut r.session {
                let _ = s.resume();
            }
        }
    }

    fn menu_action(&mut self, item: MenuItem) {
        let Some(r) = &mut self.running else { return };
        let file = Self::state_file(&r.game);
        let result = match (item, r.session.as_mut()) {
            (MenuItem::Continue, _) => return self.close_menu(),
            (MenuItem::Exit, _) => return self.stop_game(),
            (_, None) => return,
            (MenuItem::SaveState, Some(s)) => {
                let _ = std::fs::create_dir_all(paths::states_dir());
                s.save_state(&file).map(|_| "Estado salvo")
            }
            (MenuItem::LoadState, Some(s)) => {
                if !file.is_file() {
                    Err("Nenhum estado salvo deste jogo ainda".to_string())
                } else {
                    s.load_state(&file).map(|_| "Estado carregado")
                }
            }
            (MenuItem::Reset, Some(s)) => s.reset().map(|_| "Jogo reiniciado"),
        };
        match result {
            // Salvar fica no menu (dá pra conferir); carregar e reiniciar voltam pro jogo.
            Ok(msg) if item == MenuItem::SaveState => r.notice = Some(msg.into()),
            Ok(_) => self.close_menu(),
            Err(e) => r.notice = Some(e),
        }
    }

    fn add_files(&mut self, files: Vec<PathBuf>) {
        let (mut added, mut missing) = (0, Vec::new());
        let mut last = None;
        for f in files {
            match self.library.add(&self.cores, &f) {
                Added::New => {
                    added += 1;
                    last = Some(f);
                }
                Added::AlreadyThere => last = Some(f),
                Added::NoCore(ext) => missing.push(ext),
            }
        }
        if added > 0 {
            self.save_library();
            self.refresh_covers();
        }
        if last.is_some() {
            self.focus = last;
            self.screen = Screen::Library;
        }
        missing.sort();
        missing.dedup();
        if !missing.is_empty() {
            let exts: Vec<String> = missing.iter().map(|e| format!(".{e}")).collect();
            self.show(format!("Nenhum core instalado abre {}", exts.join(", ")));
        } else if added > 1 {
            self.show(format!("{added} jogos adicionados"));
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Nav(s) => self.screen = s,
            Message::Tile(p) => {
                if self.focus.as_ref() == Some(&p) {
                    return self.play(p);
                }
                self.focus = Some(p);
            }
            Message::Play(p) => return self.play(p),
            Message::Started(p, r) => match r.take() {
                Some(r) => self.started(p, r),
                None => {}
            },
            Message::Frame(h) => {
                if let Some(r) = &mut self.running {
                    r.frame = Some(h);
                }
            }
            Message::FeedEnded => {
                // A thread dos frames só para quando o core morre ou o jogo fecha.
                if let Some(r) = &self.running
                    && r.session.as_ref().is_some_and(Session::exited)
                {
                    self.stop_game();
                    self.show("O core fechou sozinho");
                }
            }
            Message::Pad(pressed) => return self.pad(pressed),
            Message::Event(e) => return self.event(e),
            Message::AddGames => {
                let exts = catalog::extensions(&self.cores);
                return Task::perform(
                    async move {
                        let mut dialog = rfd::AsyncFileDialog::new().set_title("Adicionar jogos");
                        if !exts.is_empty() {
                            dialog = dialog.add_filter("Jogos", &exts);
                        }
                        dialog.pick_files().await.unwrap_or_default().into_iter().map(|f| f.path().to_path_buf()).collect()
                    },
                    Message::Picked,
                );
            }
            Message::Picked(files) => self.add_files(files),
            Message::Remove(p) => {
                self.library.remove(&p);
                self.save_library();
                if self.focus.as_ref() == Some(&p) {
                    self.focus = self.library.featured().map(|g| g.path.clone());
                }
            }
            Message::Menu(item) => self.menu_action(item),
            Message::SetPalette(id) => {
                if let Some(p) = theme::presets().into_iter().find(|p| p.id == id) {
                    self.colors = theme::derive(&p);
                    self.palette = p;
                    let _ = std::fs::create_dir_all(paths::data_dir());
                    let _ = std::fs::write(paths::theme_file(), &self.palette.id);
                }
            }
        }
        Task::none()
    }

    /// Controle: navega na biblioteca e no menu do jogo; abre o menu com
    /// Select + Start. Também é o relógio do toast.
    fn pad(&mut self, pressed: u32) -> Task<Message> {
        self.toast_ticks += 1;
        if self.toast.is_some() && self.toast_ticks > 240 {
            self.toast = None;
        }
        if let Some(r) = &self.running {
            if self.input.menu.swap(false, Ordering::Relaxed) && r.menu.is_none() {
                self.open_menu();
                return Task::none();
            }
            if r.menu.is_none() {
                if r.session.as_ref().is_some_and(Session::exited) {
                    self.stop_game();
                    self.show("O core fechou sozinho");
                }
                return Task::none();
            }
        }
        let has = |b: &str| pressed & button(b) != 0;
        let mut tasks = Vec::new();
        for (name, dx, dy) in [("UP", 0, -1), ("DOWN", 0, 1), ("LEFT", -1, 0), ("RIGHT", 1, 0)] {
            if has(name) {
                tasks.push(self.nav(dx, dy));
            }
        }
        if has("A") {
            tasks.push(self.confirm());
        }
        if has("B") {
            self.back();
        }
        Task::batch(tasks)
    }

    /// Direção na tela atual: (dx, dy).
    fn nav(&mut self, dx: i32, dy: i32) -> Task<Message> {
        if let Some(r) = &mut self.running {
            if let Some(i) = &mut r.menu {
                *i = (*i as i32 + dy).clamp(0, MENU.len() as i32 - 1) as usize;
            }
            return Task::none();
        }
        if self.screen == Screen::Library {
            self.move_focus(dy, dx);
            return self.scroll_to_focus();
        }
        Task::none()
    }

    /// A fileira em foco encosta no topo da lista, e o tile em foco fica no
    /// máximo na terceira posição da fileira.
    fn scroll_to_focus(&self) -> Task<Message> {
        use iced::widget::operation::{AbsoluteOffset, scroll_to};
        let Some(f) = &self.focus else { return Task::none() };
        let Some((r, c)) = self.rows().iter().enumerate().find_map(|(r, (_, g))| g.iter().position(|g| &g.path == f).map(|c| (r, c)))
        else {
            return Task::none();
        };
        Task::batch([
            scroll_to(view::ROWS_ID, AbsoluteOffset { x: None, y: Some(r as f32 * view::ROW_HEIGHT) }),
            scroll_to(view::row_id(r), AbsoluteOffset { x: Some(c.saturating_sub(2) as f32 * view::TILE_PITCH), y: None }),
        ])
    }

    fn confirm(&mut self) -> Task<Message> {
        if let Some(r) = &self.running {
            if let Some(i) = r.menu {
                self.menu_action(MENU[i]);
            }
            return Task::none();
        }
        match (self.screen, self.focus.clone()) {
            (Screen::Library, Some(p)) => self.play(p),
            _ => Task::none(),
        }
    }

    fn back(&mut self) {
        if self.running.as_ref().is_some_and(|r| r.menu.is_some()) {
            self.close_menu();
        }
    }

    fn event(&mut self, e: Event) -> Task<Message> {
        match e {
            Event::Keyboard(keyboard::Event::KeyPressed { physical_key, repeat, .. }) => {
                if let Some(r) = &self.running {
                    if r.menu.is_some() {
                        return match physical_key {
                            Physical::Code(Code::ArrowUp) => self.nav(0, -1),
                            Physical::Code(Code::ArrowDown) => self.nav(0, 1),
                            Physical::Code(Code::Enter | Code::KeyZ | Code::NumpadEnter) if !repeat => self.confirm(),
                            Physical::Code(Code::Escape | Code::KeyX) if !repeat => {
                                self.close_menu();
                                Task::none()
                            }
                            _ => Task::none(),
                        };
                    }
                    if physical_key == Physical::Code(Code::Escape) {
                        self.open_menu();
                    } else if let Some(b) = input::key_button(&physical_key) {
                        self.input.keyboard.fetch_or(b, Ordering::Relaxed);
                    }
                    return Task::none();
                }
                if repeat && !matches!(physical_key, Physical::Code(Code::ArrowUp | Code::ArrowDown | Code::ArrowLeft | Code::ArrowRight)) {
                    return Task::none();
                }
                match physical_key {
                    Physical::Code(Code::ArrowUp) => return self.nav(0, -1),
                    Physical::Code(Code::ArrowDown) => return self.nav(0, 1),
                    Physical::Code(Code::ArrowLeft) => return self.nav(-1, 0),
                    Physical::Code(Code::ArrowRight) => return self.nav(1, 0),
                    Physical::Code(Code::Enter | Code::NumpadEnter) => return self.confirm(),
                    _ => {}
                }
            }
            Event::Keyboard(keyboard::Event::KeyReleased { physical_key, .. }) => {
                if let Some(b) = input::key_button(&physical_key) {
                    self.input.keyboard.fetch_and(!b, Ordering::Relaxed);
                }
            }
            Event::Window(window::Event::Unfocused) => {
                // Tecla solta fora da janela não chega: solta tudo.
                self.input.keyboard.store(0, Ordering::Relaxed);
            }
            Event::Window(window::Event::FileDropped(p)) => self.add_files(vec![p]),
            Event::Window(window::Event::CloseRequested) => {
                // Fecha o jogo direito (o SRAM é gravado no quit) antes de sair.
                *self.input.channel.lock().unwrap_or_else(|e| e.into_inner()) = None;
                if let Some(mut r) = self.running.take() {
                    r.feed.stop.store(true, Ordering::Relaxed);
                    if let Some(s) = r.session.take() {
                        s.quit();
                    }
                }
                return iced::exit();
            }
            _ => {}
        }
        Task::none()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            event::listen_with(|e, _status, _window| match &e {
                Event::Keyboard(_) => Some(Message::Event(e)),
                Event::Window(
                    window::Event::FileDropped(_) | window::Event::CloseRequested | window::Event::Unfocused,
                ) => Some(Message::Event(e)),
                _ => None,
            }),
            Subscription::run_with(PadKey(self.input.clone()), pad_stream),
        ];
        if let Some(r) = &self.running {
            subs.push(Subscription::run_with(r.feed.clone(), frame_stream));
        }
        Subscription::batch(subs)
    }

    pub fn view(&self) -> Element<'_, Message> {
        crate::view::view(self)
    }
}

/// Chave da assinatura do controle (uma só no app inteiro).
struct PadKey(Arc<input::Shared>);

impl Hash for PadKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        "pad".hash(state);
    }
}

/// A cada 16 ms, os botões do controle 1 que acabaram de ser apertados (com
/// repetição no direcional). Manda também quando nada mudou: é o relógio da
/// interface (toast, core que caiu, combo do menu).
fn pad_stream(key: &PadKey) -> impl Stream<Item = Message> + use<> {
    let shared = key.0.clone();
    iced::stream::channel(8, async move |mut out: mpsc::Sender<Message>| {
        let (done_tx, done_rx) = oneshot::channel::<()>();
        let mut tx = out.clone();
        std::thread::spawn(move || {
            let mut repeat = Repeat::default();
            // Apertos que não couberam no canal (interface ocupada) vão no próximo.
            let mut pending = 0u32;
            loop {
                std::thread::sleep(Duration::from_millis(16));
                pending |= repeat.step(shared.pad0.load(Ordering::Relaxed), 16);
                match tx.try_send(Message::Pad(pending)) {
                    Ok(()) => pending = 0,
                    Err(e) if e.is_disconnected() => break,
                    Err(_) => {}
                }
            }
            let _ = done_tx.send(());
        });
        let _ = done_rx.await;
        let _ = out.close().await;
    })
}

/// Frames do jogo: uma thread dorme no evento de frame novo e manda cada um.
fn frame_stream(key: &FeedKey) -> impl Stream<Item = Message> + use<> {
    let (slot, stop) = (key.slot.clone(), key.stop.clone());
    iced::stream::channel(2, async move |mut out: mpsc::Sender<Message>| {
        let Some(feed) = slot.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
        let (done_tx, done_rx) = oneshot::channel::<()>();
        let mut tx = out.clone();
        std::thread::spawn(move || {
            feed.run(stop, |f| {
                let handle = image::Handle::from_rgba(f.width, f.height, f.rgba);
                match tx.try_send(Message::Frame(handle)) {
                    Ok(()) => true,
                    Err(e) => !e.is_disconnected(), // cheio: descarta o frame
                }
            });
            let _ = done_tx.send(());
        });
        let _ = done_rx.await;
        let _ = out.send(Message::FeedEnded).await;
    })
}

/// Telas renderizadas sem janela (iced_test), pra conferir o layout:
/// `cargo test -- --ignored snapshots` grava PNGs em `target/snapshots`.
#[cfg(test)]
mod snapshots {
    use super::*;
    use crate::library::Game;
    use crate::{MANROPE_BOLD, MANROPE_EXTRABOLD, MANROPE_MEDIUM};

    fn game(title: &str, console: &str, core: &str, last_played: Option<u64>) -> Game {
        Game {
            path: PathBuf::from(format!(r"C:\jogos\{title}.rom")),
            title: title.into(),
            console: console.into(),
            core: core.into(),
            added_at: 1,
            last_played,
        }
    }

    fn fixture(palette: &str, with_games: bool) -> App {
        let palette = theme::presets().into_iter().find(|p| p.id == format!("preset:{palette}")).unwrap();
        let now = crate::library::now();
        let cores = ["mgba_libretro", "stella_libretro", "fceumm_libretro", "blastem_libretro"]
            .iter()
            .map(|f| {
                let spec = catalog::CORES.iter().find(|s| s.file == *f).unwrap();
                Core { file: spec.file, name: spec.name, path: PathBuf::from(format!(r"C:\AnyConsole\cores\{f}.dll")) }
            })
            .collect();
        let mut library = Library::default();
        if with_games {
            library.games = vec![
                game("Night Courier", "gba", "mgba_libretro", Some(now - 7200)),
                game("Pitfall!", "a2600", "stella_libretro", Some(now - 90_000)),
                game("Lumen Drift", "gba", "mgba_libretro", None),
                game("Tiny Knight", "nes", "fceumm_libretro", None),
                game("Harbor Run", "nes", "fceumm_libretro", Some(now - 400_000)),
                game("Sonic Shadows", "md", "blastem_libretro", None),
                game("Star Garden", "gb", "mgba_libretro", None),
            ];
        }
        let mut app = App {
            colors: theme::derive(&palette),
            palette,
            cores,
            corehost: Some(PathBuf::from("anyconsole-corehost.exe")),
            library,
            covers: HashMap::new(),
            screen: Screen::Library,
            focus: None,
            running: None,
            starting: None,
            toast: None,
            toast_ticks: 0,
            input: Arc::new(input::Shared::default()),
            next_feed: 0,
        };
        app.refresh_covers();
        app.focus = app.library.featured().map(|g| g.path.clone());
        app
    }

    fn shoot(app: &App, name: &str) {
        let settings = iced::Settings {
            fonts: vec![MANROPE_MEDIUM.into(), MANROPE_BOLD.into(), MANROPE_EXTRABOLD.into()],
            default_font: style::font(style::MEDIUM),
            ..iced::Settings::default()
        };
        let mut ui = iced_test::Simulator::with_size(settings, (1280.0, 720.0), app.view());
        let snap = ui.snapshot(&app.theme()).expect("snapshot");
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/snapshots");
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().starts_with(&format!("{name}-")) {
                let _ = std::fs::remove_file(e.path());
            }
        }
        assert!(snap.matches_image(dir.join(format!("{name}.png"))).expect("png"));
    }

    #[test]
    #[ignore = "grava PNGs; rodar com --ignored"]
    fn snapshots() {
        let mut app = fixture("graphite", true);
        shoot(&app, "library");
        app.focus = Some(app.library.games[5].path.clone());
        app.toast = Some("2 jogos adicionados".into());
        shoot(&app, "library-focus");
        app.toast = None;
        app.screen = Screen::Cores;
        shoot(&app, "cores");
        app.screen = Screen::Theme;
        shoot(&app, "theme");

        let paper = fixture("paper", true);
        shoot(&paper, "library-paper");
        shoot(&fixture("midnight", false), "empty");

        let g = app.library.games[0].clone();
        let frame = image::Handle::from_rgba(240, 160, cover::render("frame", 240, 160));
        app.running = Some(Running {
            session: None,
            game: g,
            frame: Some(frame),
            feed: FeedKey { id: 0, slot: Arc::new(Mutex::new(None)), stop: Arc::new(AtomicBool::new(false)) },
            menu: Some(1),
            notice: Some("Estado salvo".into()),
        });
        shoot(&app, "game-menu");
    }
}
