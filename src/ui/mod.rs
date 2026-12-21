//! Editor panels: menubar, left (layers + components), right (inspector),
//! timeline, plus the XML examiner and about windows.

pub mod about;
pub mod left;
pub mod menubar;
pub mod right;
pub mod timeline;
pub mod xmlview;

use crate::xml::Diagnostic;

/// Human-readable diagnostics list for the examiner window.
pub fn format_diagnostics(diag: &[Diagnostic]) -> String {
    if diag.is_empty() {
        return "No problems found - the document parses cleanly.".to_string();
    }
    diag.iter()
        .map(|d| format!("line {:>4}: {}", d.line, d.message))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Modal-style popup reporting file errors (open / import / export).
pub fn error_popup(app: &mut crate::app::DesignerApp, ctx: &egui::Context) {
    let Some(message) = app.error_message.clone() else {
        return;
    };
    let mut open = true;
    egui::Window::new("Fola XML Designer")
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_size([460.0, 240.0])
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .frame(egui::Frame::window(&ctx.global_style()).inner_margin(egui::Margin::same(20)).corner_radius(16))
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("\u{26a0}")
                        .strong()
                        .color(egui::Color32::from_rgb(0xff, 0xb7, 0x4d))
                        .size(20.0),
                );
                ui.label(egui::RichText::new("Something went wrong").strong());
            });
            ui.add_space(6.0);
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("error_scroll")
                .max_height(300.0)
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(&message).monospace().small());
                });
            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Close").clicked() {
                    app.error_message = None;
                }
            });
        });
    if !open {
        app.error_message = None;
    }
}
