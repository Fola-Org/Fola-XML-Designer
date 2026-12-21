//! Bottom panel: the animation timeline - the document's `<Animate>` entries,
//! their motion tokens, and playback transport (FolaMC-style from:to spans).

use egui::{Color32, Pos2, RichText, Ui, Vec2};

use crate::animation::{AnimProp, Animation, Trigger};
use crate::app::DesignerApp;
use crate::motion::sample_bezier;

pub fn show(app: &mut DesignerApp, ui: &mut Ui) {
    egui::Panel::bottom("timeline")
        .resizable(true)
        .default_size(190.0)
        .min_size(140.0)
        .frame(egui::Frame::new().fill(app.theme.panel_bg).inner_margin(egui::Margin::symmetric(16, 10)))
        .show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Animations")
                        .strong()
                        .color(app.theme.text),
                );
                let playing = app.playback.is_some();
                if ui
                    .add(egui::Button::new(if playing { "Pause" } else { "Play all" }).selected(playing))
                    .clicked()
                {
                    app.queue(if playing {
                        crate::app::Command::Stop
                    } else {
                        crate::app::Command::PlayAll
                    });
                }
                ui.separator();
                if app.selection.len() == 1 {
                    if ui.button("+ New for selection").clicked() {
                        if let Some(id) = app.selection[0].clone().into() {
                            app.add_animation(id);
                        }
                    }
                } else {
                    ui.label(
                        RichText::new("select one element to add an animation")
                            .weak()
                            .small(),
                    );
                }
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("timeline_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if app.design.animations.is_empty() {
                        ui.label(
                            RichText::new(
                                "No animations yet. Select an element and add one - it saves to \
                                 the XML as <Animate target=... token=... opacity=\"0:1\"/>",
                            )
                            .weak()
                            .small(),
                        );
                        return;
                    }
                    let anims = app.design.animations.clone();
                    for mut a in anims {
                        animation_row(app, ui, &mut a);
                    }
                });
        });
}

fn animation_row(app: &mut DesignerApp, ui: &mut egui::Ui, a: &mut Animation) {
    let selected = app.selected_animation.as_deref() == Some(a.id.as_str());
    let col = if selected {
        Color32::from_rgba_unmultiplied(0x53, 0x8b, 0xff, 40)
    } else {
        Color32::TRANSPARENT
    };
    let header = ui.horizontal(|ui| {
        let name_resp = ui
            .add(
                egui::Button::new(
                    RichText::new(if a.enabled {
                        format!("▶ {}", a.name)
                    } else {
                        format!("⏸ {}", a.name)
                    })
                    .color(app.theme.text),
                )
                .fill(col),
            )
            .clicked();
        if name_resp {
            app.selected_animation = Some(a.id.clone());
        }
        ui.label(
            RichText::new(format!("-> {}", a.target)).weak().small(),
        );
        ui.separator();
        // trigger
        let mut trigger = a.trigger;
        egui::ComboBox::from_id_salt(("trigger", a.id.as_str()))
            .selected_text(trigger.as_str())
            .show_ui(ui, |ui| {
                for t in Trigger::ALL {
                    if ui.button(t.as_str()).clicked() {
                        trigger = t;
                    }
                }
            });
        if trigger != a.trigger {
            app.push_undo();
            if let Some(x) = app.design.animation_mut(&a.id) {
                x.trigger = trigger;
            }
            app.dirty = true;
        }
        // token
        let mut token = a.token.clone();
        egui::ComboBox::from_id_salt(("token", a.id.as_str()))
            .selected_text(token.as_str())
            .show_ui(ui, |ui| {
                for (name, tok) in app.design.motion.clone() {
                    let _ = tok;
                    if ui.button(name.as_str()).clicked() {
                        token = name;
                    }
                }
            });
        if token != a.token {
            app.push_undo();
            if let Some(x) = app.design.animation_mut(&a.id) {
                x.token = token;
            }
            app.dirty = true;
        }
        // duration + delay
        let mut duration = a.duration_ms.unwrap_or_else(|| a.token_def().duration_ms);
        let dur = egui::DragValue::new(&mut duration)
            .range(50.0..=20000.0)
            .speed(10.0)
            .suffix("ms");
        let dur_changed = ui.add(dur).changed();
        let mut delay = a.delay_ms;
        let del = egui::DragValue::new(&mut delay)
            .range(0.0..=10000.0)
            .speed(10.0)
            .prefix("delay ")
            .suffix("ms");
        let del_changed = ui.add(del).changed();
        if dur_changed || del_changed {
            app.push_undo();
            if let Some(x) = app.design.animation_mut(&a.id) {
                if dur_changed {
                    x.duration_ms = Some(duration);
                }
                x.delay_ms = delay;
            }
            app.dirty = true;
        }
        // enable + delete
        let mut enabled = a.enabled;
        if ui.checkbox(&mut enabled, "").changed() {
            app.push_undo();
            if let Some(x) = app.design.animation_mut(&a.id) {
                x.enabled = enabled;
            }
            app.dirty = true;
        }
        if ui.small_button("Delete").clicked() {
            let id = a.id.clone();
            app.delete_animation(&id);
        }
    });
    let _ = header;

    if !selected {
        return;
    }

    // span editors + the curve preview
    ui.indent("anim_body", |ui| {
        let props: Vec<(AnimProp, f32, f32)> = a.spans.clone();
        for (prop, from, to) in props {
            ui.horizontal(|ui| {
                ui.label(RichText::new(prop.xml_name()).small().color(app.theme.faint_text));
                let mut f = from;
                let mut t = to;
                let fw = egui::DragValue::new(&mut f).speed(0.05);
                let tw = egui::DragValue::new(&mut t).speed(0.05);
                let fch = ui.add(fw).changed();
                let tch = ui.add(tw).changed();
                ui.label(RichText::new("to").weak().small());
                if fch || tch {
                    app.push_undo();
                    if let Some(x) = app.design.animation_mut(&a.id) {
                        for slot in x.spans.iter_mut() {
                            if slot.0 == prop {
                                slot.1 = f;
                                slot.2 = t;
                            }
                        }
                    }
                    app.dirty = true;
                }
                if ui.small_button("remove").clicked() {
                    app.push_undo();
                    if let Some(x) = app.design.animation_mut(&a.id) {
                        x.spans.retain(|s| s.0 != prop);
                    }
                    app.dirty = true;
                }
            });
        }
        // add a span
        ui.menu_button("+ animate property", |ui| {
            for prop in AnimProp::ALL {
                let has = a.spans.iter().any(|s| s.0 == prop);
                if !has && ui.button(prop.xml_name()).clicked() {
                    let (elem_w, elem_h) = match app.design.elem(&a.target) {
                        Some(e) => (e.w, e.h),
                        None => (100.0, 100.0),
                    };
                    app.push_undo();
                    if let Some(x) = app.design.animation_mut(&a.id) {
                        let default = match prop {
                            AnimProp::Opacity => (0.0, 1.0),
                            AnimProp::Scale => (1.0, 1.2),
                            AnimProp::Rotation => (0.0, 180.0),
                            AnimProp::Radius => (0.0, 28.0),
                            AnimProp::Width => (elem_w, elem_w.max(1.0) * 2.0),
                            AnimProp::Height => (elem_h, elem_h.max(1.0) * 2.0),
                            _ => (0.0, 24.0),
                        };
                        x.spans.push((prop, default.0, default.1));
                    }
                    app.dirty = true;
                }
            }
        });
        curve_preview(ui, a);
    });
}

/// Draw the animation's easing curve (overshoot and all).
fn curve_preview(ui: &mut egui::Ui, a: &Animation) {
    let size = Vec2::new(ui.available_width().min(320.0), 64.0);
    let (rect, _resp) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter();
    let inner = rect.shrink(4.0);
    // frame
    painter.rect_stroke(inner, 4.0, egui::Stroke::new(1.0, Color32::from_gray(70)), egui::StrokeKind::Middle);
    // baseline + endline
    painter.line_segment(
        [Pos2::new(inner.left(), inner.bottom()), Pos2::new(inner.right(), inner.bottom())],
        egui::Stroke::new(1.0, Color32::from_gray(70)),
    );
    painter.line_segment(
        [Pos2::new(inner.left(), inner.top()), Pos2::new(inner.right(), inner.top())],
        egui::Stroke::new(0.5, Color32::from_gray(70)),
    );
    let bz = a.bezier();
    let width = inner.width();
    let height = inner.height();
    let mut pts = Vec::with_capacity(48);
    for i in 0..=48 {
        let t = i as f32 / 48.0;
        let v = sample_bezier(bz, t).clamp(-0.25, 1.4);
        pts.push(Pos2::new(
            inner.left() + t * width,
            inner.bottom() - v * height,
        ));
    }
    let accent = Color32::from_rgb(0xd0, 0xbc, 0xff);
    painter.add(egui::Shape::line(pts, egui::Stroke::new(1.5, accent)));
    painter.text(
        Pos2::new(inner.left() + 4.0, inner.top() + 2.0),
        egui::Align2::LEFT_TOP,
        format!(
            "easing {} ({:.2}, {:.2}, {:.2}, {:.2})",
            a.token, bz[0], bz[1], bz[2], bz[3]
        ),
        egui::FontId::proportional(9.5),
        Color32::from_gray(140),
    );
}
