use eeasy_app::desktop;
use eeasy_app::i18n::Language;
use eframe::egui;
use protocol::Request;

use super::{segment, App};
use crate::theme::{GREEN, RED};
use crate::widgets::{self, card};
use crate::{Updating, ICON};

const VERSION: &str = env!("CARGO_PKG_VERSION");

impl App {
    pub fn preferences(&mut self, ui: &mut egui::Ui) {
        card(ui, self.tr("Idioma", "Language"), |ui| {
            let system = self.tr("Do sistema", "System");
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (language, name) in [
                    (None, system),
                    (Some(Language::Portuguese), "Português"),
                    (Some(Language::English), "English"),
                ] {
                    if segment(ui, self.config.language == language, name).clicked() {
                        self.config.language = language;
                        self.language = language.unwrap_or_else(Language::system);
                        self.save_config();
                    }
                }
            });
        });
        card(ui, self.tr("Atualização", "Updates"), |ui| {
            ui.label(format!("{} {VERSION}", self.tr("Versão", "Version")));
            let name = self.tr("Atualizar automaticamente", "Update automatically");
            if widgets::switch(ui, &mut self.config.auto_update, name).changed() {
                self.save_config();
            }
            let checking = matches!(self.updating, Updating::Checking(_));
            let check = egui::Button::new(self.tr("Verificar agora", "Check now"));
            if ui.add_enabled(!checking, check).clicked() {
                self.check_update(ui.ctx());
            }
            match &self.updating {
                Updating::Idle => {}
                Updating::Checking(_) => {
                    ui.spinner();
                }
                Updating::UpToDate => {
                    ui.colored_label(
                        GREEN,
                        self.tr(
                            "Você está na versão mais recente.",
                            "You have the latest version.",
                        ),
                    );
                }
                Updating::Ready(version) => {
                    let installed = self.tr("instalada", "installed");
                    let text = format!("{} {version} {installed}.", self.tr("Versão", "Version"));
                    ui.colored_label(GREEN, text);
                }
                Updating::Failed(error) => {
                    ui.colored_label(RED, error);
                }
            }
        });
        if cfg!(target_os = "linux") {
            self.menu_entry(ui);
        }
        card(ui, self.tr("Câmera", "Camera"), |ui| {
            ui.label(self.tr(
                "Volta todos os ajustes da câmera ao padrão de fábrica.",
                "Puts every setting of the camera back to the factory value.",
            ));
            if ui
                .button(self.tr("Restaurar padrões", "Restore defaults"))
                .clicked()
            {
                self.send(Request::Restore);
            }
        });
    }

    fn menu_entry(&mut self, ui: &mut egui::Ui) {
        card(
            ui,
            self.tr("Menu de aplicativos", "Application menu"),
            |ui| {
                let add = self.tr("Adicionar ao menu", "Add to the menu");
                let done = self.tr("Atalho criado.", "Shortcut created.");
                if ui.button(add).clicked() {
                    let added = self
                        .program
                        .as_deref()
                        .ok_or_else(|| std::io::Error::other("unknown program path"))
                        .and_then(|program| desktop::add(program, ICON));
                    match added {
                        Ok(()) => self.warn(done.to_string()),
                        Err(error) => self.warn(error.to_string()),
                    }
                }
            },
        );
    }
}
