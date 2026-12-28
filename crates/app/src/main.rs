// No console window behind the application on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod menu;
mod pages;
mod theme;
mod widgets;

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use eeasy_app::config::Config;
use eeasy_app::i18n::Language;
use eeasy_app::movement::{Arrows, Driver, TICK};
use eeasy_app::{start, update, Job, Link, Update};
use eframe::egui::{self, Key};
use protocol::{range, Position, Request, Settings, DEFAULT_STEP, POSITIONS};

use theme::{AMBER, GREEN, RED};
use widgets::{nav, Icon};

const ID: &str = "eeasy";
const ICON: &[u8] = include_bytes!("../assets/eeasy.png");
const NOTICE: Duration = Duration::from_secs(6);
const FADE: f32 = 0.2;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Camera,
    Image,
    Pictures,
    Captions,
    Behaviour,
    Settings,
}

const PAGES: [(Page, Icon, &str, &str); 6] = [
    (Page::Camera, Icon::Camera, "Câmera", "Camera"),
    (Page::Image, Icon::Image, "Imagem", "Image"),
    (Page::Pictures, Icon::Pictures, "Sobreposições", "Overlays"),
    (Page::Captions, Icon::Text, "Textos", "Text"),
    (Page::Behaviour, Icon::Behaviour, "Automação", "Automation"),
    (Page::Settings, Icon::Settings, "Ajustes", "Settings"),
];

enum Updating {
    Idle,
    Checking(Receiver<Result<Option<String>, String>>),
    UpToDate,
    Ready(String),
    Failed(String),
}

struct App {
    link: Link,
    settings: Settings,
    positions: Vec<Option<Position>>,
    /// The names as being typed.
    names: [String; POSITIONS as usize],
    looks: Vec<String>,
    look_name: String,
    pictures: pages::pictures::Pictures,
    connected: bool,
    status: Option<String>,
    notice: Option<(String, Instant)>,
    page: Page,
    page_opened: Instant,
    language: Language,
    config: Config,
    driver: Driver,
    arrows: Arrows,
    /// Where the stick was drawn being held, or where the keys hold it.
    stick: (f32, f32),
    keys: (f32, f32),
    updating: Updating,
    /// Read at start: it changes once the program is replaced.
    program: Option<PathBuf>,
}

impl App {
    fn new(context: &egui::Context) -> Self {
        theme::apply(context);
        let repaint = context.clone();
        let config = Config::load();
        let mut app = Self {
            link: start(move || repaint.request_repaint()),
            settings: Settings::default(),
            positions: Vec::new(),
            names: Default::default(),
            looks: Vec::new(),
            look_name: String::new(),
            pictures: Default::default(),
            connected: false,
            status: None,
            notice: None,
            page: Page::Camera,
            page_opened: Instant::now(),
            language: config.language.unwrap_or_else(Language::system),
            config,
            driver: Driver::default(),
            arrows: Arrows::default(),
            stick: (0.0, 0.0),
            keys: (0.0, 0.0),
            updating: Updating::Idle,
            program: std::env::current_exe().ok(),
        };
        if app.config.auto_update {
            app.check_update(context);
        }
        app
    }

    fn tr<'a>(&self, portuguese: &'a str, english: &'a str) -> &'a str {
        self.language.pick(portuguese, english)
    }

    fn send(&self, request: Request) {
        // The thread only stops when the window closes.
        let _ = self.link.requests.send(Job::Request(request));
    }

    fn set(&self, change: impl FnOnce(&mut Settings)) {
        let mut settings = Settings::default();
        change(&mut settings);
        self.send(Request::Set(settings));
    }

    fn save_config(&self) {
        if let Err(error) = self.config.save() {
            eprintln!("configuration not saved: {error}");
        }
    }

    fn warn(&mut self, message: String) {
        self.notice = Some((message, Instant::now()));
    }

    fn check_update(&mut self, context: &egui::Context) {
        let Some(program) = self.program.clone() else {
            return;
        };
        let (sender, result) = mpsc::channel();
        let context = context.clone();
        std::thread::spawn(move || {
            let _ = sender.send(update::run(&program));
            context.request_repaint();
        });
        self.updating = Updating::Checking(result);
    }

    fn receive(&mut self, context: &egui::Context) {
        let busy = context.egui_is_using_pointer() || context.egui_wants_keyboard_input();
        let updates: Vec<Update> = self.link.updates.try_iter().collect();
        for update in updates {
            if !matches!(update, Update::Failed(_)) {
                self.connected = true;
                self.status = None;
            }
            match update {
                // A value read before the last change must not undo what is
                // being dragged or typed.
                Update::Settings(settings) if !busy => self.settings = settings,
                Update::Positions(positions) => {
                    for (number, name) in self.names.iter_mut().enumerate() {
                        let saved = positions.get(number).and_then(Option::as_ref);
                        if !busy {
                            *name = saved.map_or_else(String::new, |saved| saved.name.clone());
                        }
                    }
                    self.positions = positions;
                }
                Update::Looks(looks) => self.looks = looks,
                Update::Pictures(pictures) => self.pictures.receive(context, &pictures, busy),
                Update::Settings(_) | Update::Connected => {}
                Update::Refused(error) => self.warn(error),
                Update::Failed(error) => {
                    self.connected = false;
                    self.status = Some(error);
                }
            }
        }
        if let Updating::Checking(result) = &self.updating {
            match result.try_recv() {
                Ok(Ok(Some(version))) => self.updating = Updating::Ready(version),
                Ok(Ok(None)) => self.updating = Updating::UpToDate,
                Ok(Err(error)) => self.updating = Updating::Failed(error),
                Err(_) => {}
            }
        }
    }

    fn step(&self) -> i16 {
        self.settings.step.unwrap_or(DEFAULT_STEP)
    }

    /// Arrows move, Home faces the front, 1 and 2 recall, plus and minus zoom.
    fn keyboard(&mut self, context: &egui::Context) {
        if context.egui_wants_keyboard_input() {
            self.keys = (0.0, 0.0);
            return;
        }
        let (direction, centre, recall, zoom) = context.input(|input| {
            let axis = |positive, negative| {
                i16::from(input.key_down(positive)) - i16::from(input.key_down(negative))
            };
            let direction = (
                axis(Key::ArrowRight, Key::ArrowLeft),
                axis(Key::ArrowUp, Key::ArrowDown),
            );
            let recall = [Key::Num1, Key::Num2]
                .iter()
                .position(|&key| input.key_pressed(key));
            let zoom = i16::from(input.key_pressed(Key::Plus) || input.key_pressed(Key::Equals))
                - i16::from(input.key_pressed(Key::Minus));
            (direction, input.key_pressed(Key::Home), recall, zoom)
        });
        let (request, held) = self.arrows.update(direction, self.step(), Instant::now());
        self.keys = held;
        if let Some(request) = request {
            self.send(request);
        }
        if direction != (0, 0) {
            context.request_repaint_after(TICK);
        }
        if centre {
            self.send(Request::Centre);
        }
        if let Some(number) = recall {
            self.send(Request::Recall(number as u8));
        }
        if zoom != 0 {
            let (min, max) = range::ZOOM;
            let value = (self.settings.zoom.unwrap_or(min) + zoom * 25).clamp(min, max);
            self.settings.zoom = Some(value);
            self.set(|settings| settings.zoom = Some(value));
        }
    }

    fn drive(&mut self, context: &egui::Context) {
        let position = if self.stick == (0.0, 0.0) {
            self.keys
        } else {
            self.stick
        };
        if let Some(request) = self.driver.update(position, Instant::now()) {
            self.send(request);
        }
        if position != (0.0, 0.0) {
            context.request_repaint_after(TICK);
        }
    }

    fn restart(&mut self, context: &egui::Context) {
        let started = self
            .program
            .as_ref()
            .is_some_and(|program| std::process::Command::new(program).spawn().is_ok());
        if started {
            context.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let context = ui.ctx().clone();
        self.receive(&context);
        self.keyboard(&context);
        self.side_menu(ui);
        self.footer(ui);
        self.stick = (0.0, 0.0);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(theme::colors(ui).background)
                    .inner_margin(20.0),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt(self.page as u8)
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 14.0;
                        // A new page fades in while rising into place.
                        let age = self.page_opened.elapsed().as_secs_f32() / FADE;
                        if age < 1.0 {
                            let shown = 1.0 - (1.0 - age).powi(3);
                            ui.multiply_opacity(shown);
                            ui.add_space((1.0 - shown) * 16.0);
                            context.request_repaint();
                        }
                        match self.page {
                            Page::Camera => self.camera(ui),
                            Page::Image => self.image(ui),
                            Page::Pictures => self.pictures(ui),
                            Page::Captions => self.captions(ui),
                            Page::Behaviour => self.behaviour(ui),
                            Page::Settings => self.preferences(ui),
                        }
                    });
            });
        self.drive(&context);
    }
}

fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_app_id(ID)
        .with_inner_size([760.0, 700.0])
        .with_min_inner_size([560.0, 460.0]);
    if let Ok(icon) = eframe::icon_data::from_png_bytes(ICON) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Webcam eeasy",
        options,
        Box::new(|context| Ok(Box::new(App::new(&context.egui_ctx)))),
    )
}
