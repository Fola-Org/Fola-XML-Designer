//! The About window.

use egui::Context;

use crate::app::DesignerApp;

pub fn show(app: &mut DesignerApp, ctx: &Context) {
    if !app.show_about {
        return;
    }
    let mut open = app.show_about;
    egui::Window::new("About")
        .open(&mut open)
        .default_size([420.0, 340.0])
        .show(ctx, |ui| {
            ui.heading("Fola XML Designer");
            ui.label(
                egui::RichText::new(
                    "A Material 3 Expressive UI design program: design in XML, animate in XML, \
                     edit on a Figma-style canvas. Projects are .fxd files; import/export \
                     designs as plain .xml files.",
                )
                .weak(),
            );
            ui.add_space(8.0);
            ui.collapsing("Keyboard shortcuts", |ui| {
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
                        ui.label(egui::RichText::new(k).strong().monospace());
                        ui.label(v);
                    });
                }
            });
            ui.collapsing("The .fxd format", |ui| {
                ui.label(
                    egui::RichText::new(
                        "Root <FXD> with <Design>, <Motion>, <Components>, <Elements> and \
                         <Animate> entries. Colors are M3 roles (tonal=\"PRIMARY\"), text uses \
                         type roles (role=\"DisplayLarge\"), animations use from:to spans along \
                         FolaMC's expressive motion tokens. See docs/XML_SPEC.md.",
                    )
                    .weak()
                    .small(),
                );
            });
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(
                    "Design language: Material 3 Expressive, tokens matched to FolaMC's \
                     gpui-kit-material scheme data (MIT, (c) 2025 floor) resolved from Google \
                     Material 3. Bold font: Liberation Sans (SIL OFL).",
                )
                .weak()
                .small(),
            );
        });
    app.show_about = open;
}
