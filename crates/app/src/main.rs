// No console window behind the application on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eeasy_app::{start, Link, Update};
use eframe::egui;
use protocol::{range, Request, Settings, MAX_TEXT, PRESETS};

const PAN_STEP: i16 = 200;
const TILT_STEP: i16 = 100;
const TRACKING: [&str; 3] = ["Desligado", "Pessoa", "Rosto"];
const POWER_LINE: [&str; 3] = ["Desligado", "50 Hz", "60 Hz"];

struct App {
    link: Link,
    settings: Settings,
    status: Option<String>,
}

impl App {
    fn send(&self, request: Request) {
        // The thread only stops when the window closes.
        let _ = self.link.requests.send(request);
    }

    fn set(&self, change: impl FnOnce(&mut Settings)) {
        let mut settings = Settings::default();
        change(&mut settings);
        self.send(Request::Set(settings));
    }

    fn receive(&mut self, dragging: bool) {
        for update in self.link.updates.try_iter() {
            match update {
                Update::Settings(settings) => {
                    self.status = None;
                    // A value read before the last change must not move the slider back.
                    if !dragging {
                        self.settings = settings;
                    }
                }
                Update::Connected => self.status = None,
                Update::Failed(error) => self.status = Some(error),
            }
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
        if ui.checkbox(&mut on, label).changed() {
            *field(&mut self.settings) = Some(on);
            self.set(|settings| *field(settings) = Some(on));
        }
    }

    fn choice(
        &mut self,
        ui: &mut egui::Ui,
        label: &str,
        names: [&str; 3],
        field: fn(&mut Settings) -> &mut Option<i16>,
    ) {
        ui.label(label);
        let current = field(&mut self.settings).unwrap_or(0);
        ui.horizontal(|ui| {
            for (value, name) in (0..).zip(names) {
                if ui.selectable_label(current == value, name).clicked() {
                    *field(&mut self.settings) = Some(value);
                    self.set(|settings| *field(settings) = Some(value));
                }
            }
        });
        ui.end_row();
    }

    fn image(&mut self, ui: &mut egui::Ui) {
        ui.heading("Imagem");
        egui::Grid::new("image").num_columns(2).show(ui, |ui| {
            self.slider(ui, "Zoom (%)", range::ZOOM, |s| &mut s.zoom);
            self.slider(ui, "Brilho", range::BRIGHTNESS, |s| &mut s.brightness);
            self.slider(ui, "Contraste", range::CONTRAST, |s| &mut s.contrast);
            self.slider(ui, "Saturação", range::SATURATION, |s| &mut s.saturation);
            self.slider(ui, "Matiz", range::HUE, |s| &mut s.hue);
            self.slider(ui, "Nitidez", range::SHARPNESS, |s| &mut s.sharpness);

            ui.label("Branco automático");
            let mut automatic = self.settings.white_balance_auto != Some(0);
            if ui.checkbox(&mut automatic, "").changed() {
                let value = Some(i16::from(automatic));
                self.settings.white_balance_auto = value;
                self.set(|settings| settings.white_balance_auto = value);
            }
            ui.end_row();
            ui.add_enabled_ui(!automatic, |ui| ui.label("Temperatura (K)"));
            let mut kelvin = self.settings.white_balance.unwrap_or(4600);
            let (min, max) = range::WHITE_BALANCE;
            let slider = egui::Slider::new(&mut kelvin, min..=max);
            if ui.add_enabled(!automatic, slider).changed() {
                self.settings.white_balance = Some(kelvin);
                self.set(|settings| settings.white_balance = Some(kelvin));
            }
            ui.end_row();

            self.choice(ui, "Rede elétrica", POWER_LINE, |s| &mut s.power_line);
        });
        ui.horizontal(|ui| {
            self.switch(ui, "Espelhar", |s| &mut s.mirror);
            self.switch(ui, "Virar de cabeça para baixo", |s| &mut s.flip);
        });
    }

    fn behaviour(&mut self, ui: &mut egui::Ui) {
        ui.heading("Comportamento");
        self.switch(ui, "Privacidade (vídeo preto)", |s| &mut s.privacy);
        egui::Grid::new("behaviour").num_columns(2).show(ui, |ui| {
            self.choice(ui, "Rastreamento", TRACKING, |s| &mut s.tracking);
        });
        self.switch(ui, "Gestos com a mão", |s| &mut s.gestures);
        ui.small("Sinal de OK liga o rastreamento; joinha alterna a privacidade.");
    }

    fn captions(&mut self, ui: &mut egui::Ui) {
        ui.heading("Textos no vídeo");
        let mut text = self.settings.text.clone().unwrap_or_default();
        let field = egui::TextEdit::singleline(&mut text)
            .hint_text("Texto livre")
            .char_limit(MAX_TEXT);
        if ui.add(field).changed() {
            self.settings.text = Some(text.clone());
            self.set(|settings| settings.text = Some(text));
        }
        ui.horizontal(|ui| {
            self.switch(ui, "Mostrar texto", |s| &mut s.show_text);
            self.switch(ui, "Mostrar data e hora", |s| &mut s.show_clock);
        });
    }

    fn movement(&mut self, ui: &mut egui::Ui) {
        ui.heading("Movimento");
        let step = |pan, tilt| Request::Move { pan, tilt };
        ui.horizontal(|ui| {
            for (name, request) in [
                ("Esquerda", step(-PAN_STEP, 0)),
                ("Cima", step(0, TILT_STEP)),
                ("Baixo", step(0, -TILT_STEP)),
                ("Direita", step(PAN_STEP, 0)),
                ("Frente", Request::Centre),
            ] {
                if ui.button(name).clicked() {
                    self.send(request);
                }
            }
        });
        ui.horizontal(|ui| {
            for preset in 0..PRESETS {
                let number = preset + 1;
                if ui.button(format!("Ir para {number}")).clicked() {
                    self.send(Request::Recall(preset));
                }
                if ui.button(format!("Salvar {number}")).clicked() {
                    self.send(Request::Save(preset));
                }
            }
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let dragging = ui.ctx().egui_is_using_pointer();
        self.receive(dragging);
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                if let Some(error) = &self.status {
                    ui.colored_label(ui.visuals().error_fg_color, error);
                    ui.separator();
                }
                self.image(ui);
                ui.separator();
                self.behaviour(ui);
                ui.separator();
                self.captions(ui);
                ui.separator();
                self.movement(ui);
                ui.separator();
                if ui.button("Restaurar padrões").clicked() {
                    self.send(Request::Restore);
                }
            });
        });
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([460.0, 700.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Webcam eeasy",
        options,
        Box::new(|context| {
            let context = context.egui_ctx.clone();
            Ok(Box::new(App {
                link: start(move || context.request_repaint()),
                settings: Settings::default(),
                status: Some("Procurando a câmera".to_string()),
            }))
        }),
    )
}
