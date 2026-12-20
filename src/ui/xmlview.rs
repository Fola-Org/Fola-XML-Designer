//! The XML examiner: a live, editable XML view of the whole document with a
//! validator that reports problems (with line numbers) - open any XML file
//! here to examine it.

use egui::Context;

use crate::app::DesignerApp;

pub fn show(app: &mut DesignerApp, ctx: &Context) {
    if !app.show_xml {
        return;
    }
    let mut open = app.show_xml;
    egui::Window::new("XML Examiner")
        .open(&mut open)
        .default_size([640.0, 520.0])
        .min_size([420.0, 300.0])
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Reload from design").clicked() {
                    app.xml_text = crate::xml::save_fxd(&app.design);
                    app.xml_report.clear();
                }
                if ui.button("Validate").clicked() {
                    let outcome = crate::xml::load_fxd(&app.xml_text);
                    app.xml_report = crate::ui::format_diagnostics(&outcome.diagnostics);
                    if outcome.design.is_some() && outcome.diagnostics.is_empty() {
                        app.status = "XML is valid".into();
                    }
                }
                let can_apply = crate::xml::load_fxd(&app.xml_text).design.is_some();
                if ui.add_enabled(can_apply, egui::Button::new("Apply to document")).clicked() {
                    if let Some(outcome) = crate::xml::load_fxd(&app.xml_text).design {
                        app.push_undo();
                        app.design = outcome;
                        app.selection.clear();
                        app.dirty = true;
                        app.status = "Applied XML to the document".into();
                    }
                }
                if ui.button("Open file...").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("XML", &["xml", "fxd"])
                        .pick_file()
                    {
                        match std::fs::read_to_string(&path) {
                            Ok(text) => {
                                app.xml_text = text;
                                app.xml_report.clear();
                            }
                            Err(err) => app.xml_report = format!("Could not read file: {err}"),
                        }
                    }
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{} element(s) - {} component(s) - {} animation(s)",
                        app.design.elements.len(),
                        app.design.components.len(),
                        app.design.animations.len()
                    ))
                    .weak()
                    .small(),
                );
            });
            egui::ScrollArea::vertical()
                .id_salt("examine_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut app.xml_text)
                            .font(egui::TextStyle::Monospace)
                            .desired_width(ui.available_width())
                            .desired_rows(20),
                    );
                });
            ui.separator();
            ui.label(egui::RichText::new("Examination report").strong());
            egui::ScrollArea::vertical()
                .id_salt("report_scroll")
                .max_height(120.0)
                .show(ui, |ui| {
                    let report = app.xml_report.clone();
                    if report.is_empty() {
                        ui.label(
                            egui::RichText::new(
                                "Edit the XML above and press Validate, or Apply to load it back \
                                 into the design. Opening any .xml here examines it.",
                            )
                            .weak()
                            .small(),
                        );
                    } else {
                        ui.add(
                            egui::TextEdit::multiline(&mut report.clone())
                                .font(egui::TextStyle::Monospace)
                                .desired_width(ui.available_width())
                                .desired_rows(6)
                                .interactive(false),
                        );
                    }
                });
        });
    app.show_xml = open;
}
