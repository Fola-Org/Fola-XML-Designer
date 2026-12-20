//! Right panel: the inspector - X/Y/Z transform, appearance, text, image and
//! instance properties - plus a live XML tab showing the selection's XML.

use egui::{ComboBox, DragValue, RichText, Ui};

use crate::app::DesignerApp;
use crate::color::{ColorRef, Scheme};
use crate::element::{AlignH, AlignV, ElementKind};
use crate::typography::TYPE_ROLES;

pub fn show(app: &mut DesignerApp, ui: &mut Ui) {
    egui::Panel::right("right_panel")
        .resizable(true)
        .default_size(320.0)
        .min_size(260.0)
        .frame(egui::Frame::new().fill(app.theme.panel_bg).inner_margin(egui::Margin::symmetric(16, 12)))
        .show(ui, |ui| {
            // tab strip: Design | XML
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let design_tab = !app.inspector_xml_tab;
                let design_btn = egui::Button::new(RichText::new("Design").strong())
                    .selected(design_tab)
                    .corner_radius(10.0);
                if ui.add(design_btn).clicked() {
                    app.inspector_xml_tab = false;
                }
                let xml_btn = egui::Button::new(RichText::new("XML").strong())
                    .selected(app.inspector_xml_tab)
                    .corner_radius(10.0);
                if ui.add(xml_btn).clicked() {
                    app.inspector_xml_tab = true;
                }
            });
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            egui::ScrollArea::vertical()
                .id_salt("inspector_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    if app.inspector_xml_tab {
                        xml_tab(app, ui);
                    } else {
                        design_tab(app, ui);
                    }
                });
        });
}

// ── Design tab ───────────────────────────────────────────────────────────

fn design_tab(app: &mut DesignerApp, ui: &mut egui::Ui) {
    if app.selection.is_empty() {
        artboard_section(app, ui);
        return;
    }
    if app.selection.len() > 1 {
        ui.label(
            RichText::new(format!("{} elements selected", app.selection.len()))
                .color(app.theme.faint_text),
        );
        ui.label(
            RichText::new("Edit one element at a time, or use the canvas for the group.")
                .weak()
                .small(),
        );
        ui.separator();
    }
    let id = app.selection[0].clone();
    element_section(app, ui, &id);
}

fn artboard_section(app: &mut DesignerApp, ui: &mut egui::Ui) {
    ui.label(RichText::new("Artboard").strong().color(app.theme.text));
    ui.add_space(4.0);

    ui.horizontal(|ui| {
        ui.label("Name");
        ui.add(
            egui::TextEdit::singleline(&mut app.design.name).desired_width(140.0),
        );
    });
    let changed_flags = ui.horizontal(|ui| {
        let mut ch = false;
        ui.label("Size");
        let w = DragValue::new(&mut app.design.artboard.width)
            .range(16.0..=8000.0)
            .speed(1.0)
            .suffix(" px");
        if ui.add(w).changed() {
            ch = true;
        }
        let h = DragValue::new(&mut app.design.artboard.height)
            .range(16.0..=8000.0)
            .speed(1.0)
            .suffix(" px");
        if ui.add(h).changed() {
            ch = true;
        }
        ch
    });
    if changed_flags.inner {
        app.dirty = true;
    }

    ui.horizontal(|ui| {
        ui.label("Background");
        color_combo(
            ui,
            &mut app.design.artboard.background,
            app.design.scheme,
            app.design.dark,
        );
    });

    // theme
    ui.add_space(6.0);
    ui.label(RichText::new("Material 3 theme").strong().color(app.theme.text));
    ui.horizontal(|ui| {
        ui.label("Scheme");
        let current = app.design.scheme;
        let mut changed = false;
        ComboBox::from_id_salt("scheme")
            .selected_text(current.label())
            .show_ui(ui, |ui| {
                for scheme in Scheme::ALL {
                    if ui
                        .add(egui::Button::new(scheme.label()).selected(scheme == current))
                        .clicked()
                    {
                        app.design.scheme = scheme;
                        changed = true;
                    }
                }
            });
        if changed {
            app.dirty = true;
        }
        let dark = app.design.dark;
        if ui
            .add(egui::Button::new(if dark { "Dark" } else { "Light" }).selected(dark))
            .clicked()
        {
            app.design.dark = !dark;
            app.dirty = true;
        }
    });

    // motion tokens
    ui.add_space(6.0);
    ui.label(RichText::new("Motion tokens").strong().color(app.theme.text));
    for (name, token) in app.design.motion.clone() {
        ui.label(
            RichText::new(format!(
                "{name} - {}ms, bezier ({:.2}, {:.2}, {:.2}, {:.2})",
                token.duration_ms as i32,
                token.bezier[0],
                token.bezier[1],
                token.bezier[2],
                token.bezier[3]
            ))
            .weak()
            .small(),
        );
    }
    ui.label(
        RichText::new("Tokens are written to <Motion> in the XML and referenced by <Animate token=...>.")
            .weak()
            .small(),
    );
}

fn element_section(app: &mut DesignerApp, ui: &mut egui::Ui, id: &str) {
    let Some(e) = app.design.elem(id).cloned() else { return };
    let parent_abs = e
        .parent
        .as_ref()
        .map(|p| app.design.abs_pos(p))
        .unwrap_or_default();

    // header
    ui.label(RichText::new(e.kind.tag()).strong().color(app.theme.accent));
    ui.horizontal(|ui| {
        ui.label("Name");
        let mut name = e.name.clone();
        let resp = ui.add(
            egui::TextEdit::singleline(&mut name).desired_width(150.0),
        );
        if resp.changed() {
            app.push_undo();
            if let Some(el) = app.design.elem_mut(id) {
                el.name = name.clone();
            }
            app.dirty = true;
        }
    });
    ui.label(RichText::new(format!("id: {}", e.id)).weak().small());
    ui.horizontal(|ui| {
        let mut visible = e.visible;
        if ui.checkbox(&mut visible, "Visible").changed() {
            app.push_undo();
            if let Some(el) = app.design.elem_mut(id) {
                el.visible = visible;
            }
            app.dirty = true;
        }
        let mut locked = e.locked;
        if ui.checkbox(&mut locked, "Locked").changed() {
            app.push_undo();
            if let Some(el) = app.design.elem_mut(id) {
                el.locked = locked;
            }
            app.dirty = true;
        }
    });

    // transform: X / Y / Z
    ui.add_space(6.0);
    ui.label(RichText::new("Transform  (X / Y / Z)").strong().color(app.theme.text));
    ui.horizontal(|ui| {
        ui.label("X");
        let mut x = e.x;
        let xv = DragValue::new(&mut x).speed(1.0).suffix(" px");
        if ui.add(xv).changed() {
            app.push_undo();
            if let Some(el) = app.design.elem_mut(id) {
                el.x = x;
            }
            app.dirty = true;
        }
        ui.label("Y");
        let mut y = e.y;
        let yv = DragValue::new(&mut y).speed(1.0).suffix(" px");
        if ui.add(yv).changed() {
            app.push_undo();
            if let Some(el) = app.design.elem_mut(id) {
                el.y = y;
            }
            app.dirty = true;
        }
        ui.label("Z");
        let mut z = e.z;
        let zv = DragValue::new(&mut z).speed(1.0);
        if ui.add(zv).changed() {
            app.push_undo();
            if let Some(el) = app.design.elem_mut(id) {
                el.z = z;
            }
            app.dirty = true;
        }
    });
    ui.horizontal(|ui| {
        ui.label("W");
        let mut w = e.w;
        let wv = DragValue::new(&mut w).speed(1.0).suffix(" px").range(0.0..=8000.0);
        if ui.add(wv).changed() {
            app.push_undo();
            if let Some(el) = app.design.elem_mut(id) {
                el.w = w;
            }
            app.dirty = true;
        }
        ui.label("H");
        let mut h = e.h;
        let hv = DragValue::new(&mut h).speed(1.0).suffix(" px").range(0.0..=8000.0);
        if ui.add(hv).changed() {
            app.push_undo();
            if let Some(el) = app.design.elem_mut(id) {
                el.h = h;
            }
            app.dirty = true;
        }
    });
    ui.horizontal(|ui| {
        ui.label("Rot");
        let mut rot = e.rotation;
        let rv = DragValue::new(&mut rot).speed(1.0).suffix("°");
        if ui.add(rv).changed() {
            app.push_undo();
            if let Some(el) = app.design.elem_mut(id) {
                el.rotation = rot;
            }
            app.dirty = true;
        }
        ui.label("Opacity");
        let mut op = e.opacity;
        let ov = DragValue::new(&mut op).speed(0.01).range(0.0..=1.0);
        if ui.add(ov).changed() {
            app.push_undo();
            if let Some(el) = app.design.elem_mut(id) {
                el.opacity = op;
            }
            app.dirty = true;
        }
    });
    ui.horizontal(|ui| {
        if ui.button("Front").clicked() {
            app.z_front();
        }
        if ui.button("Fwd").clicked() {
            app.z_bump(1);
        }
        if ui.button("Back").clicked() {
            app.z_bump(-1);
        }
        if ui.button("Bottom").clicked() {
            app.z_back();
        }
    });
    if e.parent.is_some() {
        ui.label(
            RichText::new(format!(
                "world: x {:.0}, y {:.0} (offset {:.0}, {:.0} inside group)",
                parent_abs.x + e.x,
                parent_abs.y + e.y,
                parent_abs.x,
                parent_abs.y
            ))
            .weak()
            .small(),
        );
    }

    // appearance
    if e.kind.is_shape() && e.kind != ElementKind::Text {
        ui.add_space(6.0);
        ui.label(RichText::new("Appearance").strong().color(app.theme.text));
        ui.horizontal(|ui| {
            ui.label("Fill");
            let mut fill = e.fill.clone();
            color_combo(ui, &mut fill, app.design.scheme, app.design.dark);
            if fill != e.fill {
                app.push_undo();
                if let Some(el) = app.design.elem_mut(id) {
                    el.fill = fill;
                }
                app.dirty = true;
            }
        });
        ui.horizontal(|ui| {
            ui.label("Stroke");
            let mut stroke = e.stroke.clone();
            color_combo(ui, &mut stroke, app.design.scheme, app.design.dark);
            if stroke != e.stroke {
                app.push_undo();
                if let Some(el) = app.design.elem_mut(id) {
                    el.stroke = stroke;
                }
                app.dirty = true;
            }
            let mut sw = e.stroke_w;
            let wv = DragValue::new(&mut sw).speed(0.5).range(0.0..=40.0).suffix(" px");
            if ui.add(wv).changed() {
                app.push_undo();
                if let Some(el) = app.design.elem_mut(id) {
                    el.stroke_w = sw;
                }
                app.dirty = true;
            }
        });
        if matches!(e.kind, ElementKind::Rect | ElementKind::Image) {
            ui.horizontal(|ui| {
                ui.label("Radius");
                let mut radius = e.radius;
                let rv = DragValue::new(&mut radius).speed(1.0).range(-1.0..=400.0);
                if ui.add(rv).changed() {
                    app.push_undo();
                    if let Some(el) = app.design.elem_mut(id) {
                        el.radius = radius;
                    }
                    app.dirty = true;
                }
            });
            ui.horizontal(|ui| {
                for preset in [4.0, 8.0, 12.0, 16.0, 20.0, 28.0] {
                    if ui.small_button(format!("{preset}")).clicked() {
                        app.push_undo();
                        if let Some(el) = app.design.elem_mut(id) {
                            el.radius = preset;
                        }
                        app.dirty = true;
                    }
                }
                if ui.small_button("full").clicked() {
                    app.push_undo();
                    if let Some(el) = app.design.elem_mut(id) {
                        el.radius = -1.0;
                    }
                    app.dirty = true;
                }
            });
        }
        if e.kind.has_shape_params() {
            if e.kind.has_sides() {
                ui.horizontal(|ui| {
                    ui.label("Sides");
                    let mut sides = e.sides as i32;
                    let sv = DragValue::new(&mut sides).speed(1.0).range(3..=32);
                    if ui.add(sv).changed() {
                        app.push_undo();
                        if let Some(el) = app.design.elem_mut(id) {
                            el.sides = sides.clamp(3, 32) as u8;
                        }
                        app.dirty = true;
                    }
                });
            }
            if e.kind == ElementKind::Squircle {
                ui.horizontal(|ui| {
                    ui.label("Exponent");
                    let mut exp = e.exponent;
                    let ev = DragValue::new(&mut exp).speed(0.1).range(2.0..=12.0);
                    if ui.add(ev).changed() {
                        app.push_undo();
                        if let Some(el) = app.design.elem_mut(id) {
                            el.exponent = exp;
                        }
                        app.dirty = true;
                    }
                });
            }
        }
    }

    // text
    if e.kind == ElementKind::Text {
        ui.add_space(6.0);
        ui.label(RichText::new("Text").strong().color(app.theme.text));
        let mut text = e.text.clone();
        let tr = ui.add(
            egui::TextEdit::multiline(&mut text)
                .desired_width(ui.available_width())
                .desired_rows(2),
        );
        if tr.changed() {
            app.push_undo();
            let (font_size, line_h, bold) = app
                .design
                .elem(id)
                .map(|el| app.design.text_metrics(el))
                .unwrap_or((16.0, 22.0, false));
            let family = if bold {
                egui::FontFamily::Name("Bold".into())
            } else {
                egui::FontFamily::Proportional
            };
            let font_id = egui::FontId::new(font_size, family);
            let wrap_width = app.design.elem(id).map(|el| el.w.max(24.0)).unwrap_or(220.0);
            let galley = ui.painter().layout(text.clone(), font_id, egui::Color32::WHITE, wrap_width);
            let needed_h = galley.size().y.max(line_h).ceil();
            if let Some(el) = app.design.elem_mut(id) {
                el.text = text.clone();
                if el.h < needed_h {
                    el.h = needed_h;
                }
                // Keep a sensible minimum width for very small text boxes.
                if el.w < 24.0 {
                    el.w = 24.0;
                }
            }
            app.dirty = true;
        }
        ui.horizontal(|ui| {
            ui.label("Type role");
            let current = e
                .type_role
                .as_deref()
                .unwrap_or("Custom size");
            ComboBox::from_id_salt("type_role")
                .selected_text(current)
                .show_ui(ui, |ui| {
                    if ui.button("Custom size").clicked() {
                        app.push_undo();
                        if let Some(el) = app.design.elem_mut(id) {
                            el.type_role = None;
                        }
                        app.dirty = true;
                    }
                    for role in TYPE_ROLES {
                        if ui.button(role.display).clicked() {
                            app.push_undo();
                            if let Some(el) = app.design.elem_mut(id) {
                                el.type_role = Some(role.display.to_string());
                            }
                            app.dirty = true;
                        }
                    }
                });
        });
        if e.type_role.is_none() {
            ui.horizontal(|ui| {
                ui.label("Size");
                let mut size = e.font_size;
                let sv = DragValue::new(&mut size).speed(1.0).range(4.0..=400.0);
                if ui.add(sv).changed() {
                    app.push_undo();
                    if let Some(el) = app.design.elem_mut(id) {
                        el.font_size = size;
                    }
                    app.dirty = true;
                }
            });
        }
        ui.horizontal(|ui| {
            let mut bold = e.bold;
            if ui.checkbox(&mut bold, "Bold").changed() {
                app.push_undo();
                if let Some(el) = app.design.elem_mut(id) {
                    el.bold = bold;
                }
                app.dirty = true;
            }
            let mut italic = e.italic;
            if ui.checkbox(&mut italic, "Italic").changed() {
                app.push_undo();
                if let Some(el) = app.design.elem_mut(id) {
                    el.italic = italic;
                }
                app.dirty = true;
            }
        });
        ui.horizontal(|ui| {
            ui.label("Color");
            let mut color = e.color.clone();
            color_combo(ui, &mut color, app.design.scheme, app.design.dark);
            if color != e.color {
                app.push_undo();
                if let Some(el) = app.design.elem_mut(id) {
                    el.color = color;
                }
                app.dirty = true;
            }
        });
        ui.horizontal(|ui| {
            let mut align = e.align;
            let mut valign = e.valign;
            ComboBox::from_id_salt("align")
                .selected_text(align.as_str())
                .show_ui(ui, |ui| {
                    for a in [AlignH::Left, AlignH::Center, AlignH::Right] {
                        if ui.button(a.as_str()).clicked() {
                            align = a;
                        }
                    }
                });
            ComboBox::from_id_salt("valign")
                .selected_text(valign.as_str())
                .show_ui(ui, |ui| {
                    for a in [AlignV::Top, AlignV::Center, AlignV::Bottom] {
                        if ui.button(a.as_str()).clicked() {
                            valign = a;
                        }
                    }
                });
            if align != e.align || valign != e.valign {
                app.push_undo();
                if let Some(el) = app.design.elem_mut(id) {
                    el.align = align;
                    el.valign = valign;
                }
                app.dirty = true;
            }
        });
    }

    // image
    if e.kind == ElementKind::Image {
        ui.add_space(6.0);
        ui.label(RichText::new("Image").strong().color(app.theme.text));
        let mut src = e.src.clone().unwrap_or_default();
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut src).desired_width(150.0).hint_text("path"),
            );
            if ui.button("Pick...").clicked() {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("Images", &["png", "jpg", "jpeg"])
                    .pick_file()
                {
                    src = p.display().to_string();
                }
            }
        });
        if src != e.src.clone().unwrap_or_default() {
            app.push_undo();
            if let Some(el) = app.design.elem_mut(id) {
                el.src = Some(src.clone());
                el.text = src.clone();
            }
            app.dirty = true;
        }
    }

    // instance
    if e.kind == ElementKind::Instance {
        ui.add_space(6.0);
        ui.label(RichText::new("Instance").strong().color(app.theme.text));
        let comp_name = e
            .component
            .as_ref()
            .and_then(|c| app.design.component(c).map(|c| c.name.clone()))
            .unwrap_or_else(|| "missing component".into());
        ui.label(format!("Component: {comp_name}"));
        if ui.button("Detach into editable group").clicked() {
            app.detach_instance();
        }
    }

    // animations targeting this element
    ui.add_space(6.0);
    ui.label(RichText::new("Animations").strong().color(app.theme.text));
    let anims: Vec<String> = app
        .design
        .animations
        .iter()
        .filter(|a| a.target == id)
        .map(|a| a.id.clone())
        .collect();
    for aid in anims {
        let a = app.design.animation(&aid).cloned();
        if let Some(a) = a {
            ui.label(
                RichText::new(format!("{} - {}ms {}", a.name, a.duration() as i32, a.token))
                    .color(app.theme.text),
            );
        }
    }
    if ui.button("Add animation to this element").clicked() {
        app.add_animation(id.to_string());
    }
}

// ── color combo ─────────────────────────────────────────────────────────

fn color_combo(
    ui: &mut egui::Ui,
    cref: &mut ColorRef,
    scheme: Scheme,
    dark: bool,
) {
    let mut popup_open = false;
    ui.horizontal(|ui| {
        // swatch
        match cref.resolve(scheme, dark) {
            Some(c) => {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, 3.0, c);
            }
            None => {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                ui.painter().rect_stroke(
                    rect,
                    3.0,
                    egui::Stroke::new(1.0, ui.visuals().weak_text_color()),
                    egui::StrokeKind::Middle,
                );
            }
        }
        let label = match cref {
            ColorRef::None => "none".to_string(),
            ColorRef::Role(r) => r.clone(),
            ColorRef::Hex(c) => format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b()),
        };
        popup_open = ui
            .button(label)
            .clicked();
    });
    if popup_open {
        ui.menu_button("color", |ui| {
            if ui.button("none (transparent)").clicked() {
                *cref = ColorRef::None;
            }
            ui.separator();
            for group in [
                ("Primary", ["primary", "on_primary", "primary_container", "on_primary_container"].as_slice()),
                ("Secondary", ["secondary", "on_secondary", "secondary_container", "on_secondary_container"].as_slice()),
                ("Tertiary", ["tertiary", "on_tertiary", "tertiary_container", "on_tertiary_container"].as_slice()),
                ("Error", ["error", "on_error", "error_container", "on_error_container"].as_slice()),
                ("Surfaces", ["surface", "on_surface", "surface_variant", "on_surface_variant", "surface_container_low", "surface_container", "surface_container_high", "surface_container_highest"].as_slice()),
                ("Outline", ["outline", "outline_variant"].as_slice()),
                ("Inverse", ["inverse_surface", "inverse_on_surface", "inverse_primary"].as_slice()),
            ] {
                ui.label(RichText::new(group.0).weak().small());
                ui.horizontal(|ui| {
                    for role in group.1 {
                        if let Some(c) = crate::color::resolve_role(role, scheme, dark) {
                            let (rect, resp) =
                                ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::click());
                            ui.painter().rect_filled(rect, 3.0, c);
                            if resp.clicked() {
                                *cref = ColorRef::role(role);
                            }
                        }
                    }
                });
            }
            ui.separator();
            ui.label("Custom hex");
            let mut hex = match cref {
                ColorRef::Hex(c) => format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b()),
                _ => "#6750a4".to_string(),
            };
            let changed = ui
                .add(egui::TextEdit::singleline(&mut hex).desired_width(80.0))
                .changed();
            if changed {
                *cref = ColorRef::parse(&hex);
            }
        });
    }
}

// ── XML tab ──────────────────────────────────────────────────────────────

fn xml_tab(app: &mut DesignerApp, ui: &mut egui::Ui) {
    if app.selection.len() == 1 {
        if let Some(e) = app.design.elem(&app.selection[0]) {
            let xml = crate::xml::element_to_xml(e, &app.design);
            ui.label(
                RichText::new(format!("{} - XML", e.id)).strong().color(app.theme.text),
            );
            ui.add_space(4.0);
            ui.add(
                egui::TextEdit::multiline(&mut xml.clone())
                    .font(egui::TextStyle::Monospace)
                    .desired_rows(14)
                    .desired_width(ui.available_width())
                    .interactive(false),
            );
            ui.add_space(4.0);
            if ui.button("Copy to clipboard").clicked() {
                ui.output_mut(|o| o.commands.push(egui::OutputCommand::CopyText(xml.clone())));
                app.status = "Selection XML copied".into();
            }
        }
        return;
    }
    let xml = crate::xml::save_fxd(&app.design);
    ui.label(RichText::new("Document XML").strong().color(app.theme.text));
    ui.add_space(4.0);
    ui.add(
        egui::TextEdit::multiline(&mut xml.clone())
            .font(egui::TextStyle::Monospace)
            .desired_rows(14)
            .desired_width(ui.available_width())
            .interactive(false),
    );
    ui.add_space(4.0);
    if ui.button("Copy to clipboard").clicked() {
        ui.output_mut(|o| o.commands.push(egui::OutputCommand::CopyText(xml)));
        app.status = "Document XML copied".into();
    }
}
