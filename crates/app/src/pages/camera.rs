use eframe::egui;
use protocol::{range, Request, DEFAULT_STEP, MAX_NAME, POSITIONS, PRESETS};

use super::{App, Icon, Steps};
use crate::widgets::{self, card, icon_button};

impl App {
    pub fn camera(&mut self, ui: &mut egui::Ui) {
        card(ui, self.tr("Movimento", "Movement"), |ui| {
            ui.horizontal(|ui| {
                self.stick = widgets::stick(ui, self.keys);
                ui.add_space(24.0);
                self.arrows_pad(ui);
            });
            ui.small(self.tr(
                "Teclado: setas movem, Home volta à frente, 1 e 2 vão às posições, + e - dão zoom.",
                "Keyboard: arrows move, Home faces the front, 1 and 2 go to positions, + and - zoom.",
            ));
            self.settings.step.get_or_insert(DEFAULT_STEP);
            let name = self.tr("Passo por toque", "Step per tap");
            let steps = Steps {
                small: 10,
                big: 100,
            };
            self.number(ui, Icon::Step, name, range::STEP, steps, |s| &mut s.step);
        });
        card(ui, "Zoom", |ui| {
            let name = self.tr("Ampliação (%)", "Magnification (%)");
            let steps = Steps { small: 5, big: 50 };
            self.number(ui, Icon::Zoom, name, range::ZOOM, steps, |s| &mut s.zoom);
            let name = self.tr("Privacidade (vídeo preto)", "Privacy (black video)");
            self.switch(ui, name, |s| &mut s.privacy);
        });
        self.positions(ui);
    }

    fn positions(&mut self, ui: &mut egui::Ui) {
        card(ui, self.tr("Posições salvas", "Saved positions"), |ui| {
            let saved: Vec<Option<i16>> = (0..usize::from(POSITIONS))
                .map(|number| {
                    let position = self.positions.get(number)?.as_ref()?;
                    Some(position.zoom)
                })
                .collect();
            for (number, zoom) in (0..POSITIONS).zip(&saved) {
                // The first two are those of the remote and are always listed.
                if number >= PRESETS && zoom.is_none() {
                    continue;
                }
                ui.horizontal(|ui| {
                    let fallback = format!("{} {}", self.tr("Posição", "Position"), number + 1);
                    let field = egui::TextEdit::singleline(&mut self.names[usize::from(number)])
                        .hint_text(fallback)
                        .char_limit(MAX_NAME)
                        .desired_width(170.0);
                    if ui.add_enabled(zoom.is_some(), field).lost_focus() {
                        let name = self.names[usize::from(number)].clone();
                        self.send(Request::Rename(number, name));
                    }
                    if ui
                        .add_enabled(zoom.is_some(), egui::Button::new(self.tr("Ir", "Go")))
                        .clicked()
                    {
                        self.send(Request::Recall(number));
                    }
                    if ui.button(self.tr("Salvar aqui", "Save here")).clicked() {
                        self.send(Request::Save(number));
                    }
                    if let Some(zoom) = zoom {
                        if ui.button(self.tr("Apagar", "Delete")).clicked() {
                            self.send(Request::Delete(number));
                        }
                        ui.small(format!("zoom {zoom}%"));
                    }
                });
            }
            let free = (PRESETS..POSITIONS).find(|&number| saved[usize::from(number)].is_none());
            let add = egui::Button::new(self.tr("Adicionar esta posição", "Add this position"));
            if ui.add_enabled(free.is_some(), add).clicked() {
                if let Some(number) = free {
                    self.send(Request::Save(number));
                }
            }
            ui.small(self.tr(
                "O controle remoto alcança só as duas primeiras; as demais são usadas pelo programa.",
                "The remote reaches only the first two; the others are used from this program.",
            ));
        });
    }

    fn arrows_pad(&mut self, ui: &mut egui::Ui) {
        let step = self.step();
        let tap = |pan: i16, tilt: i16| Request::Move {
            pan: pan * step,
            tilt: tilt * (step / 2),
        };
        let up = (Icon::Up, self.tr("Cima", "Up"), tap(0, 1));
        let left = (Icon::Left, self.tr("Esquerda", "Left"), tap(-1, 0));
        let front = (Icon::Front, self.tr("Frente", "Front"), Request::Centre);
        let right = (Icon::Right, self.tr("Direita", "Right"), tap(1, 0));
        let down = (Icon::Down, self.tr("Baixo", "Down"), tap(0, -1));
        egui::Grid::new("pad").spacing([4.0, 4.0]).show(ui, |ui| {
            let rows = [
                [None, Some(up), None],
                [Some(left), Some(front), Some(right)],
                [None, Some(down), None],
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
}
