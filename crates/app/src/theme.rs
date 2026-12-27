//! Colours and fonts, after Crow's Modpack Manager.

use std::sync::Arc;

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Theme};

pub const AMBER: Color32 = Color32::from_rgb(0xff, 0xb1, 0x00);
pub const AMBER_HOVER: Color32 = Color32::from_rgb(0xff, 0xd0, 0x64);
pub const TEAL: Color32 = Color32::from_rgb(0x4b, 0xa2, 0xb7);
pub const GREEN: Color32 = Color32::from_rgb(0x99, 0xcd, 0x61);
pub const RED: Color32 = Color32::from_rgb(0xdf, 0x62, 0x77);
pub const INK: Color32 = Color32::from_rgb(0x14, 0x14, 0x14);

pub struct Colors {
    pub background: Color32,
    pub bar: Color32,
    pub panel: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
}

const fn gray(value: u8) -> Color32 {
    Color32::from_rgb(value, value, value)
}

const DARK: Colors = Colors {
    background: gray(0x1b),
    bar: gray(0x14),
    panel: gray(0x23),
    line: gray(0x3a),
    text: Color32::from_rgb(0xec, 0xec, 0xeb),
    muted: Color32::from_rgb(0xa8, 0xa5, 0xa5),
};

const LIGHT: Colors = Colors {
    background: Color32::from_rgb(0xec, 0xec, 0xeb),
    bar: Color32::WHITE,
    panel: Color32::WHITE,
    line: Color32::from_rgb(0xd6, 0xd2, 0xd2),
    text: gray(0x23),
    muted: gray(0x50),
};

pub fn colors(ui: &egui::Ui) -> &'static Colors {
    if ui.visuals().dark_mode {
        &DARK
    } else {
        &LIGHT
    }
}

pub fn title() -> FontFamily {
    FontFamily::Name("title".into())
}

pub fn strong() -> FontFamily {
    FontFamily::Name("strong".into())
}

fn fonts(context: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let files: [(&str, &[u8]); 3] = [
        ("regular", include_bytes!("../fonts/Barlow-Regular.ttf")),
        ("strong", include_bytes!("../fonts/Barlow-SemiBold.ttf")),
        (
            "title",
            include_bytes!("../fonts/BarlowCondensed-ExtraBold.ttf"),
        ),
    ];
    for (name, data) in files {
        fonts.font_data.insert(
            name.to_string(),
            Arc::new(egui::FontData::from_static(data)),
        );
    }
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for name in ["strong", "title"] {
        let mut family = vec![name.to_string()];
        family.extend(fallback.iter().cloned());
        fonts.families.insert(FontFamily::Name(name.into()), family);
    }
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "regular".to_string());
    context.set_fonts(fonts);
}

/// Follows the light or dark preference of the system.
pub fn apply(context: &egui::Context) {
    fonts(context);
    context.set_theme(egui::ThemePreference::System);
    for (theme, colors) in [(Theme::Dark, &DARK), (Theme::Light, &LIGHT)] {
        context.style_mut_of(theme, |style| {
            style.text_styles = [
                (TextStyle::Small, 13.0),
                (TextStyle::Body, 15.0),
                (TextStyle::Button, 15.0),
                (TextStyle::Monospace, 14.0),
                (TextStyle::Heading, 21.0),
            ]
            .into_iter()
            .map(|(text, size)| {
                let family = match text {
                    TextStyle::Heading => title(),
                    TextStyle::Monospace => FontFamily::Monospace,
                    _ => FontFamily::Proportional,
                };
                (text, FontId::new(size, family))
            })
            .collect();
            style.spacing.item_spacing = egui::vec2(10.0, 10.0);
            style.spacing.button_padding = egui::vec2(14.0, 7.0);
            style.spacing.interact_size.y = 26.0;
            style.spacing.slider_width = 240.0;
            style.spacing.scroll = egui::style::ScrollStyle::solid();
            let visuals = &mut style.visuals;
            visuals.override_text_color = Some(colors.text);
            visuals.panel_fill = colors.background;
            visuals.window_fill = colors.panel;
            visuals.extreme_bg_color = colors.background;
            visuals.selection.bg_fill = TEAL;
            visuals.selection.stroke = Stroke::new(1.0, INK);
            visuals.slider_trailing_fill = true;
            let round = CornerRadius::same(3);
            let widgets = &mut visuals.widgets;
            for (state, fill, edge) in [
                (&mut widgets.noninteractive, colors.panel, colors.line),
                (&mut widgets.inactive, colors.background, colors.line),
                (&mut widgets.hovered, colors.line, AMBER_HOVER),
                (&mut widgets.active, colors.line, AMBER),
                (&mut widgets.open, colors.line, colors.line),
            ] {
                state.weak_bg_fill = fill;
                state.bg_fill = fill;
                state.bg_stroke = Stroke::new(1.0, edge);
                state.corner_radius = round;
            }
            // The rail and the knob of sliders need to stand out from the card.
            widgets.inactive.bg_fill = colors.line;
        });
    }
}
