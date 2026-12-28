//! The side menu and the status line.

use eframe::egui;

use super::{nav, theme, App, Icon, Instant, Updating, AMBER, GREEN, NOTICE, PAGES, RED};

impl App {
    pub fn side_menu(&mut self, ui: &mut egui::Ui) {
        let wide = self.config.wide;
        let colors = theme::colors(ui);
        let width = 58.0
            + 122.0
                * ui.ctx()
                    .animate_bool_with_time(egui::Id::unique("menu width"), wide, 0.18);
        egui::Panel::left("menu")
            .resizable(false)
            .exact_size(width)
            .frame(
                egui::Frame::new()
                    .fill(colors.bar)
                    .inner_margin(egui::Margin::symmetric(0, 8)),
            )
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                let collapse = self.tr("Recolher", "Collapse");
                if nav(ui, Icon::Menu, collapse, false, wide).clicked() {
                    self.config.wide = !wide;
                    self.save_config();
                }
                for (page, icon, portuguese, english) in PAGES {
                    let name = self.tr(portuguese, english);
                    if nav(ui, icon, name, self.page == page, wide).clicked() && self.page != page {
                        self.page = page;
                        self.page_opened = Instant::now();
                    }
                }
            });
    }

    pub fn footer(&mut self, ui: &mut egui::Ui) {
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
                    match self.status.as_deref() {
                        _ if self.connected => {
                            ui.colored_label(
                                GREEN,
                                self.tr("Câmera conectada", "Camera connected"),
                            );
                        }
                        None | Some("camera not found") => {
                            ui.colored_label(
                                RED,
                                self.tr("Procurando a câmera", "Looking for the camera"),
                            );
                        }
                        Some(error) => {
                            ui.colored_label(RED, error);
                        }
                    }
                    if let Some((message, since)) = &self.notice {
                        if since.elapsed() < NOTICE {
                            ui.separator();
                            ui.colored_label(AMBER, message);
                        }
                    }
                    if let Updating::Ready(version) = &self.updating {
                        ui.separator();
                        let ready = self.tr("pronta", "ready");
                        let version = self.tr("Versão", "Version").to_string() + " " + version;
                        ui.colored_label(AMBER, format!("{version} {ready}."));
                        if ui.button(self.tr("Reiniciar", "Restart")).clicked() {
                            self.restart(ui.ctx());
                        }
                    }
                });
            });
    }
}
