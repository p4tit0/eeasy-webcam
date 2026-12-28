//! One module per entry of the side menu, and the controls they share.

mod behaviour;
mod camera;
mod captions;
mod image;
pub mod pictures;
mod settings;

use eframe::egui;
use protocol::Settings;

use super::theme::INK;
use super::widgets::{self, Icon, Steps};
use super::App;

impl App {
    /// A slider bound to one of the numbers of the camera.
    fn number(
        &mut self,
        ui: &mut egui::Ui,
        icon: Icon,
        name: &str,
        range: (i16, i16),
        steps: Steps,
        field: fn(&mut Settings) -> &mut Option<i16>,
    ) {
        let mut value = field(&mut self.settings).unwrap_or(range.0);
        if widgets::slider(ui, icon, name, &mut value, range, steps).changed {
            *field(&mut self.settings) = Some(value);
            self.set(|settings| *field(settings) = Some(value));
        }
    }

    fn switch(
        &mut self,
        ui: &mut egui::Ui,
        name: &str,
        field: fn(&mut Settings) -> &mut Option<bool>,
    ) {
        let mut on = field(&mut self.settings).unwrap_or(false);
        if widgets::switch(ui, &mut on, name).changed() {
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
                if segment(ui, current == value, name).clicked() {
                    *field(&mut self.settings) = Some(value);
                    self.set(|settings| *field(settings) = Some(value));
                }
            }
        });
    }
}

fn segment(ui: &mut egui::Ui, selected: bool, name: &str) -> egui::Response {
    let mut text = egui::RichText::new(name);
    if selected {
        text = text.color(INK);
    }
    ui.selectable_label(selected, text)
}
