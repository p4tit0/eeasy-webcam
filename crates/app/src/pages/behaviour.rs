use eframe::egui::{self, vec2, Align2, FontId, Sense, Stroke, StrokeKind};
use protocol::{action, DEFAULT_ACTIONS};

use super::App;
use crate::theme;
use crate::widgets::card;

/// Short mark, then the names, in the order of `protocol::GESTURES`.
const HANDS: [(&str, &str, &str); 5] = [
    ("OK", "Sinal de OK", "OK sign"),
    ("5", "Palma aberta", "Open palm"),
    ("+1", "Joinha", "Thumb up"),
    ("-1", "Polegar para baixo", "Thumb down"),
    ("L", "L com polegar e indicador", "L with thumb and index"),
];

/// In the order of the codes of `protocol::action`.
const ACTIONS: [(&str, &str); action::LAST as usize + 1] = [
    ("Nada", "Nothing"),
    ("Liga o rastreamento", "Toggle tracking"),
    ("Liga a privacidade", "Toggle privacy"),
    ("Volta à frente", "Face the front"),
    ("Vai à posição 1", "Go to position 1"),
    ("Vai à posição 2", "Go to position 2"),
    ("Aproxima", "Zoom in"),
    ("Afasta", "Zoom out"),
    ("Liga os textos", "Toggle text"),
];

impl App {
    pub fn behaviour(&mut self, ui: &mut egui::Ui) {
        card(ui, self.tr("Rastreamento", "Tracking"), |ui| {
            let names = [
                self.tr("Desligado", "Off"),
                self.tr("Pessoa", "Person"),
                self.tr("Rosto", "Face"),
            ];
            self.choice(ui, names, |s| &mut s.tracking);
            ui.small(self.tr(
                "A câmera gira para manter a pessoa ou o rosto no centro.",
                "The camera turns to keep the person or the face in the middle.",
            ));
        });
        card(ui, self.tr("Gestos", "Gestures"), |ui| {
            let name = self.tr("Gestos com a mão", "Hand gestures");
            self.switch(ui, name, |s| &mut s.gestures);
            let enabled = self.settings.gestures == Some(true);
            ui.add_enabled_ui(enabled, |ui| {
                let mut actions = self.settings.actions.unwrap_or(DEFAULT_ACTIONS);
                let before = actions;
                for ((mark, portuguese, english), chosen) in HANDS.into_iter().zip(&mut actions) {
                    ui.horizontal(|ui| {
                        gesture_icon(ui, mark);
                        let name = self.tr(portuguese, english);
                        ui.allocate_ui(vec2(190.0, 40.0), |ui| {
                            ui.set_min_width(190.0);
                            ui.centered_and_justified(|ui| ui.label(name));
                        });
                        let (portuguese, english) = ACTIONS[usize::from(*chosen).min(8)];
                        egui::ComboBox::from_id_salt(mark)
                            .width(190.0)
                            .selected_text(self.tr(portuguese, english))
                            .show_ui(ui, |ui| {
                                for (value, (portuguese, english)) in (0..).zip(ACTIONS) {
                                    let name = self.tr(portuguese, english);
                                    ui.selectable_value(chosen, value, name);
                                }
                            });
                    });
                }
                if actions != before {
                    self.settings.actions = Some(actions);
                    self.set(|settings| settings.actions = Some(actions));
                }
            });
        });
    }
}

fn gesture_icon(ui: &mut egui::Ui, mark: &str) {
    let colors = theme::colors(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
    ui.painter().rect(
        rect,
        3.0,
        colors.background,
        Stroke::new(1.0, colors.line),
        StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        mark,
        FontId::new(16.0, theme::strong()),
        theme::TEAL,
    );
}
