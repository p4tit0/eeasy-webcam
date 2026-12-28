use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

use eeasy_app::config;
use eeasy_app::editor::{self, Edit, Kept};
use eeasy_app::Job;
use eframe::egui::{
    self, pos2, vec2, Color32, ColorImage, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions,
};
use image::RgbaImage;
use protocol::{Placement, Request, PICTURES};

use super::{App, Icon, Steps};
use crate::theme::{self, AMBER, TEAL};
use crate::widgets::{self, card};

/// Longest side of what is adjusted while a slider moves.
const PREVIEW: u32 = 640;
const KINDS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "svg"];

struct Picture {
    original: Vec<u8>,
    source: RgbaImage,
    small: RgbaImage,
    name: String,
    edit: Edit,
    /// What the camera has of it: the adjustments and the width it was sent for.
    sent: Option<(Edit, u16)>,
    texture: Option<(Edit, TextureHandle)>,
}

impl Picture {
    fn read(original: Vec<u8>, name: String, edit: Edit) -> std::io::Result<Self> {
        let source = editor::load(&original)?;
        Ok(Self {
            small: editor::shrink(source.clone(), PREVIEW),
            source,
            original,
            name,
            edit,
            sent: None,
            texture: None,
        })
    }

    fn texture(&mut self, context: &egui::Context, slot: u8) -> &TextureHandle {
        let edit = self.edit;
        if self.texture.as_ref().is_some_and(|(made, _)| *made != edit) {
            self.texture = None;
        }
        let small = &self.small;
        &self
            .texture
            .get_or_insert_with(|| {
                let shown = editor::apply(small, &edit);
                let size = [shown.width() as usize, shown.height() as usize];
                let image = ColorImage::from_rgba_unmultiplied(size, shown.as_raw());
                let name = format!("picture {slot}");
                (
                    edit,
                    context.load_texture(name, image, TextureOptions::LINEAR),
                )
            })
            .1
    }
}

#[derive(Default)]
struct Slot {
    /// As the camera has it.
    stored: Option<Placement>,
    /// As it is being arranged here.
    placement: Placement,
    picture: Option<Picture>,
    /// The copy kept on this PC was already looked for.
    searched: bool,
}

#[derive(Default)]
pub struct Pictures {
    slots: [Slot; PICTURES as usize],
    selected: usize,
    choosing: Option<Receiver<Option<PathBuf>>>,
    /// Position of the picture and of the pointer when a drag began.
    grabbed: Option<((u16, u16), Pos2)>,
}

impl Pictures {
    pub fn receive(&mut self, context: &egui::Context, stored: &[Option<Placement>], busy: bool) {
        for (number, (slot, stored)) in (0..).zip(self.slots.iter_mut().zip(stored)) {
            slot.stored = *stored;
            let Some(placement) = *stored else {
                continue;
            };
            if !busy {
                slot.placement = placement;
            }
            if slot.picture.is_none() && !slot.searched {
                slot.searched = true;
                slot.picture = config::directory()
                    .and_then(|directory| editor::kept(&directory, number))
                    .and_then(|(original, kept)| {
                        let mut picture = Picture::read(original, kept.name, kept.edit).ok()?;
                        picture.sent = Some((kept.edit, kept.width));
                        Some(picture)
                    });
                context.request_repaint();
            }
        }
    }
}

impl App {
    pub fn pictures(&mut self, ui: &mut egui::Ui) {
        self.take_file(ui.ctx());
        card(ui, self.tr("Sobreposições", "Overlays"), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for number in 0..usize::from(PICTURES) {
                    let slot = &self.pictures.slots[number];
                    let mark = if slot.stored.is_some() { " *" } else { "" };
                    let name = format!("{} {}{mark}", self.tr("Imagem", "Picture"), number + 1);
                    let selected = self.pictures.selected == number;
                    if super::segment(ui, selected, &name).clicked() {
                        self.pictures.selected = number;
                    }
                }
            });
            self.stage(ui);
            ui.horizontal(|ui| {
                let waiting = self.pictures.choosing.is_some();
                let open = egui::Button::new(self.tr("Escolher arquivo", "Choose a file"));
                if ui.add_enabled(!waiting, open).clicked() {
                    self.choose_file(ui.ctx());
                }
                let number = self.pictures.selected;
                let slot = &self.pictures.slots[number];
                let (stored, loaded) = (slot.stored.is_some(), slot.picture.is_some());
                if loaded && !stored {
                    let text = self.tr("Colocar no vídeo", "Put on the video");
                    if ui.button(text).clicked() {
                        self.upload(number);
                    }
                }
                if (stored || loaded) && ui.button(self.tr("Remover", "Remove")).clicked() {
                    self.remove(number);
                }
                if let Some(picture) = &self.pictures.slots[number].picture {
                    ui.small(&picture.name);
                }
            });
            ui.small(self.tr(
                "PNG, JPG, WebP ou SVG. A imagem aparece em qualquer programa que use a câmera.",
                "PNG, JPG, WebP or SVG. The picture shows in every program using the camera.",
            ));
        });
        let number = self.pictures.selected;
        let slot = &self.pictures.slots[number];
        if slot.stored.is_none() && slot.picture.is_none() {
            return;
        }
        let mut settled = false;
        card(
            ui,
            self.tr("Posição e tamanho", "Position and size"),
            |ui| {
                settled |= self.arrangement(ui, number);
            },
        );
        if self.pictures.slots[number].picture.is_some() {
            card(ui, self.tr("Editar", "Edit"), |ui| {
                settled |= self.adjustments(ui, number);
            });
        } else {
            ui.small(self.tr(
                "Esta imagem foi enviada de outro computador: dá para mover e remover, não editar.",
                "This picture was sent from another computer: it can be moved and removed, not edited.",
            ));
        }
        if settled && self.pictures.slots[number].stored.is_some() {
            self.apply(number);
        }
    }

    fn stage(&mut self, ui: &mut egui::Ui) {
        let width = ui.available_width().min(640.0);
        let size = vec2(width, width * 9.0 / 16.0);
        let (frame, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let painter = ui.painter_at(frame);
        painter.rect_filled(frame, 0.0, Color32::from_rgb(0x10, 0x14, 0x18));
        let line = Stroke::new(1.0, Color32::from_white_alpha(20));
        for third in [1.0 / 3.0, 2.0 / 3.0] {
            painter.vline(frame.left() + third * frame.width(), frame.y_range(), line);
            painter.hline(frame.x_range(), frame.top() + third * frame.height(), line);
        }
        let selected = self.pictures.selected;
        let context = ui.ctx().clone();
        let mut areas = [None; PICTURES as usize];
        for (number, slot) in (0u8..).zip(&mut self.pictures.slots) {
            if slot.stored.is_none() && slot.picture.is_none() {
                continue;
            }
            let texture = slot
                .picture
                .as_mut()
                .map(|picture| picture.texture(&context, number));
            let size = texture.map_or((1, 1), |texture| {
                let [width, height] = texture.resolution();
                (width as u32, height as u32)
            });
            let [left, top, wide, tall] = editor::outline(slot.placement, size);
            let at = |x: f32, y: f32| {
                frame.min + vec2(x * frame.width() / 1000.0, y * frame.height() / 1000.0)
            };
            let area = Rect::from_min_max(at(left, top), at(left + wide, top + tall));
            areas[usize::from(number)] = Some(area);
            let tint = if slot.placement.shown {
                Color32::WHITE
            } else {
                Color32::from_white_alpha(60)
            };
            match texture {
                Some(texture) => {
                    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    painter.image(texture.id(), area, whole, tint);
                }
                None => {
                    painter.rect_filled(area, 0.0, TEAL.gamma_multiply(0.3));
                }
            }
            if usize::from(number) == selected {
                painter.rect_stroke(area, 0.0, Stroke::new(1.0, AMBER), StrokeKind::Outside);
                let anchor = at(f32::from(slot.placement.x), f32::from(slot.placement.y));
                painter.circle(anchor, 5.0, AMBER, Stroke::new(2.0, theme::INK));
            }
        }
        let pointer = response.interact_pointer_pos();
        if response.drag_started() || response.clicked() {
            let under = ui.input(|input| input.pointer.press_origin()).or(pointer);
            if let Some(under) = under {
                // The one already selected wins where pictures overlap.
                let hit = std::iter::once(selected)
                    .chain((0..areas.len()).rev())
                    .find(|&number| areas[number].is_some_and(|area| area.contains(under)));
                if let Some(number) = hit {
                    self.pictures.selected = number;
                }
                if response.drag_started() {
                    let placement = self.pictures.slots[self.pictures.selected].placement;
                    self.pictures.grabbed = Some(((placement.x, placement.y), under));
                }
            }
        }
        if let (Some(((x, y), from)), Some(pointer)) = (self.pictures.grabbed, pointer) {
            let moved = pointer - from;
            let permille = |start: u16, distance: f32, length: f32| {
                (f32::from(start) + distance * 1000.0 / length)
                    .round()
                    .clamp(0.0, 1000.0) as u16
            };
            let slot = &mut self.pictures.slots[self.pictures.selected];
            slot.placement.x = permille(x, moved.x, frame.width());
            slot.placement.y = permille(y, moved.y, frame.height());
        }
        if response.drag_stopped() && self.pictures.grabbed.take().is_some() {
            let number = self.pictures.selected;
            if self.pictures.slots[number].stored.is_some() {
                self.apply(number);
            }
        }
    }

    /// True once a change is settled.
    fn arrangement(&mut self, ui: &mut egui::Ui, number: usize) -> bool {
        let mut settled = false;
        let language = self.language;
        let slot = &mut self.pictures.slots[number];
        let size = slot
            .picture
            .as_ref()
            .and_then(|picture| picture.texture.as_ref())
            .map_or((1, 1), |(_, texture)| {
                let [width, height] = texture.resolution();
                (width as u32, height as u32)
            });
        ui.horizontal(|ui| {
            ui.label(language.pick("Ponto de ancoragem", "Anchor point"));
            egui::Grid::new("anchor")
                .spacing([2.0, 2.0])
                .show(ui, |ui| {
                    for anchor in 0..9u8 {
                        let selected = slot.placement.anchor == anchor;
                        let (rect, response) =
                            ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                        let fill = if selected {
                            AMBER
                        } else {
                            theme::colors(ui).line
                        };
                        let radius = if response.hovered() { 7.0 } else { 5.0 };
                        ui.painter().circle_filled(rect.center(), radius, fill);
                        if response.clicked() {
                            slot.placement = editor::reanchor(slot.placement, anchor, size);
                            settled = true;
                        }
                        if anchor % 3 == 2 {
                            ui.end_row();
                        }
                    }
                });
            ui.add_space(20.0);
            let name = language.pick("Visível", "Visible");
            if widgets::switch(ui, &mut slot.placement.shown, name).changed() {
                settled = true;
            }
        });
        let fields = [
            (
                Icon::Width,
                "Largura",
                "Width",
                &mut slot.placement.width,
                5,
            ),
            (
                Icon::Horizontal,
                "Horizontal",
                "Horizontal",
                &mut slot.placement.x,
                0,
            ),
            (
                Icon::Vertical,
                "Vertical",
                "Vertical",
                &mut slot.placement.y,
                0,
            ),
        ];
        for (icon, portuguese, english, field, least) in fields {
            let name = format!("{} (%)", language.pick(portuguese, english));
            // Shown in percent; dragging the picture is finer than that.
            let mut value = (*field as i16 + 5) / 10;
            let steps = Steps { small: 1, big: 10 };
            let slid = widgets::slider(ui, icon, &name, &mut value, (least, 100), steps);
            if slid.changed {
                *field = value as u16 * 10;
            }
            settled |= slid.done;
        }
        settled
    }

    fn adjustments(&mut self, ui: &mut egui::Ui, number: usize) -> bool {
        let language = self.language;
        let Some(picture) = &mut self.pictures.slots[number].picture else {
            return false;
        };
        let edit = &mut picture.edit;
        let mut settled = false;
        ui.horizontal(|ui| {
            for (portuguese, english, turn) in [
                ("Girar -90", "Rotate -90", -90),
                ("Girar +90", "Rotate +90", 90),
            ] {
                if ui.button(language.pick(portuguese, english)).clicked() {
                    edit.rotation = (edit.rotation + turn + 180).rem_euclid(360) - 180;
                    settled = true;
                }
            }
        });
        let name = language.pick("Espelhar na horizontal", "Mirror horizontally");
        settled |= widgets::switch(ui, &mut edit.mirror, name).changed();
        let name = language.pick("Espelhar na vertical", "Mirror vertically");
        settled |= widgets::switch(ui, &mut edit.flip, name).changed();
        let mut row = |ui: &mut egui::Ui, icon, name: &str, value: &mut i16, range, big| {
            let steps = Steps { small: 1, big };
            settled |= widgets::slider(ui, icon, name, value, range, steps).done;
        };
        let name = language.pick("Rotação", "Rotation");
        row(
            ui,
            Icon::Rotation,
            name,
            &mut edit.rotation,
            (-180, 180),
            15,
        );
        let name = language.pick("Brilho", "Brightness");
        row(
            ui,
            Icon::Brightness,
            name,
            &mut edit.brightness,
            (-100, 100),
            25,
        );
        let name = language.pick("Contraste", "Contrast");
        row(
            ui,
            Icon::Contrast,
            name,
            &mut edit.contrast,
            (-100, 100),
            25,
        );
        let name = language.pick("Saturação", "Saturation");
        row(
            ui,
            Icon::Saturation,
            name,
            &mut edit.saturation,
            (-100, 100),
            25,
        );
        let name = language.pick("Matiz", "Hue");
        row(ui, Icon::Hue, name, &mut edit.hue, (-180, 180), 45);
        let name = language.pick("Nitidez", "Sharpness");
        row(ui, Icon::Sharpness, name, &mut edit.sharpness, (0, 100), 25);
        let name = language.pick("Temperatura", "Temperature");
        row(
            ui,
            Icon::Temperature,
            name,
            &mut edit.temperature,
            (-100, 100),
            25,
        );
        ui.label(language.pick("Cortar (%)", "Crop (%)"));
        let sides = [
            (Icon::Left, "Esquerda", "Left"),
            (Icon::Up, "Cima", "Top"),
            (Icon::Right, "Direita", "Right"),
            (Icon::Down, "Baixo", "Bottom"),
        ];
        for ((icon, portuguese, english), cut) in sides.into_iter().zip(&mut edit.crop) {
            let mut value = i16::from(*cut);
            row(
                ui,
                icon,
                language.pick(portuguese, english),
                &mut value,
                (0, 90),
                10,
            );
            *cut = value as u8;
        }
        if ui
            .button(language.pick("Desfazer edições", "Undo the edits"))
            .clicked()
        {
            *edit = Edit::default();
            settled = true;
        }
        settled
    }

    /// Sends what changed of a picture that is on the video.
    fn apply(&mut self, number: usize) {
        let slot = &self.pictures.slots[number];
        let resend = slot
            .picture
            .as_ref()
            .is_some_and(|picture| picture.sent != Some((picture.edit, slot.placement.width)));
        if resend {
            self.upload(number);
        } else {
            self.send(Request::Place(number as u8, slot.placement));
        }
    }

    fn upload(&mut self, number: usize) {
        let slot = &mut self.pictures.slots[number];
        let placement = slot.placement;
        let Some(picture) = &mut slot.picture else {
            return;
        };
        let edited = editor::apply(&picture.source, &picture.edit);
        let png = match editor::pack(&edited, placement.width) {
            Ok(png) => png,
            Err(error) => return self.warn(error.to_string()),
        };
        picture.sent = Some((picture.edit, placement.width));
        let kept = Kept {
            name: picture.name.clone(),
            edit: picture.edit,
            width: placement.width,
        };
        let saved = config::directory()
            .map(|directory| editor::keep(&directory, number as u8, &picture.original, &kept));
        // The thread only stops when the window closes.
        let _ = self.link.requests.send(Job::Picture {
            slot: number as u8,
            png,
            placement,
        });
        if let Some(Err(error)) = saved {
            self.warn(error.to_string());
        }
    }

    fn remove(&mut self, number: usize) {
        if self.pictures.slots[number].stored.is_some() {
            self.send(Request::RemovePicture(number as u8));
        }
        if let Some(directory) = config::directory() {
            editor::forget(&directory, number as u8);
        }
        self.pictures.slots[number] = Slot::default();
    }

    fn choose_file(&mut self, context: &egui::Context) {
        let (sender, chosen) = mpsc::channel();
        let context = context.clone();
        let kind = self.tr("Imagens", "Pictures").to_string();
        std::thread::spawn(move || {
            let file = rfd::FileDialog::new().add_filter(kind, &KINDS).pick_file();
            let _ = sender.send(file);
            context.request_repaint();
        });
        self.pictures.choosing = Some(chosen);
    }

    fn take_file(&mut self, context: &egui::Context) {
        let dropped = context.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .map(|file| file.path().to_path_buf())
                .next()
        });
        let chosen = self
            .pictures
            .choosing
            .as_ref()
            .and_then(|chosen| chosen.try_recv().ok());
        if chosen.is_some() {
            self.pictures.choosing = None;
        }
        let Some(path) = chosen.flatten().or(dropped) else {
            return;
        };
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let picture = std::fs::read(&path)
            .and_then(|original| Picture::read(original, name, Edit::default()));
        match picture {
            Ok(picture) => {
                let number = self.pictures.selected;
                let slot = &mut self.pictures.slots[number];
                if slot.stored.is_none() {
                    slot.placement = Placement::default();
                }
                slot.picture = Some(picture);
                slot.searched = true;
                if slot.stored.is_some() {
                    self.upload(number);
                }
            }
            Err(error) => self.warn(error.to_string()),
        }
    }
}
