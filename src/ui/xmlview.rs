//! The XML examiner: a separate popup window showing a live, editable XML
//! view of the *current* document, with a validator that reports problems
//! (with line numbers) and an apply-back button.
//!
//! On desktops it opens as its own OS window (a true popup, outside the main
//! application window); platforms without multi-viewport support fall back to
//! a floating window. Files are never loaded here - use
//! `File > Open` (.fxd) or `File > Import XML` to load documents.

use egui::{Ui, ViewportBuilder, ViewportId};

use crate::app::DesignerApp;

/// Show the examiner popup while `app.show_xml` is set.
pub fn show(app: &mut DesignerApp, ctx: &egui::Context) {
    if !app.show_xml {
        return;
    }
    ctx.show_viewport_immediate(
        ViewportId::from_hash_of("xml-examiner"),
        ViewportBuilder::default()
            .with_title("Examine XML - Fola XML Designer")
            .with_inner_size([720.0, 560.0])
            .with_min_inner_size([460.0, 320.0]),
        |ui, _class| {
            let close_requested = ui.input(|i| i.viewport().close_requested());
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(app.theme.panel_bg)
                        .inner_margin(egui::Margin::symmetric(20, 16)),
                )
                .show(ui, |ui| {
                    content(app, ui);
                });
            if close_requested {
                app.show_xml = false;
            }
        },
    );
}

/// The examiner body (shared by the popup viewport and the embedded fallback).
fn content(app: &mut DesignerApp, ui: &mut Ui) {
    ui.spacing_mut().item_spacing.y = 8.0;
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(format!(
                "{} - {} element(s), {} component(s), {} animation(s)",
                app.design.name,
                app.design.elements.len(),
                app.design.components.len(),
                app.design.animations.len()
            ))
            .strong()
            .color(app.theme.text),
        );
    });
    ui.add_space(2.0);
    ui.horizontal(|ui| {
        if ui.button("Reload from design").clicked() {
            app.xml_text = crate::xml::save_fxd(&app.design);
            app.xml_report.clear();
        }
        if ui.button("Validate").clicked() {
            let outcome = crate::xml::load_any(&app.xml_text);
            app.xml_report = crate::ui::format_diagnostics(&outcome.diagnostics);
            if outcome.design.is_some() && outcome.diagnostics.is_empty() {
                app.status = "XML is valid".into();
            }
        }
        let can_apply = crate::xml::load_any(&app.xml_text).design.is_some();
        if ui
            .add_enabled(can_apply, egui::Button::new("Apply to document"))
            .clicked()
        {
            if let Some(outcome) = crate::xml::load_any(&app.xml_text).design {
                app.push_undo();
                app.design = outcome;
                app.selection.clear();
                app.dirty = true;
                app.status = "Applied XML to the document".into();
            }
        }
        if ui.button("Export as XML...").clicked() {
            app.export_xml();
        }
    });
    ui.separator();
    // the editor fills the popup, with the report pinned below it
    let report_height = 88.0;
    let editor_height = (ui.available_height() - report_height).max(140.0);
    egui::ScrollArea::vertical()
        .id_salt("examine_scroll")
        .max_height(editor_height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut app.xml_text)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(ui.available_width()),
            );
        });
    ui.separator();
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Examination report").strong());
    });
    egui::ScrollArea::vertical()
        .id_salt("report_scroll")
        .max_height(report_height)
        .show(ui, |ui| {
            let report = app.xml_report.clone();
            if report.is_empty() {
                ui.label(
                    egui::RichText::new(
                        "This popup shows the XML of the open design. Edit it and press \
                         Validate or Apply to document, or open File > Import XML to load \
                         an .xml file onto the canvas.",
                    )
                    .weak()
                    .small(),
                );
            } else {
                ui.add(
                    egui::TextEdit::multiline(&mut report.clone())
                        .font(egui::TextStyle::Monospace)
                        .desired_width(ui.available_width())
                        .desired_rows(4)
                        .interactive(false),
                );
            }
        });
}
