//! How the window looks: sizes, the two colour schemes, and the small signs that are
//! drawn and not taken from a font. The window follows the system's light or dark theme.

use std::sync::{Arc, OnceLock};

use egui::epaint::text::{FallbackRequest, FontProvider};
use egui::{Color32, Sense, Stroke, Ui};
use egui_system_font_provider::SystemFontProvider;
use kojast::Kind;

/// The height of a row of the list.
pub const ROW: f32 = 22.0;

/// The size of ordinary text.
pub const TEXT: f32 = 13.5;

/// What a colour says.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// As it should be.
    Good,
    /// Something to know.
    Warn,
    /// Something is wrong.
    Bad,
    /// Nothing in particular.
    Quiet,
}

/// The colour of a tone, in the scheme that `ui` is drawn in.
pub fn tone(ui: &Ui, tone: Tone) -> Color32 {
    match (tone, ui.visuals().dark_mode) {
        (Tone::Good, false) => Color32::from_rgb(21, 128, 61),
        (Tone::Good, true) => Color32::from_rgb(74, 222, 128),
        (Tone::Warn, false) => Color32::from_rgb(180, 83, 9),
        (Tone::Warn, true) => Color32::from_rgb(251, 191, 36),
        (Tone::Bad, false) => Color32::from_rgb(185, 28, 28),
        (Tone::Bad, true) => Color32::from_rgb(248, 113, 113),
        (Tone::Quiet, _) => ui.visuals().weak_text_color(),
    }
}

/// What lies behind the part of a name that the search matched.
pub fn mark(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(92, 74, 0)
    } else {
        Color32::from_rgb(253, 230, 138)
    }
}

/// Sets the fonts, the sizes and both colour schemes, once.
pub fn set(ctx: &egui::Context) {
    // A name in a script that the built-in fonts lack is drawn with a font of the system.
    // Its fonts are listed when the first such name is shown: that takes a moment once,
    // and memory from then on, which a window that never shows one does not pay.
    let system: OnceLock<SystemFontProvider> = OnceLock::new();
    ctx.add_font_provider(Arc::new(move |request: &FallbackRequest<'_>| {
        system
            .get_or_init(SystemFontProvider::new)
            .font_for(request)
    }));
    ctx.all_styles_mut(|style| {
        style.interaction.selectable_labels = false;
        // A cursor that blinks draws two frames a second for as long as the window is
        // in front; this one stands still, and an idle window draws nothing.
        style.visuals.text_cursor.blink = false;
        style.spacing.item_spacing = egui::vec2(8.0, 4.0);
        style.spacing.button_padding = egui::vec2(9.0, 4.0);
        for (text_style, font) in &mut style.text_styles {
            font.size = match text_style {
                egui::TextStyle::Small => 11.5,
                egui::TextStyle::Heading => 16.0,
                _ => TEXT,
            };
        }
    });
    ctx.style_mut_of(egui::Theme::Light, |style| {
        let visuals = &mut style.visuals;
        visuals.panel_fill = Color32::WHITE;
        visuals.faint_bg_color = Color32::from_rgb(245, 246, 248);
        visuals.extreme_bg_color = Color32::WHITE;
        visuals.selection.bg_fill = Color32::from_rgb(219, 234, 254);
        visuals.selection.stroke = Stroke::new(1.0, Color32::from_rgb(17, 24, 39));
        visuals.hyperlink_color = Color32::from_rgb(37, 99, 235);
    });
    ctx.style_mut_of(egui::Theme::Dark, |style| {
        let visuals = &mut style.visuals;
        visuals.panel_fill = Color32::from_rgb(22, 24, 28);
        visuals.faint_bg_color = Color32::from_rgb(29, 32, 37);
        visuals.extreme_bg_color = Color32::from_rgb(15, 17, 20);
        visuals.selection.bg_fill = Color32::from_rgb(30, 58, 110);
        visuals.selection.stroke = Stroke::new(1.0, Color32::from_rgb(243, 244, 246));
        visuals.hyperlink_color = Color32::from_rgb(122, 162, 247);
    });
}

/// A small sign of what an entry is.
pub fn icon(ui: &mut Ui, kind: Kind) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), Sense::hover());
    let painter = ui.painter();
    let quiet = ui.visuals().weak_text_color();
    let at = |x: f32, y: f32| egui::pos2(rect.left() + x, rect.top() + y);
    match kind {
        Kind::Folder => {
            let fill = if ui.visuals().dark_mode {
                Color32::from_rgb(226, 177, 78)
            } else {
                Color32::from_rgb(217, 158, 38)
            };
            let tab = egui::Rect::from_min_max(at(1.5, 3.0), at(7.0, 6.0));
            let body = egui::Rect::from_min_max(at(1.5, 4.5), at(14.5, 13.0));
            painter.rect_filled(tab, 1.0, fill);
            painter.rect_filled(body, 1.5, fill);
        }
        Kind::File => {
            let page = egui::Rect::from_min_max(at(3.5, 1.5), at(12.5, 14.5));
            let line = Stroke::new(1.0, quiet);
            painter.rect_stroke(page, 1.5, line, egui::StrokeKind::Inside);
            for y in [5.5, 8.0, 10.5] {
                let faint = Stroke::new(1.0, quiet.gamma_multiply(0.55));
                painter.line_segment([at(5.5, y), at(10.5, y)], faint);
            }
        }
        Kind::Link => {
            let line = Stroke::new(1.5, ui.visuals().hyperlink_color);
            painter.line_segment([at(4.5, 11.5), at(11.5, 4.5)], line);
            painter.line_segment([at(6.5, 4.5), at(11.5, 4.5)], line);
            painter.line_segment([at(11.5, 4.5), at(11.5, 9.5)], line);
        }
        // Also a kind that a later engine may name.
        _ => {
            painter.circle_filled(rect.center(), 2.5, quiet);
        }
    }
}

/// The small triangle beside the title of the column the rows are ordered by.
pub fn arrow(ui: &mut Ui, points_down: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
    let (tip, base) = if points_down {
        (rect.bottom() - 1.5, rect.top() + 2.5)
    } else {
        (rect.top() + 1.5, rect.bottom() - 2.5)
    };
    let points = vec![
        egui::pos2(rect.center().x, tip),
        egui::pos2(rect.right(), base),
        egui::pos2(rect.left(), base),
    ];
    let fill = ui.visuals().hyperlink_color;
    ui.painter()
        .add(egui::Shape::convex_polygon(points, fill, Stroke::NONE));
}

/// A filled circle in the colour of a tone, as wide as a letter.
pub fn dot(ui: &mut Ui, of: Tone) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.0, tone(ui, of));
}
