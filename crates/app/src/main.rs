// No console window behind the application on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod theme;
mod widgets;

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::time::Instant;

use eeasy_app::config::Config;
use eeasy_app::movement::{Arrows, Driver, TICK};
use eeasy_app::{start, update, Link, Update};
use eframe::egui::{self, Key};
use protocol::{range, Request, Settings, DEFAULT_STEP, MAX_TEXT, PRESETS};

use theme::{AMBER, GREEN, INK, RED};
use widgets::{card, icon_button, nav, Icon};

const TRACKING: [&str; 3] = ["Desligado", "Pessoa", "Rosto"];
const POWER_LINE: [&str; 3] = ["Desligado", "50 Hz", "60 Hz"];
const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Camera,
    Image,
    Captions,
    Behaviour,
    Settings,
}

const PAGES: [(Page, Icon, &str); 5] = [
    (Page::Camera, Icon::Camera, "Câmera"),
    (Page::Image, Icon::Image, "Imagem"),
    (Page::Captions, Icon::Text, "Textos"),
    (Page::Behaviour, Icon::Behaviour, "Automação"),
    (Page::Settings, Icon::Settings, "Ajustes"),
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
    status: Option<String>,
    page: Page,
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
        let mut app = Self {
            link: start(move || repaint.request_repaint()),
            settings: Settings::default(),
            status: Some("Procurando a câmera".to_string()),
            page: Page::Camera,
            config: Config::load(),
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

    fn send(&self, request: Request) {
        // The thread only stops when the window closes.
        let _ = self.link.requests.send(request);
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

    fn receive(&mut self, busy: bool) {
        for update in self.link.updates.try_iter() {
            match update {
                Update::Settings(mut settings) => {
                    self.status = None;
                    // A value read before the last change must not undo what is
                    // being dragged or typed.
                    if busy {
                        continue;
                    }
                    std::mem::swap(&mut self.settings, &mut settings);
                }
                Update::Connected => self.status = None,
                Update::Failed(error) => self.status = Some(error),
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
        if let Some(preset) = recall {
            self.send(Request::Recall(preset as u8));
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

    fn slider(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        (min, max): (i16, i16),
        field: fn(&mut Settings) -> &mut Option<i16>,
    ) {
        ui.label(label);
        let mut value = field(&mut self.settings).unwrap_or(min);
        if ui.add(egui::Slider::new(&mut value, min..=max)).changed() {
            *field(&mut self.settings) = Some(value);
            self.set(|settings| *field(settings) = Some(value));
        }
        ui.end_row();
    }

    fn switch(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        field: fn(&mut Settings) -> &mut Option<bool>,
    ) {
        let mut on = field(&mut self.settings).unwrap_or(false);
        if widgets::switch(ui, &mut on, label).changed() {
            *field(&mut self.settings) = Some(on);
            self.set(|settings| *field(settings) = Some(on));
        }
    }

    fn choice(
        &mut self,
        ui: &mut egui::Ui,
        names: [&str; 3],
        field: fn(&mut Settings) -> &mut Option<i16>,
    ) {
        let current = field(&mut self.settings).unwrap_or(0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (value, name) in (0..).zip(names) {
                let mut text = egui::RichText::new(name);
                if current == value {
                    text = text.color(INK);
                }
                if ui.selectable_label(current == value, text).clicked() {
                    *field(&mut self.settings) = Some(value);
                    self.set(|settings| *field(settings) = Some(value));
                }
            }
        });
    }

    fn camera(&mut self, ui: &mut egui::Ui) {
        card(ui, "Movimento", |ui| {
            ui.horizontal(|ui| {
                self.stick = widgets::stick(ui, self.keys);
                ui.add_space(24.0);
                self.arrows_pad(ui);
            });
            ui.small(
                "Teclado: setas movem, Home volta à frente, 1 e 2 vão às posições, + e - dão zoom.",
            );
            self.settings.step.get_or_insert(DEFAULT_STEP);
            egui::Grid::new("step").num_columns(2).show(ui, |ui| {
                self.slider(ui, "Passo por toque", range::STEP, |s| &mut s.step);
            });
        });
        card(ui, "Posições salvas", |ui| {
            for preset in 0..PRESETS {
                ui.horizontal(|ui| {
                    ui.label(format!("Posição {}", preset + 1));
                    if ui.button("Ir").clicked() {
                        self.send(Request::Recall(preset));
                    }
                    if ui.button("Salvar aqui").clicked() {
                        self.send(Request::Save(preset));
                    }
                });
            }
        });
        card(ui, "Zoom", |ui| {
            egui::Grid::new("zoom").num_columns(2).show(ui, |ui| {
                self.slider(ui, "Ampliação (%)", range::ZOOM, |s| &mut s.zoom);
            });
            self.switch(ui, "Privacidade (vídeo preto)", |s| &mut s.privacy);
        });
    }

    fn arrows_pad(&mut self, ui: &mut egui::Ui) {
        let step = self.step();
        let tap = |pan: i16, tilt: i16| Request::Move {
            pan: pan * step,
            tilt: tilt * (step / 2),
        };
        egui::Grid::new("pad").spacing([4.0, 4.0]).show(ui, |ui| {
            let rows = [
                [None, Some((Icon::Up, "Cima", tap(0, 1))), None],
                [
                    Some((Icon::Left, "Esquerda", tap(-1, 0))),
                    Some((Icon::Front, "Frente", Request::Centre)),
                    Some((Icon::Right, "Direita", tap(1, 0))),
                ],
                [None, Some((Icon::Down, "Baixo", tap(0, -1))), None],
            ];
            for row in rows {
                for button in row {
                    match button {
                        Some((icon, name, request)) => {
                            if icon_button(ui, icon, name).clicked() {
                                self.send(request);
                            }
                        }
                        None => {
                            ui.label("");
                        }
                    }
                }
                ui.end_row();
            }
        });
    }

    fn image(&mut self, ui: &mut egui::Ui) {
        card(ui, "Imagem", |ui| {
            egui::Grid::new("image").num_columns(2).show(ui, |ui| {
                self.slider(ui, "Brilho", range::BRIGHTNESS, |s| &mut s.brightness);
                self.slider(ui, "Contraste", range::CONTRAST, |s| &mut s.contrast);
                self.slider(ui, "Saturação", range::SATURATION, |s| &mut s.saturation);
                self.slider(ui, "Matiz", range::HUE, |s| &mut s.hue);
                self.slider(ui, "Nitidez", range::SHARPNESS, |s| &mut s.sharpness);
            });
        });
        card(ui, "Cor e luz", |ui| {
            let mut automatic = self.settings.white_balance_auto != Some(0);
            if widgets::switch(ui, &mut automatic, "Branco automático").changed() {
                let value = Some(i16::from(automatic));
                self.settings.white_balance_auto = value;
                self.set(|settings| settings.white_balance_auto = value);
            }
            ui.add_enabled_ui(!automatic, |ui| {
                egui::Grid::new("white").num_columns(2).show(ui, |ui| {
                    self.slider(ui, "Temperatura (K)", range::WHITE_BALANCE, |s| {
                        &mut s.white_balance
                    });
                });
            });
            ui.label("Rede elétrica");
            self.choice(ui, POWER_LINE, |s| &mut s.power_line);
        });
        card(ui, "Orientação", |ui| {
            self.switch(ui, "Espelhar", |s| &mut s.mirror);
            self.switch(ui, "Virar de cabeça para baixo", |s| &mut s.flip);
        });
    }

    fn captions(&mut self, ui: &mut egui::Ui) {
        card(ui, "Textos no vídeo", |ui| {
            let mut text = self.settings.text.clone().unwrap_or_default();
            let field = egui::TextEdit::singleline(&mut text)
                .hint_text("Texto livre")
                .char_limit(MAX_TEXT)
                .desired_width(f32::INFINITY);
            if ui.add(field).changed() {
                self.settings.text = Some(text.clone());
                self.set(|settings| settings.text = Some(text));
            }
            self.switch(ui, "Mostrar o texto (canto esquerdo)", |s| &mut s.show_text);
            self.switch(ui, "Mostrar data e hora (canto direito)", |s| {
                &mut s.show_clock
            });
            ui.small("A tecla de microfone do controle remoto liga e desliga os dois.");
        });
    }

    fn behaviour(&mut self, ui: &mut egui::Ui) {
        card(ui, "Rastreamento", |ui| {
            self.choice(ui, TRACKING, |s| &mut s.tracking);
            ui.small("A câmera gira para manter a pessoa ou o rosto no centro.");
        });
        card(ui, "Gestos", |ui| {
            self.switch(ui, "Gestos com a mão", |s| &mut s.gestures);
            ui.small("Sinal de OK liga o rastreamento; joinha alterna a privacidade.");
        });
    }

    fn preferences(&mut self, ui: &mut egui::Ui) {
        card(ui, "Atualização", |ui| {
            ui.label(format!("Versão {VERSION}"));
            if widgets::switch(
                ui,
                &mut self.config.auto_update,
                "Atualizar automaticamente",
            )
            .changed()
            {
                self.save_config();
            }
            let checking = matches!(self.updating, Updating::Checking(_));
            if ui
                .add_enabled(!checking, egui::Button::new("Verificar agora"))
                .clicked()
            {
                self.check_update(ui.ctx());
            }
            match &self.updating {
                Updating::Idle => {}
                Updating::Checking(_) => {
                    ui.spinner();
                }
                Updating::UpToDate => {
                    ui.colored_label(GREEN, "Você está na versão mais recente.");
                }
                Updating::Ready(version) => {
                    ui.colored_label(GREEN, format!("Versão {version} instalada."));
                }
                Updating::Failed(error) => {
                    ui.colored_label(RED, error);
                }
            }
        });
        card(ui, "Câmera", |ui| {
            ui.label("Volta todos os ajustes da câmera ao padrão de fábrica.");
            if ui.button("Restaurar padrões").clicked() {
                self.send(Request::Restore);
            }
        });
    }

    fn side_menu(&mut self, ui: &mut egui::Ui) {
        let wide = self.config.wide;
        let colors = theme::colors(ui);
        egui::Panel::left("menu")
            .resizable(false)
            .exact_size(if wide { 170.0 } else { 58.0 })
            .frame(
                egui::Frame::new()
                    .fill(colors.bar)
                    .inner_margin(egui::Margin::symmetric(0, 8)),
            )
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                if nav(ui, Icon::Menu, "Recolher", false, wide).clicked() {
                    self.config.wide = !wide;
                    self.save_config();
                }
                for (page, icon, name) in PAGES {
                    if nav(ui, icon, name, self.page == page, wide).clicked() {
                        self.page = page;
                    }
                }
            });
    }

    fn footer(&mut self, ui: &mut egui::Ui) {
        let colors = theme::colors(ui);
        egui::Panel::bottom("status")
            .frame(
                egui::Frame::new()
                    .fill(colors.bar)
                    .inner_margin(egui::Margin::symmetric(20, 8)),
            )
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    match &self.status {
                        Some(error) => ui.colored_label(RED, error),
                        None => ui.colored_label(GREEN, "Câmera conectada"),
                    };
                    if let Updating::Ready(version) = &self.updating {
                        ui.separator();
                        ui.colored_label(AMBER, format!("Versão {version} pronta."));
                        if ui.button("Reiniciar").clicked() {
                            self.restart(ui.ctx());
                        }
                    }
                });
            });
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
        let busy = context.egui_is_using_pointer() || context.egui_wants_keyboard_input();
        self.receive(busy);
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
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 14.0;
                        match self.page {
                            Page::Camera => self.camera(ui),
                            Page::Image => self.image(ui),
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
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([720.0, 640.0])
            .with_min_inner_size([520.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Webcam eeasy",
        options,
        Box::new(|context| Ok(Box::new(App::new(&context.egui_ctx)))),
    )
}
