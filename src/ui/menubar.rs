//! Top menu bar, toolbar, and status bar.

use egui::{RichText, Ui};

use crate::app::{Command, DesignerApp};
use crate::canvas::Tool;

pub fn show(app: &mut DesignerApp, ui: &mut Ui) {
    egui::Panel::top("menubar")
        .frame(egui::Frame::new().fill(app.theme.panel_bg).inner_margin(egui::Margin::symmetric(18, 10)))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.add_space(2.0);
            menu_buttons(app, ui);
            ui.add_space(10.0);
            toolbar(app, ui);
            ui.add_space(2.0);
        });
    egui::Panel::bottom("statusbar")
        .frame(egui::Frame::new().fill(app.theme.panel_bg).inner_margin(egui::Margin::symmetric(18, 8)))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
            ui.label(
                RichText::new(if app.dirty {
                    "\u{25cf} unsaved"
                } else {
                    "saved"
                })
                .color(if app.dirty {
                    egui::Color32::from_rgb(0xff, 0xb7, 0x4d)
                } else {
                    app.theme.faint_text
                })
                .small(),
            );
            ui.separator();
            let sel = match app.selection.len() {
                0 => "nothing selected".to_string(),
                1 => app
                    .design
                    .elem(&app.selection[0])
                    .map(|e| format!("{}  ({})", e.name, e.id))
                    .unwrap_or_default(),
                n => format!("{n} elements selected"),
            };
            ui.label(RichText::new(sel).small().color(app.theme.text));
            ui.separator();
            ui.label(
                RichText::new(format!(
                    "x {:.0}  y {:.0}  z {:+}",
                    app.selection
                        .first()
                        .and_then(|id| app.design.elem(id))
                        .map(|e| app.design.abs_pos(&e.id).x)
                        .unwrap_or(0.0),
                    app.selection
                        .first()
                        .and_then(|id| app.design.elem(id))
                        .map(|e| app.design.abs_pos(&e.id).y)
                        .unwrap_or(0.0),
                    app.selection
                        .first()
                        .and_then(|id| app.design.elem(id))
                        .map(|e| e.z)
                        .unwrap_or(0),
                ))
                .small()
                .color(app.theme.faint_text),
            );
            ui.separator();
            ui.label(
                RichText::new(format!("{:.0}%", app.canvas.zoom * 100.0))
                    .small()
                    .color(app.theme.faint_text),
            );
            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(app.status.as_str())
                        .small()
                        .color(app.theme.faint_text),
                );
            });
        });
    });
}

fn menu_buttons(app: &mut DesignerApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        ui.menu_button("File", |ui| {
            if ui.button("New  (Ctrl+N)").clicked() {
                app.queue(Command::New);
            }
            ui.separator();
            if ui.button("Open .fxd...  (Ctrl+O)").clicked() {
                app.queue(Command::Open);
            }
            if ui.button("Import XML...  (Ctrl+I)").clicked() {
                app.queue(Command::Import);
            }
            ui.separator();
            if ui.button("Save .fxd  (Ctrl+S)").clicked() {
                app.queue(Command::Save);
            }
            if ui.button("Save As... (.fxd)  (Ctrl+Shift+S)").clicked() {
                app.queue(Command::SaveAs);
            }
            if ui.button("Export as XML...  (Ctrl+Shift+E)").clicked() {
                app.queue(Command::Export);
            }
            ui.separator();
            if ui.button("Examine XML  (Ctrl+E)").clicked() {
                app.show_xml = !app.show_xml;
                if app.show_xml {
                    app.xml_text = crate::xml::save_fxd(&app.design);
                    app.xml_report.clear();
                }
            }
            ui.separator();
            if ui.button("About Fola XML Designer").clicked() {
                app.show_about = true;
            }
        });
        ui.menu_button("Edit", |ui| {
            if ui.button("Undo  (Ctrl+Z)").clicked() {
                app.queue(Command::Undo);
            }
            if ui.button("Redo  (Ctrl+Shift+Z)").clicked() {
                app.queue(Command::Redo);
            }
            ui.separator();
            if ui.button("Duplicate  (Ctrl+D)").clicked() {
                app.queue(Command::Duplicate);
            }
            if ui.button("Delete  (Del)").clicked() {
                app.queue(Command::Delete);
            }
        });
        ui.menu_button("Element", |ui| {
            if ui.button("Group selection  (Ctrl+G)").clicked() {
                app.queue(Command::Group);
            }
            if ui.button("Ungroup  (Ctrl+Shift+G)").clicked() {
                app.queue(Command::Ungroup);
            }
            ui.separator();
            if ui
                .button("Create component from group  (Ctrl+Shift+K)")
                .clicked()
            {
                app.queue(Command::CreateComponent);
            }
            if ui.button("Detach instance").clicked() {
                app.queue(Command::DetachInstance);
            }
            ui.separator();
            if ui.button("Bring to front").clicked() {
                app.z_front();
            }
            if ui.button("Bring forward").clicked() {
                app.z_bump(1);
            }
            if ui.button("Send backward").clicked() {
                app.z_bump(-1);
            }
            if ui.button("Send to back").clicked() {
                app.z_back();
            }
        });
        ui.menu_button("Animation", |ui| {
            if ui.button("Play all  (Enter)").clicked() {
                app.queue(Command::PlayAll);
            }
            if ui.button("Stop").clicked() {
                app.queue(Command::Stop);
            }
            ui.separator();
            let can_add = app.selection.len() == 1 && app.design.elem(&app.selection[0]).is_some();
            if ui
                .add_enabled(can_add, egui::Button::new("Add animation to selection"))
                .clicked()
            {
                if let Some(id) = app.selection.first().cloned() {
                    app.add_animation(id);
                }
            }
        });
        ui.menu_button("View", |ui| {
            ui.menu_button("Scheme", |ui| {
                for scheme in crate::color::Scheme::ALL {
                    let selected = app.design.scheme == scheme;
                    if ui
                        .add(egui::Button::new(scheme.label()).selected(selected))
                        .clicked()
                    {
                        app.push_undo();
                        app.design.scheme = scheme;
                        app.theme.apply(ui.ctx());
                        app.dirty = true;
                    }
                }
            });
            ui.menu_button("Mode", |ui| {
                if ui
                    .add(egui::Button::new("Light").selected(!app.design.dark))
                    .clicked()
                {
                    app.push_undo();
                    app.design.dark = false;
                    app.dirty = true;
                }
                if ui
                    .add(egui::Button::new("Dark").selected(app.design.dark))
                    .clicked()
                {
                    app.push_undo();
                    app.design.dark = true;
                    app.dirty = true;
                }
            });
            ui.separator();
            if ui
                .add(egui::Button::new("Zoom to fit  (F)").selected(false))
                .clicked()
            {
                app.queue(Command::ZoomFit);
            }
            if ui
                .button(format!(
                    "Grid {}",
                    if app.canvas.show_grid { "on" } else { "off" }
                ))
                .clicked()
            {
                app.canvas.show_grid = !app.canvas.show_grid;
            }
            if ui
                .button(format!(
                    "Smart guides {}",
                    if app.canvas.snap_enabled { "on" } else { "off" }
                ))
                .clicked()
            {
                app.canvas.snap_enabled = !app.canvas.snap_enabled;
            }
        });
    });
}

fn toolbar(app: &mut DesignerApp, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        for (tool, key) in [
            (Tool::Move, "V"),
            (Tool::Hand, "H"),
            (Tool::Rect, "R"),
            (Tool::Ellipse, "O"),
            (Tool::Text, "T"),
            (Tool::Line, "L"),
        ] {
            let selected = app.canvas.tool == tool;
            if ui
                .add(egui::Button::new(format!("{} ({})", tool.label(), key)).selected(selected))
                .clicked()
            {
                app.canvas.tool = tool;
            }
        }
        ui.separator();
        let playing = app.playback.is_some();
        if ui
            .add(egui::Button::new(if playing { "Pause" } else { "Play" }).selected(playing))
            .clicked()
        {
            app.queue(if playing {
                Command::Stop
            } else {
                Command::PlayAll
            });
        }
        ui.separator();
        if ui.button("Fit").clicked() {
            app.queue(Command::ZoomFit);
        }
        if ui.button("-").clicked() {
            let z = app.canvas.zoom / 1.25;
            app.queue(Command::Zoom(z));
        }
        ui.label(RichText::new(format!("{:.0}%", app.canvas.zoom * 100.0)).small());
        if ui.button("+").clicked() {
            let z = app.canvas.zoom * 1.25;
            app.queue(Command::Zoom(z));
        }
        ui.separator();
        if ui
            .add(egui::Button::new("XML").selected(app.show_xml))
            .on_hover_text("Open the XML examiner popup (Ctrl+E)")
            .clicked()
        {
            app.show_xml = !app.show_xml;
            if app.show_xml {
                app.xml_text = crate::xml::save_fxd(&app.design);
                app.xml_report.clear();
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(format!(
                    "{} - {} element(s), {} animation(s)",
                    app.design.name,
                    app.design.elements.len(),
                    app.design.animations.len()
                ))
                .small()
                .color(app.theme.faint_text),
            );
        });
    });
}
