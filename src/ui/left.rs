//! Left panel: the Layers tree (z-ordered, per-element visibility/lock) and
//! the Components palette - the pre-installed Material 3 Expressive library
//! plus the document's own reusable components.

use egui::{Pos2, Sense, Ui, Vec2};

use crate::app::DesignerApp;
use crate::canvas::{self, Placement};
use crate::element::ElementKind;
use crate::library;

pub fn show(app: &mut DesignerApp, ui: &mut Ui) {
    egui::Panel::left("left_panel")
        .resizable(true)
        .default_size(260.0)
        .min_size(240.0)
        .frame(egui::Frame::new().fill(app.theme.panel_bg).inner_margin(egui::Margin::symmetric(14, 12)))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            egui::Panel::top("left_top")
                .frame(egui::Frame::default().inner_margin(egui::Margin::symmetric(2, 4)))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Layers").strong().size(14.0).color(app.theme.text),
                        );
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                if ui.small_button("Clear").clicked() {
                                    app.selection.clear();
                                }
                            },
                        );
                    });
                    ui.add_space(8.0);
                });
            egui::Panel::bottom("left_bottom")
                .resizable(true)
                .default_size(300.0)
                .min_size(190.0)
                .frame(egui::Frame::default().inner_margin(egui::Margin::symmetric(2, 8)))
                .show(ui, |ui| {
                    ui.add_space(6.0);
                    library_panel(app, ui);
                });
            egui::CentralPanel::default()
                .frame(egui::Frame::default().inner_margin(egui::Margin::symmetric(2, 0)))
                .show(ui, |ui| {
                    layers_tree(app, ui);
                });
        });
}

fn layers_tree(app: &mut DesignerApp, ui: &mut Ui) {
    let roots: Vec<String> = app
        .design
        .children_of(None)
        .iter()
        .rev() // top of the list = highest z
        .map(|e| e.id.clone())
        .collect();
    egui::ScrollArea::vertical()
        .id_salt("layers_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for id in roots {
                element_row(app, ui, &id, 0.0);
            }
            ui.add_space(8.0);
        });
}

/// One layer row + its children (groups nest).
fn element_row(app: &mut DesignerApp, ui: &mut Ui, id: &str, indent: f32) {
    let Some(e) = app.design.elem(id).cloned() else { return };
    let selected = app.selection.contains(&e.id);
    let kind_glyph = match e.kind {
        ElementKind::Rect => "\u{25ad}",
        ElementKind::Ellipse => "\u{25ef}",
        ElementKind::Line => "\u{2044}",
        ElementKind::Text => "T",
        ElementKind::Image => "\u{25a3}",
        ElementKind::Group => "\u{2750}",
        ElementKind::Instance => "\u{25c8}",
        ElementKind::Squircle => "\u{25a2}",
        ElementKind::Cookie => "\u{273d}",
        ElementKind::Burst => "\u{2738}",
        ElementKind::Star => "\u{2605}",
        ElementKind::Polygon => "\u{2b21}",
    };

    ui.horizontal(|ui| {
        ui.add_space(indent);
        // visibility
        let vis_label = if e.visible { "v" } else { "-" };
        if ui
            .small_button(egui::RichText::new(vis_label).size(10.0))
            .on_hover_text("Toggle visibility")
            .clicked()
        {
            app.push_undo();
            if let Some(el) = app.design.elem_mut(id) {
                el.visible = !el.visible;
            }
            app.dirty = true;
        }
        // lock
        let lock_label = if e.locked { "L" } else { "." };
        if ui
            .small_button(egui::RichText::new(lock_label).size(10.0))
            .on_hover_text("Toggle lock")
            .clicked()
        {
            app.push_undo();
            if let Some(el) = app.design.elem_mut(id) {
                el.locked = !el.locked;
            }
            app.dirty = true;
        }
        // kind glyph + name
        let name_color = if selected {
            app.theme.accent
        } else if e.visible {
            app.theme.text
        } else {
            app.theme.faint_text
        };
        let button = egui::Button::new(
            egui::RichText::new(format!("{kind_glyph} {}", e.name)).color(name_color),
        )
        .fill(if selected {
            egui::Color32::from_rgba_unmultiplied(0x53, 0x8b, 0xff, 40)
        } else {
            egui::Color32::TRANSPARENT
        });
        let resp = ui
            .add(button)
            .on_hover_text(format!("{} - {}", e.kind.tag(), e.id));
        if resp.clicked() {
            let shift = ui.input(|i| i.modifiers.shift);
            if shift {
                if let Some(pos) = app.selection.iter().position(|s| s == id) {
                    app.selection.remove(pos);
                } else {
                    app.selection.push(id.to_string());
                }
            } else {
                app.selection = vec![id.to_string()];
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            // z controls
            if ui.small_button("^").on_hover_text("Bring forward").clicked() {
                app.z_bump(1);
            }
            if ui.small_button("v").on_hover_text("Send backward").clicked() {
                app.z_bump(-1);
            }
        });
    });

    if e.kind == ElementKind::Group {
        let kids: Vec<String> = app
            .design
            .children_of(Some(id))
            .iter()
            .rev()
            .map(|c| c.id.clone())
            .collect();
        for kid in kids {
            element_row(app, ui, &kid, indent + 14.0);
        }
    }
}

fn library_panel(app: &mut DesignerApp, ui: &mut Ui) {
    let mut request_place: Option<Placement> = None;
    let mut place_at_center: Option<Placement> = None;
    ui.spacing_mut().item_spacing.y = 6.0;

    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Components").strong().color(app.theme.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let comps_enabled = app.selection.len() == 1;
            if ui
                .add_enabled(comps_enabled, egui::Button::new("Make component"))
                .on_hover_text("Turn the selected group into a reusable component (Ctrl+Shift+K)")
                .clicked()
            {
                app.create_component();
            }
        });
    });

    egui::ScrollArea::vertical()
        .id_salt("library_scroll")
        .max_height(ui.available_height())
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // document components
            if !app.design.components.is_empty() {
                ui.label(
                    egui::RichText::new("This document")
                        .small()
                        .color(app.theme.faint_text),
                );
                let comps = app.design.components.clone();
                for comp in &comps {
                    ui.horizontal(|ui| {
                        if ui
                            .button(
                                egui::RichText::new(format!("\u{25c8} {}", comp.name))
                                    .color(app.theme.text),
                            )
                            .clicked()
                        {
                            place_at_center = Some(Placement::Component(comp.id.clone()));
                        }
                        if ui.small_button("x").on_hover_text("Delete component").clicked() {
                            app.push_undo();
                            let id = comp.id.clone();
                            app.design.remove_component(&id);
                            app.dirty = true;
                        }
                    });
                }
                ui.add_space(4.0);
                ui.separator();
            }
            for category in library::categories() {
                ui.label(
                    egui::RichText::new(category)
                        .small()
                        .color(app.theme.faint_text),
                );
                let indices: Vec<usize> = library::LIBRARY
                    .iter()
                    .enumerate()
                    .filter(|(_, item)| item.category == category)
                    .map(|(i, _)| i)
                    .collect();
                let columns = 2usize;
                let rows = indices.len().div_ceil(columns);
                for r in 0..rows {
                    ui.horizontal(|ui| {
                        for c in 0..columns {
                            if let Some(item_idx) = indices.get(r * columns + c) {
                                let armed =
                                    app.placement == Some(Placement::Library(*item_idx));
                                let item = &library::LIBRARY[*item_idx];
                                let (rect, resp) =
                                    ui.allocate_exact_size(Vec2::new(104.0, 72.0), Sense::click());
                                // preview
                                let t = (item.build)();
                                let zoom = (96.0 / t.width.max(1.0))
                                    .min(0.5)
                                    .min(52.0 / t.height.max(1.0));
                                let mut pctx = canvas::PaintCtx {
                                    design: &app.design,
                                    zoom,
                                    origin: rect.min + Vec2::new(4.0, 6.0),
                                    pan: Vec2::ZERO,
                                    painter: ui.painter(),
                                    egui_ctx: ui.ctx(),
                                    images: &mut app.images,
                                    overrides: None,
                                };
                                canvas::paint_template(&mut pctx, &t, Pos2::ZERO, 1.0);
                                drop(pctx);
                                // frame + label
                                ui.painter().rect_stroke(
                                    resp.rect,
                                    4.0,
                                    egui::Stroke::new(
                                        1.0,
                                        if armed {
                                            app.theme.accent
                                        } else {
                                            app.theme.panel_stroke
                                        },
                                    ),
                                    egui::StrokeKind::Middle,
                                );
                                // keep long chip names readable without clipping at the card edge
                                let shown = if item.name.chars().count() > 17 {
                                    format!("{}...", item.name.chars().take(14).collect::<String>())
                                } else {
                                    item.name.to_string()
                                };
                                ui.painter().text(
                                    resp.rect.left_bottom() + Vec2::new(4.0, -4.0),
                                    egui::Align2::LEFT_BOTTOM,
                                    shown,
                                    egui::FontId::proportional(9.5),
                                    app.theme.faint_text,
                                );
                                if resp.clicked() {
                                    request_place = Some(Placement::Library(*item_idx));
                                }
                                if resp.double_clicked() {
                                    place_at_center = Some(Placement::Library(*item_idx));
                                }
                            } else {
                                ui.add_space(104.0);
                            }
                        }
                    });
                }
                ui.add_space(6.0);
            }
            ui.label(
                egui::RichText::new(
                    "Click to arm, then click the canvas to drop.\nDouble-click to drop at the artboard center.",
                )
                .weak()
                .small(),
            );
        });

    if let Some(p) = request_place {
        app.placement = Some(p);
    }
    match place_at_center {
        Some(Placement::Library(i)) => app.place_library_at_center(i),
        Some(Placement::Component(cid)) => app.place_component_at_center(&cid),
        None => {}
    }
}
