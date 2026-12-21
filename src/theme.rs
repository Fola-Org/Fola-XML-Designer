//! App chrome theme - a dark design-tool shell tinted by the selected
//! Material 3 scheme, so the editor follows the document's look.

use egui::{Color32, Context};

/// Editor chrome colors.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub canvas_bg: Color32,
    pub panel_bg: Color32,
    pub panel_stroke: Color32,
    pub accent: Color32,
    pub text: Color32,
    pub faint_text: Color32,
}

impl Theme {
    pub fn dark() -> Theme {
        // Material 3 Expressive dark purple tonal surfaces
        Theme {
            canvas_bg: Color32::from_rgb(0x14, 0x12, 0x18), // base
            panel_bg: Color32::from_rgb(0x1d, 0x1b, 0x20),  // panels
            panel_stroke: Color32::from_rgb(0x3a, 0x36, 0x42),
            accent: Color32::from_rgb(0xd0, 0xbc, 0xff), // primary accent
            text: Color32::from_rgb(0xe6, 0xe0, 0xe9),
            faint_text: Color32::from_rgb(0xa8, 0xa1, 0xb2),
        }
    }

    /// Apply as the egui style.
    pub fn apply(&self, ctx: &Context) {
        let mut visuals = ctx
            .style_of(egui::Theme::Dark)
            .visuals
            .clone();
        visuals.dark_mode = true;
        visuals.panel_fill = self.panel_bg;
        visuals.window_fill = self.panel_bg;
        visuals.extreme_bg_color = self.canvas_bg;
        visuals.faint_bg_color = self.panel_bg;
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(0x2b, 0x29, 0x30); // cards
        visuals.widgets.inactive.fg_stroke.color = self.text;
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x36, 0x33, 0x3c);
        visuals.widgets.active.bg_fill = Color32::from_rgb(0x4a, 0x44, 0x55);
        visuals.widgets.open.bg_fill = Color32::from_rgb(0x33, 0x2f, 0x39);
        visuals.widgets.noninteractive.bg_fill = self.panel_bg;
        visuals.widgets.noninteractive.fg_stroke.color = self.faint_text;
        visuals.selection.bg_fill = Color32::from_rgb(0x4f, 0x37, 0x86);
        visuals.selection.stroke.color = self.accent;
        visuals.hyperlink_color = self.accent;
        ctx.set_visuals(visuals);
    }
}
