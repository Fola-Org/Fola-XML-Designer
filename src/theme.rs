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
        // M3 dark surface containers, slightly cooled for a tool shell
        Theme {
            canvas_bg: Color32::from_rgb(0x1b, 0x1a, 0x1f),
            panel_bg: Color32::from_rgb(0x21, 0x1f, 0x26),
            panel_stroke: Color32::from_rgb(0x38, 0x35, 0x3d),
            accent: Color32::from_rgb(0xd0, 0xbc, 0xff), // M3 dark primary
            text: Color32::from_rgb(0xe6, 0xe0, 0xe9),
            faint_text: Color32::from_rgb(0x9e, 0x96, 0xa8),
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
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(0x2b, 0x29, 0x30);
        visuals.widgets.inactive.fg_stroke.color = self.text;
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x36, 0x34, 0x3b);
        visuals.widgets.active.bg_fill = Color32::from_rgb(0x49, 0x45, 0x4f);
        visuals.widgets.open.bg_fill = Color32::from_rgb(0x3a, 0x37, 0x41);
        visuals.widgets.noninteractive.bg_fill = self.panel_bg;
        visuals.widgets.noninteractive.fg_stroke.color = self.faint_text;
        visuals.selection.stroke.color = self.accent;
        visuals.hyperlink_color = self.accent;
        ctx.set_visuals(visuals);
    }
}
