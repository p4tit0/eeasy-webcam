use eframe::egui;
use protocol::MAX_TEXT;

use super::App;
use crate::widgets::card;

impl App {
    pub fn captions(&mut self, ui: &mut egui::Ui) {
        card(ui, self.tr("Textos no vídeo", "Text on the video"), |ui| {
            let mut text = self.settings.text.clone().unwrap_or_default();
            let field = egui::TextEdit::singleline(&mut text)
                .hint_text(self.tr("Texto livre", "Any text"))
                .char_limit(MAX_TEXT)
                .desired_width(f32::INFINITY);
            if ui.add(field).changed() {
                self.settings.text = Some(text.clone());
                self.set(|settings| settings.text = Some(text));
            }
            let name = self.tr(
                "Mostrar o texto (canto esquerdo)",
                "Show the text (left corner)",
            );
            self.switch(ui, name, |s| &mut s.show_text);
            let name = self.tr(
                "Mostrar data e hora (canto direito)",
                "Show date and time (right corner)",
            );
            self.switch(ui, name, |s| &mut s.show_clock);
            ui.small(self.tr(
                "A tecla de microfone do controle remoto liga e desliga os dois.",
                "The microphone key of the remote turns both on and off.",
            ));
        });
    }
}
