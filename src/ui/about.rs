//! The About window.

use egui::Context;

use crate::app::DesignerApp;

pub fn show(app: &mut DesignerApp, ctx: &Context) {
    if !app.show_about {
        return;
    }
    let mut open = app.show_about;
    egui::Window::new("About Fola XML Designer")
        .open(&mut open)
        .default_size([520.0, 420.0])
        .frame(egui::Frame::window(&ctx.global_style()).inner_margin(egui::Margin::same(24)).corner_radius(16))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.heading(egui::RichText::new("Fola XML Designer").size(28.0).strong().color(app.theme.accent));
            ui.label(
                egui::RichText::new(
                    "A Material 3 Expressive UI design tool for building, animating, and exporting XML-driven interfaces."
                )
                .color(app.theme.text)
                .size(14.0),
            );
            ui.label(
                egui::RichText::new(
                    "Projects are saved as .fxd files. You can import existing XML screens and export artboard-relative XML for FolaMC workflows."
                )
                .weak(),
            );
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(4.0);
            ui.collapsing("Keyboard shortcuts", |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for (k, v) in [
                    ("V / M", "Move tool"),
                    ("H", "Hand tool (hold Space to pan)"),
                    ("R / O / T / L", "Rect / Ellipse / Text / Line tool"),
                    ("Ctrl+Z, Ctrl+Shift+Z", "Undo / Redo"),
                    ("Ctrl+C / Ctrl+V / Ctrl+D", "Copy / Paste / Duplicate"),
                    ("Ctrl+G / Ctrl+Shift+G", "Group / Ungroup"),
                    ("Ctrl+Shift+K", "Create component from group"),
                    ("Ctrl+S / Ctrl+Shift+S", "Save / Save As (.fxd)"),
                    ("Ctrl+O / Ctrl+N", "Open .fxd / New"),
                    ("Ctrl+I / Ctrl+Shift+E", "Import XML / Export as XML"),
                    ("Ctrl+E", "Examine XML popup"),
                    ("F", "Zoom to fit"),
                    ("Ctrl + scroll", "Zoom toward the cursor; plain scroll pans"),
                    ("Arrows / Shift+Arrows", "Nudge 1px / 10px"),
                    ("Enter", "Play animations"),
                    ("Del / Esc", "Delete / deselect"),
                ] {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(k).strong().monospace().color(app.theme.text));
                        ui.label(egui::RichText::new(v).color(app.theme.faint_text));
                    });
                }
            });
            ui.collapsing("The .fxd format", |ui| {
                ui.label(
                    egui::RichText::new(
                        "Root <FXD> with <Design>, <Motion>, <Components>, <Elements> and <Animate> entries. Colors are M3 roles (tonal=\"PRIMARY\"), text uses type roles (role=\"DisplayLarge\"), and animations use from:to spans along FolaMC expressive motion tokens."
                    )
                    .weak()
                    .small(),
                );
            });
            ui.add_space(4.0);
            ui.separator();
            ui.label(
                egui::RichText::new(
                    "Design language: Material 3 Expressive. Bold font: Liberation Sans (SIL OFL)."
                )
                .weak()
                .small(),
            );
        });
    app.show_about = open;
}
