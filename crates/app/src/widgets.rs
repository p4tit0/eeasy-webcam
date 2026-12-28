//! The pieces the pages are made of.

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, Ui,
};

use crate::theme::{self, AMBER, INK, TEAL};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Camera,
    Image,
    Text,
    Behaviour,
    Settings,
    Menu,
    Up,
    Down,
    Left,
    Right,
    Front,
    Pictures,
    Brightness,
    Contrast,
    Saturation,
    Hue,
    Sharpness,
    Temperature,
    Zoom,
    Step,
    Rotation,
    Width,
    Horizontal,
    Vertical,
}

/// Line drawings on a grid of 24, in the manner of the Lucide set.
pub fn icon(ui: &Ui, center: Pos2, size: f32, which: Icon, color: Color32) {
    let painter = ui.painter();
    let stroke = Stroke::new(size / 12.0, color);
    let at = |x: f32, y: f32| center + vec2(x - 12.0, y - 12.0) * (size / 24.0);
    let line = |points: &[(f32, f32)]| {
        let points = points.iter().map(|&(x, y)| at(x, y)).collect();
        painter.add(Shape::line(points, stroke));
    };
    let circle = |x: f32, y: f32, radius: f32| {
        painter.circle_stroke(at(x, y), radius * size / 24.0, stroke);
    };
    let frame = |x: f32, y: f32, right: f32, bottom: f32| {
        let rect = Rect::from_min_max(at(x, y), at(right, bottom));
        painter.rect_stroke(rect, size / 12.0, stroke, StrokeKind::Middle);
    };
    match which {
        Icon::Camera => {
            circle(12.0, 10.0, 7.0);
            circle(12.0, 10.0, 2.5);
            line(&[(12.0, 17.0), (12.0, 21.0)]);
            line(&[(7.0, 21.0), (17.0, 21.0)]);
        }
        Icon::Image => {
            frame(3.0, 3.0, 21.0, 21.0);
            circle(9.0, 9.0, 2.0);
            line(&[(21.0, 15.0), (16.0, 10.0), (5.0, 21.0)]);
        }
        Icon::Text => {
            line(&[(4.0, 7.0), (4.0, 4.0), (20.0, 4.0), (20.0, 7.0)]);
            line(&[(12.0, 4.0), (12.0, 20.0)]);
            line(&[(9.0, 20.0), (15.0, 20.0)]);
        }
        Icon::Behaviour => {
            frame(5.0, 8.0, 19.0, 20.0);
            line(&[(12.0, 8.0), (12.0, 4.0), (8.0, 4.0)]);
            line(&[(2.0, 14.0), (5.0, 14.0)]);
            line(&[(19.0, 14.0), (22.0, 14.0)]);
            line(&[(9.0, 13.0), (9.0, 15.0)]);
            line(&[(15.0, 13.0), (15.0, 15.0)]);
        }
        Icon::Settings => {
            for (y, knob) in [(6.0, 15.0), (12.0, 9.0), (18.0, 14.0)] {
                line(&[(3.0, y), (knob - 2.0, y)]);
                line(&[(knob + 2.0, y), (21.0, y)]);
                circle(knob, y, 2.0);
            }
        }
        Icon::Menu => {
            for y in [6.0, 12.0, 18.0] {
                line(&[(4.0, y), (20.0, y)]);
            }
        }
        Icon::Up => line(&[(6.0, 15.0), (12.0, 9.0), (18.0, 15.0)]),
        Icon::Down => line(&[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)]),
        Icon::Left => line(&[(15.0, 6.0), (9.0, 12.0), (15.0, 18.0)]),
        Icon::Right => line(&[(9.0, 6.0), (15.0, 12.0), (9.0, 18.0)]),
        Icon::Front => {
            circle(12.0, 12.0, 7.0);
            circle(12.0, 12.0, 1.5);
        }
        Icon::Pictures => {
            line(&[
                (12.0, 3.0),
                (22.0, 8.0),
                (12.0, 13.0),
                (2.0, 8.0),
                (12.0, 3.0),
            ]);
            line(&[(2.0, 12.0), (12.0, 17.0), (22.0, 12.0)]);
            line(&[(2.0, 16.0), (12.0, 21.0), (22.0, 16.0)]);
        }
        Icon::Brightness => {
            circle(12.0, 12.0, 4.0);
            for step in 0..8 {
                let (sin, cos) = (step as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                line(&[
                    (12.0 + 7.5 * cos, 12.0 + 7.5 * sin),
                    (12.0 + 10.0 * cos, 12.0 + 10.0 * sin),
                ]);
            }
        }
        Icon::Contrast => {
            circle(12.0, 12.0, 9.0);
            let half = (0..=16)
                .map(|step| {
                    let angle = (step as f32 / 16.0 - 0.5) * std::f32::consts::PI;
                    at(12.0 + 9.0 * angle.cos(), 12.0 + 9.0 * angle.sin())
                })
                .collect();
            painter.add(Shape::convex_polygon(half, color, Stroke::NONE));
        }
        Icon::Saturation => {
            line(&[(12.0, 3.0), (17.5, 10.0)]);
            line(&[(12.0, 3.0), (6.5, 10.0)]);
            let bowl: Vec<(f32, f32)> = (0..=16)
                .map(|step| {
                    let angle = (-0.22 + step as f32 / 16.0 * 1.44) * std::f32::consts::PI;
                    (12.0 + 7.0 * angle.cos(), 14.0 + 7.0 * angle.sin())
                })
                .collect();
            line(&bowl);
        }
        Icon::Hue => {
            circle(12.0, 12.0, 9.0);
            for (x, y) in [(12.0, 7.5), (8.0, 10.5), (16.0, 10.5), (9.5, 15.5)] {
                painter.circle_filled(at(x, y), size / 16.0, color);
            }
        }
        Icon::Sharpness => {
            for (x, y) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
                let corner = |a: f32, b: f32| (12.0 + x * a, 12.0 + y * b);
                line(&[corner(9.0, 4.0), corner(9.0, 9.0), corner(4.0, 9.0)]);
            }
            circle(12.0, 12.0, 2.5);
        }
        Icon::Temperature => {
            line(&[(10.0, 14.0), (10.0, 4.0), (14.0, 4.0), (14.0, 14.0)]);
            circle(12.0, 17.0, 4.0);
            line(&[(12.0, 9.0), (12.0, 17.0)]);
        }
        Icon::Zoom => {
            circle(10.5, 10.5, 7.0);
            line(&[(15.5, 15.5), (21.0, 21.0)]);
            line(&[(7.5, 10.5), (13.5, 10.5)]);
            line(&[(10.5, 7.5), (10.5, 13.5)]);
        }
        Icon::Step => {
            line(&[(3.0, 12.0), (21.0, 12.0)]);
            line(&[(12.0, 3.0), (12.0, 21.0)]);
            line(&[(9.5, 5.5), (12.0, 3.0), (14.5, 5.5)]);
            line(&[(9.5, 18.5), (12.0, 21.0), (14.5, 18.5)]);
            line(&[(5.5, 9.5), (3.0, 12.0), (5.5, 14.5)]);
            line(&[(18.5, 9.5), (21.0, 12.0), (18.5, 14.5)]);
        }
        Icon::Rotation => {
            let arc: Vec<(f32, f32)> = (0..=20)
                .map(|step| {
                    let angle = step as f32 / 20.0 * 1.6 * std::f32::consts::PI;
                    (12.0 + 8.0 * angle.cos(), 12.0 + 8.0 * angle.sin())
                })
                .collect();
            line(&arc);
            line(&[(17.0, 4.0), (15.0, 8.0), (19.5, 9.0)]);
        }
        Icon::Width => {
            line(&[(3.0, 6.0), (3.0, 18.0)]);
            line(&[(21.0, 6.0), (21.0, 18.0)]);
            line(&[(7.0, 12.0), (17.0, 12.0)]);
            line(&[(10.0, 9.0), (7.0, 12.0), (10.0, 15.0)]);
            line(&[(14.0, 9.0), (17.0, 12.0), (14.0, 15.0)]);
        }
        Icon::Horizontal => {
            line(&[(3.0, 12.0), (21.0, 12.0)]);
            line(&[(17.0, 8.0), (21.0, 12.0), (17.0, 16.0)]);
            line(&[(7.0, 8.0), (3.0, 12.0), (7.0, 16.0)]);
        }
        Icon::Vertical => {
            line(&[(12.0, 3.0), (12.0, 21.0)]);
            line(&[(8.0, 7.0), (12.0, 3.0), (16.0, 7.0)]);
            line(&[(8.0, 17.0), (12.0, 21.0), (16.0, 17.0)]);
        }
    }
}

/// An entry of the side menu.
pub fn nav(ui: &mut Ui, which: Icon, name: &str, selected: bool, wide: bool) -> Response {
    let colors = theme::colors(ui);
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, 44.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, name));
    if selected || response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, 0.0, colors.panel);
    }
    let color = if selected { AMBER } else { colors.muted };
    let shown = ui.ctx().animate_bool_with_time(response.id, selected, 0.2);
    if shown > 0.0 {
        let edge = Rect::from_center_size(
            pos2(rect.left() + 1.5, rect.center().y),
            vec2(3.0, rect.height() * shown),
        );
        ui.painter().rect_filled(edge, 0.0, AMBER);
    }
    icon(
        ui,
        pos2(rect.left() + 29.0, rect.center().y),
        20.0,
        which,
        color,
    );
    if wide {
        ui.painter().text(
            pos2(rect.left() + 52.0, rect.center().y),
            Align2::LEFT_CENTER,
            name,
            FontId::new(15.0, theme::strong()),
            color,
        );
        response
    } else {
        response.on_hover_text(name)
    }
}

/// A titled box; all cards of a page have the same width.
pub fn card<R>(ui: &mut Ui, title: &str, content: impl FnOnce(&mut Ui) -> R) -> R {
    let colors = theme::colors(ui);
    egui::Frame::new()
        .fill(colors.panel)
        .stroke(Stroke::new(1.0, colors.line))
        .corner_radius(3.0)
        .inner_margin(20.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !title.is_empty() {
                ui.heading(title);
            }
            content(ui)
        })
        .inner
}

/// An on and off switch with its name after it.
pub fn switch(ui: &mut Ui, on: &mut bool, name: &str) -> Response {
    let colors = theme::colors(ui);
    ui.horizontal(|ui| {
        let (rect, mut response) = ui.allocate_exact_size(vec2(32.0, 18.0), Sense::click());
        if response.clicked() {
            *on = !*on;
            response.mark_changed();
        }
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *on, name));
        let turned = ui.ctx().animate_bool_with_time(response.id, *on, 0.15);
        let fill = colors.line.lerp_to_gamma(AMBER, turned);
        ui.painter().rect_filled(rect, 9.0, fill);
        if response.has_focus() || response.hovered() {
            let edge = Stroke::new(1.0, theme::AMBER_HOVER);
            ui.painter()
                .rect_stroke(rect, 9.0, edge, StrokeKind::Outside);
        }
        let x = egui::lerp(rect.left() + 9.0..=rect.right() - 9.0, turned);
        ui.painter()
            .circle_filled(pos2(x, rect.center().y), 6.0, INK);
        ui.label(name);
        response
    })
    .inner
}

/// A square button that shows only an icon.
pub fn icon_button(ui: &mut Ui, which: Icon, name: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(40.0, 36.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let visuals = ui.style().interact(&response);
    ui.painter().rect(
        rect,
        3.0,
        visuals.weak_bg_fill,
        visuals.bg_stroke,
        StrokeKind::Inside,
    );
    let color = theme::colors(ui).text;
    icon(ui, rect.center(), 18.0, which, color);
    response.on_hover_text(name)
}

/// A stick like the ones of game controllers. Returns where it is, each axis from
/// -1 to 1 with up positive; it goes back to the middle when let go.
pub fn stick(ui: &mut Ui, shown: (f32, f32)) -> (f32, f32) {
    let colors = theme::colors(ui);
    let (rect, response) = ui.allocate_exact_size(vec2(170.0, 170.0), Sense::drag());
    let center = rect.center();
    let reach = 55.0;
    let held = response
        .is_pointer_button_down_on()
        .then(|| response.interact_pointer_pos())
        .flatten();
    let mut offset = match held {
        Some(pointer) => (pointer - center) / reach,
        // The arrow keys move it too, and it glides back when let go.
        None => vec2(
            ui.ctx()
                .animate_value_with_time(response.id.with("x"), shown.0, 0.12),
            -ui.ctx()
                .animate_value_with_time(response.id.with("y"), shown.1, 0.12),
        ),
    };
    if offset.length() > 1.0 {
        offset = offset.normalized();
    }
    if held.is_some() {
        ui.ctx()
            .animate_value_with_time(response.id.with("x"), offset.x, 0.0);
        ui.ctx()
            .animate_value_with_time(response.id.with("y"), -offset.y, 0.0);
    }
    let painter = ui.painter();
    painter.circle(
        center,
        83.0,
        colors.background,
        Stroke::new(1.0, colors.line),
    );
    painter.circle_stroke(center, reach, Stroke::new(1.0, colors.line));
    let knob = center + offset * reach;
    let active = offset != egui::Vec2::ZERO;
    let fill = if active { AMBER } else { colors.muted };
    painter.circle(knob, 28.0, fill, Stroke::new(3.0, colors.panel));
    painter.circle_stroke(knob, 16.0, Stroke::new(2.0, colors.panel));
    if held.is_some() {
        (offset.x, -offset.y)
    } else {
        (0.0, 0.0)
    }
}

#[derive(Clone, Copy, Default)]
pub struct Slid {
    pub changed: bool,
    /// The value is settled: a button was pressed or the knob let go.
    pub done: bool,
}

/// How far the buttons of a slider move the value.
pub struct Steps {
    pub small: i16,
    pub big: i16,
}

/// The name with its icon, buttons around the value, and the track below.
pub fn slider(
    ui: &mut Ui,
    which: Icon,
    name: &str,
    value: &mut i16,
    (min, max): (i16, i16),
    steps: Steps,
) -> Slid {
    let colors = theme::colors(ui);
    let mut slid = Slid::default();
    let mut wanted = *value;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 6.0);
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(24.0, 30.0), Sense::hover());
            icon(ui, rect.center(), 20.0, which, TEAL);
            ui.label(name);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (small, big) = (steps.small, steps.big);
                let mut jumps = 0;
                for (label, jump, strong) in [
                    (format!("+{big}"), big, true),
                    ("+".to_string(), small, false),
                    (String::new(), 0, false),
                    ("-".to_string(), -small, false),
                    (format!("-{big}"), -big, true),
                ] {
                    if label.is_empty() {
                        value_box(ui, *value);
                        continue;
                    }
                    let mut button = egui::Button::new(label).min_size(vec2(34.0, 30.0));
                    if strong {
                        button = button
                            .fill(TEAL.gamma_multiply(0.2))
                            .stroke(Stroke::new(1.0, TEAL.gamma_multiply(0.7)));
                    }
                    if ui.add(button).clicked() {
                        jumps += jump;
                    }
                }
                if jumps != 0 {
                    wanted = value.saturating_add(jumps).clamp(min, max);
                    slid.done = true;
                }
            });
        });
        let width = ui.available_width();
        let (rect, response) = ui.allocate_exact_size(vec2(width, 20.0), Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::slider(true, f64::from(*value), name));
        let rail = Rect::from_center_size(rect.center(), vec2(width, 6.0));
        let left = rail.left() + 5.0;
        let span = (rail.width() - 10.0).max(1.0);
        if let Some(pointer) = response
            .interact_pointer_pos()
            .filter(|_| response.is_pointer_button_down_on() || response.clicked())
        {
            let at = ((pointer.x - left) / span).clamp(0.0, 1.0);
            wanted = (f32::from(min) + at * f32::from(max - min)).round() as i16;
        }
        slid.done |= response.drag_stopped() || response.clicked();
        let at = f32::from(wanted - min) / f32::from((max - min).max(1));
        let time = if response.dragged() { 0.0 } else { 0.15 };
        let at = ui.ctx().animate_value_with_time(response.id, at, time);
        let x = left + at * span;
        let painter = ui.painter();
        painter.rect_filled(rail, 3.0, colors.line);
        let filled = Rect::from_min_max(rail.min, pos2(x, rail.bottom()));
        painter.rect_filled(filled, 3.0, TEAL);
        let knob = Rect::from_center_size(pos2(x, rail.center().y), vec2(10.0, 20.0));
        let fill = if response.hovered() || response.dragged() {
            AMBER
        } else {
            colors.text
        };
        painter.rect_filled(knob, 3.0, fill);
    });
    slid.changed = wanted != *value;
    *value = wanted;
    slid
}

fn value_box(ui: &mut Ui, value: i16) {
    let colors = theme::colors(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(54.0, 30.0), Sense::hover());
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
        value,
        FontId::new(15.0, theme::strong()),
        colors.text,
    );
}
