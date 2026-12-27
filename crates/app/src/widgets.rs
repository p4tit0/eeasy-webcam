//! The pieces the pages are made of.

use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontId, Pos2, Rect, Response, Sense, Shape, Stroke,
    StrokeKind, Ui,
};

use crate::theme::{self, AMBER, INK};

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
    if selected {
        let edge = Rect::from_min_size(rect.min, vec2(3.0, rect.height()));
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
        let fill = if *on { AMBER } else { colors.line };
        ui.painter().rect_filled(rect, 9.0, fill);
        if response.has_focus() || response.hovered() {
            let edge = Stroke::new(1.0, theme::AMBER_HOVER);
            ui.painter()
                .rect_stroke(rect, 9.0, edge, StrokeKind::Outside);
        }
        let x = if *on {
            rect.right() - 9.0
        } else {
            rect.left() + 9.0
        };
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
        // The arrow keys move it too.
        None => vec2(shown.0, -shown.1),
    };
    if offset.length() > 1.0 {
        offset = offset.normalized();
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
