use eframe::egui;
use protocol::{range, Request, Settings, LOOKS, MAX_NAME};

use super::{App, Icon, Steps};
use crate::widgets::{self, card};

/// Ready made adjustments: names, then brightness, contrast, saturation, hue,
/// sharpness and colour temperature, automatic when absent.
type Look = (&'static str, &'static str, [i16; 5], Option<i16>);

const READY: [Look; 6] = [
    ("Padrão", "Standard", [0, 128, 128, 0, 4], None),
    ("Vívido", "Vivid", [4, 140, 175, 0, 5], None),
    ("Suave", "Soft", [6, 112, 115, 0, 2], None),
    ("Quente", "Warm", [2, 130, 138, 0, 4], Some(5600)),
    ("Frio", "Cool", [0, 132, 125, 0, 4], Some(3600)),
    ("Preto e branco", "Black and white", [0, 145, 0, 0, 4], None),
];

fn settings_of(
    ([brightness, contrast, saturation, hue, sharpness], temperature): Values,
) -> Settings {
    Settings {
        brightness: Some(brightness),
        contrast: Some(contrast),
        saturation: Some(saturation),
        hue: Some(hue),
        sharpness: Some(sharpness),
        white_balance_auto: Some(i16::from(temperature.is_none())),
        white_balance: temperature,
        ..Settings::default()
    }
}

type Values = ([i16; 5], Option<i16>);

impl App {
    pub fn image(&mut self, ui: &mut egui::Ui) {
        self.looks_card(ui);
        card(ui, self.tr("Imagem", "Image"), |ui| {
            let name = self.tr("Brilho", "Brightness");
            let steps = Steps { small: 1, big: 10 };
            self.number(ui, Icon::Brightness, name, range::BRIGHTNESS, steps, |s| {
                &mut s.brightness
            });
            let name = self.tr("Contraste", "Contrast");
            let steps = Steps { small: 1, big: 32 };
            self.number(ui, Icon::Contrast, name, range::CONTRAST, steps, |s| {
                &mut s.contrast
            });
            let name = self.tr("Saturação", "Saturation");
            let steps = Steps { small: 1, big: 32 };
            self.number(ui, Icon::Saturation, name, range::SATURATION, steps, |s| {
                &mut s.saturation
            });
            let name = self.tr("Matiz", "Hue");
            let steps = Steps { small: 1, big: 15 };
            self.number(ui, Icon::Hue, name, range::HUE, steps, |s| &mut s.hue);
            let name = self.tr("Nitidez", "Sharpness");
            let steps = Steps { small: 1, big: 2 };
            self.number(ui, Icon::Sharpness, name, range::SHARPNESS, steps, |s| {
                &mut s.sharpness
            });
        });
        card(ui, self.tr("Cor e luz", "Colour and light"), |ui| {
            let mut automatic = self.settings.white_balance_auto != Some(0);
            let name = self.tr("Branco automático", "Automatic white balance");
            if widgets::switch(ui, &mut automatic, name).changed() {
                let value = Some(i16::from(automatic));
                self.settings.white_balance_auto = value;
                self.set(|settings| settings.white_balance_auto = value);
            }
            ui.add_enabled_ui(!automatic, |ui| {
                let name = self.tr("Temperatura (K)", "Temperature (K)");
                let steps = Steps {
                    small: 100,
                    big: 500,
                };
                self.number(
                    ui,
                    Icon::Temperature,
                    name,
                    range::WHITE_BALANCE,
                    steps,
                    |s| &mut s.white_balance,
                );
            });
            ui.label(self.tr("Rede elétrica", "Power line frequency"));
            let off = self.tr("Desligado", "Off");
            self.choice(ui, [off, "50 Hz", "60 Hz"], |s| &mut s.power_line);
        });
        card(ui, self.tr("Orientação", "Orientation"), |ui| {
            let name = self.tr("Espelhar", "Mirror");
            self.switch(ui, name, |s| &mut s.mirror);
            let name = self.tr("Virar de cabeça para baixo", "Upside down");
            self.switch(ui, name, |s| &mut s.flip);
        });
    }

    fn looks_card(&mut self, ui: &mut egui::Ui) {
        card(ui, self.tr("Predefinições", "Presets"), |ui| {
            ui.horizontal_wrapped(|ui| {
                for (portuguese, english, values, temperature) in READY {
                    if ui.button(self.tr(portuguese, english)).clicked() {
                        let wanted = settings_of((values, temperature));
                        self.send(Request::Set(wanted));
                    }
                }
            });
            let looks = self.looks.clone();
            for (number, name) in (0u8..).zip(&looks) {
                ui.horizontal(|ui| {
                    ui.label(name);
                    if ui.button(self.tr("Aplicar", "Apply")).clicked() {
                        self.send(Request::ApplyLook(number));
                    }
                    if ui.button(self.tr("Apagar", "Delete")).clicked() {
                        self.send(Request::DeleteLook(number));
                    }
                });
            }
            ui.horizontal(|ui| {
                let hint = self.tr("Nome da predefinição", "Preset name");
                ui.add(
                    egui::TextEdit::singleline(&mut self.look_name)
                        .hint_text(hint)
                        .char_limit(MAX_NAME)
                        .desired_width(200.0),
                );
                let name = self.look_name.trim().to_string();
                let room = looks.len() < LOOKS || looks.contains(&name);
                let save = egui::Button::new(self.tr("Salvar ajustes atuais", "Save current"));
                if ui.add_enabled(!name.is_empty() && room, save).clicked() {
                    self.send(Request::SaveLook(name));
                    self.look_name.clear();
                }
            });
        });
    }
}
