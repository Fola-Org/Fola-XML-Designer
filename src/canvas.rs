//! The canvas: a Figma-style pan/zoom design surface where the XML document
//! is edited directly - draw shapes, pull components in, drag with smart
//! alignment guides (cross + line at centers), resize, and play animations.

use std::collections::HashMap;

use egui::{Color32, Context, Painter, Pos2, Rect, Response, Sense, Vec2};

use crate::app::DesignerApp;
use crate::color::with_alpha;
use crate::document::Design;
use crate::element::{AlignH, AlignV, Element, ElementKind};
use crate::guides::{CROSS_HALF_LEN, Guide, SnapResult, compute_snap};
use crate::library;
use crate::shapes::{
    burst_outline, cookie_outline, ear_clip, is_convex, polygon_outline, rotate_point,
    squircle_outline, star_outline,
};

/// Shape kinds whose outlines are simple radial rings: a center fan fills
/// them cleanly, avoiding crossing ear-clip diagonals.
fn is_radial_shape(kind: ElementKind) -> bool {
    matches!(kind, ElementKind::Cookie | ElementKind::Burst)
}

/// Selection blue (the Figma family of canvas accents).
const SEL: Color32 = Color32::from_rgb(0x53, 0x8b, 0xff);
/// Smart-guide red.
const GUIDE: Color32 = Color32::from_rgb(0xf2, 0x4e, 0x1e);
/// Artboard label tint.
const ARTBOARD_TINT: Color32 = Color32::from_rgb(0x9e, 0x9e, 0x9e);

pub const MIN_ZOOM: f32 = 0.05;
pub const MAX_ZOOM: f32 = 8.0;

/// The active tool.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Move,
    Hand,
    Rect,
    Ellipse,
    Text,
    Line,
}

impl Tool {
    pub fn label(self) -> &'static str {
        match self {
            Tool::Move => "Move",
            Tool::Hand => "Hand",
            Tool::Rect => "Rect",
            Tool::Ellipse => "Ellipse",
            Tool::Text => "Text",
            Tool::Line => "Line",
        }
    }
}

/// A resize handle around the selection.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Handle {
    NW,
    N,
    NE,
    E,
    SE,
    S,
    SW,
    W,
}

impl Handle {
    pub const ALL: [Handle; 8] = [
        Handle::NW,
        Handle::N,
        Handle::NE,
        Handle::E,
        Handle::SE,
        Handle::S,
        Handle::SW,
        Handle::W,
    ];

    fn anchor(self, r: Rect) -> Pos2 {
        match self {
            Handle::NW => r.left_top(),
            Handle::N => Pos2::new(r.center().x, r.top()),
            Handle::NE => r.right_top(),
            Handle::E => Pos2::new(r.right(), r.center().y),
            Handle::SE => r.right_bottom(),
            Handle::S => Pos2::new(r.center().x, r.bottom()),
            Handle::SW => Pos2::new(r.left(), r.bottom()),
            Handle::W => Pos2::new(r.left(), r.center().y),
        }
    }

    /// (move_left, move_top, resize_w, resize_h)
    fn affects(self) -> (bool, bool, bool, bool) {
        match self {
            Handle::NW => (true, true, true, true),
            Handle::N => (false, true, false, true),
            Handle::NE => (false, true, true, true),
            Handle::E => (false, false, true, false),
            Handle::SE => (false, false, true, true),
            Handle::S => (false, false, false, true),
            Handle::SW => (true, false, true, true),
            Handle::W => (true, false, true, false),
        }
    }
}

/// What an in-progress pointer drag is doing.
pub enum DragKind {
    Pan {
        last: Pos2,
    },
    Move {
        origins: Vec<(String, Pos2)>,
        bbox: Rect,
        start_screen: Pos2,
    },
    Resize {
        id: String,
        handle: Handle,
        start: Rect,
        parent_pos: Pos2,
        start_screen: Pos2,
        /// Original local geometry of every descendant of a Group:
        /// `(id, x, y, w, h)`. Keeping a snapshot makes each drag frame scale
        /// from the original values instead of compounding on itself.
        children: Vec<(String, f32, f32, f32, f32)>,
    },
    Draw {
        kind: ElementKind,
        start: Pos2,
    },
    Marquee {
        start: Pos2,
    },
}

type ResizeChild = (String, f32, f32, f32, f32);

/// Snapshot every descendant of `group_id` in its original local geometry.
fn resize_child_snapshot(design: &Design, group_id: &str) -> Vec<ResizeChild> {
    design
        .descendants(group_id)
        .into_iter()
        .filter_map(|id| {
            design
                .elem(&id)
                .map(|e| (id, e.x, e.y, e.w, e.h))
        })
        .collect()
}

/// Apply one group resize to all of its descendants, using the snapshot so
/// repeated drag frames never scale an already-scaled child again.
fn apply_group_child_scale(design: &mut Design, children: &[ResizeChild], sx: f32, sy: f32) {
    for (id, x, y, w, h) in children {
        if let Some(e) = design.elem_mut(id) {
            e.x = *x * sx;
            e.y = *y * sy;
            e.w = (*w * sx).max(1.0);
            e.h = (*h * sy).max(1.0);
        }
    }
}

/// Pending component drop from the library.
#[derive(Clone, Debug, PartialEq)]
pub enum Placement {
    Library(usize),
    Component(String),
}

/// Paint-only view of animated properties for one element id.
pub type AnimOverrides = HashMap<String, Vec<(AnimProp, f32)>>;

use crate::animation::AnimProp;

/// Everything the element painter needs.
pub struct PaintCtx<'a> {
    pub design: &'a Design,
    pub zoom: f32,
    pub origin: Pos2,
    pub pan: Vec2,
    pub painter: &'a Painter,
    pub egui_ctx: &'a Context,
    pub images: &'a mut HashMap<String, Option<egui::TextureHandle>>,
    pub overrides: Option<&'a AnimOverrides>,
}

impl<'a> PaintCtx<'a> {
    pub fn to_screen(&self, p: Pos2) -> Pos2 {
        self.origin + (p.to_vec2() * self.zoom) + self.pan
    }

    pub fn to_screen_rect(&self, r: Rect) -> Rect {
        Rect::from_min_max(self.to_screen(r.min), self.to_screen(r.max))
    }
}

/// A read-only snapshot of app state the painter needs (avoids borrow knots).
struct CanvasView {
    selection: Vec<String>,
    marquee: Option<Rect>,
    draft: Option<(ElementKind, Pos2, Pos2)>,
    placement: Option<Placement>,
    last_snap: Option<(Vec<Guide>, Vec<Pos2>)>,
    show_grid: bool,
    playing_ms: f32,
    playing: bool,
}

/// Show the canvas panel.
pub fn show(app: &mut DesignerApp, ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let panel = egui::CentralPanel::default().frame(egui::Frame {
        fill: app.theme.canvas_bg,
        ..Default::default()
    });
    panel.show(ui, |ui| {
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        app.canvas_size = Some(resp.rect.size());

        handle_input(app, &resp, &ctx);

        let view = CanvasView {
            selection: app.selection.clone(),
            marquee: app.canvas.marquee,
            draft: app.canvas.draft,
            placement: app.placement.clone(),
            last_snap: app.canvas.last_snap.clone(),
            show_grid: app.canvas.show_grid,
            playing_ms: app
                .playback
                .as_ref()
                .map(|p| p.elapsed_ms())
                .unwrap_or_default(),
            playing: app.playback.is_some(),
        };

        let mut pctx = PaintCtx {
            design: &app.design,
            zoom: app.canvas.zoom,
            origin: resp.rect.min,
            pan: app.canvas.pan,
            painter: &painter,
            egui_ctx: &ctx,
            images: &mut app.images,
            overrides: app.anim_overrides.as_ref(),
        };
        paint_canvas(&mut pctx, &resp, &view, app.canvas.snap_enabled);
    });
}

/// Zoom keeping the world point under `anchor` (screen) fixed.
pub fn zoom_at(app: &mut DesignerApp, canvas_origin: Pos2, anchor_screen: Pos2, factor: f32) {
    let old_zoom = app.canvas.zoom;
    let new_zoom = (old_zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
    if (new_zoom - old_zoom).abs() < 1e-9 {
        return;
    }
    let world = ((anchor_screen - canvas_origin - app.canvas.pan) / old_zoom).to_pos2();
    app.canvas.zoom = new_zoom;
    app.canvas.pan = anchor_screen - canvas_origin - world.to_vec2() * new_zoom;
}

// ── input ────────────────────────────────────────────────────────────────

fn handle_input(app: &mut DesignerApp, resp: &Response, ctx: &egui::Context) {
    // Wheel, like other design tools:
    //   Ctrl (or Cmd) + scroll -> zoom in/out toward the cursor
    //   scroll                  -> pan the canvas (Shift = horizontal)
    //   pinch gesture           -> zoom (trackpads)
    //
    // egui diverts ctrl+scroll out of `smooth_scroll_delta` (where it scales
    // by egui's own scroll_zoom_speed), so zoom reads the raw wheel events
    // and scales them per unit: one Line notch ~= 15% zoom, high-resolution
    // Point deltas are normalized. Pinch gestures arrive as `Event::Zoom`.
    let hovered = resp.hovered();
    let smooth_scroll = ctx.input(|i| i.smooth_scroll_delta);
    let mut zoom = 1.0f32;
    ctx.input(|i| {
        for event in &i.events {
            match event {
                egui::Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                    ..
                } if modifiers.ctrl || modifiers.mac_cmd => {
                    let notches = match unit {
                        egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => delta.y,
                        egui::MouseWheelUnit::Point => delta.y / 40.0,
                    };
                    zoom *= 1.15f32.powf(notches);
                }
                egui::Event::Zoom(factor) => {
                    zoom *= *factor;
                }
                _ => {}
            }
        }
    });
    if zoom != 1.0 && hovered {
        let anchor = resp
            .interact_pointer_pos()
            .or_else(|| ctx.pointer_interact_pos())
            .unwrap_or_else(|| resp.rect.center());
        zoom_at(app, resp.rect.min, anchor, zoom);
    } else if smooth_scroll != Vec2::ZERO && hovered {
        let shift = ctx.input(|i| i.modifiers.shift);
        let pan = if shift {
            Vec2::new(-smooth_scroll.y, 0.0)
        } else {
            Vec2::new(-smooth_scroll.x, -smooth_scroll.y)
        };
        app.canvas.pan += pan;
    }

    let space = ctx.input(|i| i.keys_down.contains(&egui::Key::Space));

    // snapshot for coordinate conversion (pan/zoom stay fixed within a frame)
    let origin = resp.rect.min;
    let pan = app.canvas.pan;
    let zoom = app.canvas.zoom;
    let to_world = move |p: Pos2| ((p - origin - pan) / zoom).to_pos2();

    match app.canvas.drag.take() {
        Some(DragKind::Pan { mut last }) => {
            if let Some(cur) = resp.interact_pointer_pos() {
                app.canvas.pan += cur - last;
                last = cur;
            }
            let still = resp.dragged_by(egui::PointerButton::Middle)
                || (resp.dragged_by(egui::PointerButton::Primary) && space);
            if still {
                app.canvas.drag = Some(DragKind::Pan { last });
            }
        }
        Some(DragKind::Move {
            origins,
            bbox,
            start_screen,
        }) => {
            if let Some(cur) = resp.interact_pointer_pos() {
                let raw = to_world(cur) - to_world(start_screen);
                let mut snap = SnapResult::default();
                if app.canvas.snap_enabled {
                    let excluded: Vec<String> = app
                        .selection
                        .iter()
                        .flat_map(|s| {
                            let mut all = vec![s.clone()];
                            all.extend(app.design.descendants(s));
                            all
                        })
                        .collect();
                    let others: Vec<Rect> = app
                        .design
                        .elements
                        .iter()
                        .filter(|e| !excluded.contains(&e.id))
                        .map(|e| app.design.abs_rect(e))
                        .collect();
                    snap = compute_snap(
                        bbox,
                        raw,
                        app.design.artboard.rect(),
                        &others,
                        8.0 / app.canvas.zoom,
                    );
                }
                let delta = raw + Vec2::new(snap.dx, snap.dy);
                for (id, o) in &origins {
                    if let Some(e) = app.design.elem_mut(id) {
                        e.x = o.x + delta.x;
                        e.y = o.y + delta.y;
                    }
                }
                if app.canvas.snap_enabled {
                    app.canvas.last_snap = Some((snap.guides, snap.crosses));
                }
                app.dirty = true;
            }
            if !resp.dragged_by(egui::PointerButton::Primary) {
                app.canvas.last_snap = None;
            } else {
                app.canvas.drag = Some(DragKind::Move {
                    origins,
                    bbox,
                    start_screen,
                });
            }
        }
        Some(DragKind::Resize {
            id,
            handle,
            start,
            parent_pos,
            start_screen,
            children,
        }) => {
            if let Some(cur) = resp.interact_pointer_pos() {
                let drag = to_world(cur) - to_world(start_screen);
                let (ml, mt, rw, rh) = handle.affects();
                let mut left = start.left();
                let mut top = start.top();
                let mut right = start.right();
                let mut bottom = start.bottom();
                if ml {
                    left = (left + drag.x).min(right - 2.0);
                }
                if mt {
                    top = (top + drag.y).min(bottom - 2.0);
                }
                if rw {
                    right = (right + drag.x).max(left + 2.0);
                }
                if rh {
                    bottom = (bottom + drag.y).max(top + 2.0);
                }
                let new_rect = Rect::from_min_max(Pos2::new(left, top), Pos2::new(right, bottom));
                let old_w = start.width().max(1.0);
                let old_h = start.height().max(1.0);
                let scale_x = new_rect.width().max(1.0) / old_w;
                let scale_y = new_rect.height().max(1.0) / old_h;
                if let Some(e) = app.design.elem_mut(&id) {
                    e.x = new_rect.left() - parent_pos.x;
                    e.y = new_rect.top() - parent_pos.y;
                    e.w = new_rect.width();
                    e.h = new_rect.height();
                }
                // A Group's children are stored in the group's local space, so
                // scaling their x/y/w/h by the same factors keeps every
                // descendant visually locked to the resized frame.
                apply_group_child_scale(&mut app.design, &children, scale_x, scale_y);
                app.dirty = true;
            }
            if resp.dragged_by(egui::PointerButton::Primary) {
                app.canvas.drag = Some(DragKind::Resize {
                    id,
                    handle,
                    start,
                    parent_pos,
                    start_screen,
                    children,
                });
            }
        }
        Some(DragKind::Draw { kind, start }) => {
            if let Some(cur) = resp.interact_pointer_pos() {
                app.canvas.draft = Some((kind, start, to_world(cur)));
            }
            if resp.dragged_by(egui::PointerButton::Primary) {
                app.canvas.drag = Some(DragKind::Draw { kind, start });
            } else if let Some((kind, a, b)) = app.canvas.draft.take() {
                commit_draw(app, kind, a, b);
                app.canvas.tool = Tool::Move;
            }
        }
        Some(DragKind::Marquee { start }) => {
            if let Some(cur) = resp.interact_pointer_pos() {
                app.canvas.marquee = Some(Rect::from_two_pos(start, to_world(cur)));
            }
            if resp.dragged_by(egui::PointerButton::Primary) {
                app.canvas.drag = Some(DragKind::Marquee { start });
            } else if let Some(mar) = app.canvas.marquee.take() {
                if mar.width() > 3.0 || mar.height() > 3.0 {
                    // a marquee selects every top-level element it intersects
                    let hits: Vec<String> = app
                        .design
                        .elements
                        .iter()
                        .filter(|e| e.parent.is_none() && app.design.abs_rect(e).intersects(mar))
                        .map(|e| e.id.clone())
                        .collect();
                    app.selection = hits;
                } else if !ctx.input(|i| i.modifiers.shift) {
                    app.selection.clear();
                }
            }
        }
        None => {
            if resp.drag_started_by(egui::PointerButton::Middle)
                || (resp.drag_started_by(egui::PointerButton::Primary) && space)
                || (app.canvas.tool == Tool::Hand
                    && resp.drag_started_by(egui::PointerButton::Primary))
            {
                let last = resp.interact_pointer_pos().unwrap_or_default();
                app.canvas.drag = Some(DragKind::Pan { last });
            } else if let Some(world) = resp.interact_pointer_pos().map(to_world) {
                on_canvas_pointer(app, resp, ctx, world);
            }
        }
    }
}

fn commit_draw(app: &mut DesignerApp, kind: ElementKind, a: Pos2, b: Pos2) {
    let rect = Rect::from_two_pos(a, b);
    let mut e = Element::new(kind);
    if rect.width() < 3.0 && rect.height() < 3.0 {
        // a click places a default-size shape
        e.x = a.x;
        e.y = a.y;
    } else {
        e.x = rect.left();
        e.y = rect.top();
        e.w = rect.width().max(1.0);
        e.h = rect.height().max(1.0);
        if kind == ElementKind::Ellipse {
            let size = e.w.max(e.h);
            e.w = size;
            e.h = size;
        }
    }
    app.push_undo();
    let id = app.design.add(e, None);
    app.selection = vec![id];
    app.dirty = true;
}

fn on_canvas_pointer(app: &mut DesignerApp, resp: &Response, ctx: &egui::Context, world: Pos2) {
    let tool = app.canvas.tool;

    // placement mode: drop the armed component and exit
    if app.placement.is_some() {
        if resp.drag_started_by(egui::PointerButton::Primary)
            || resp.clicked_by(egui::PointerButton::Primary)
        {
            app.drop_placement(world);
        } else if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            app.placement = None;
        }
        return;
    }

    match tool {
        Tool::Hand => {}
        Tool::Rect | Tool::Ellipse | Tool::Line => {
            if resp.drag_started_by(egui::PointerButton::Primary) {
                let kind = match tool {
                    Tool::Ellipse => ElementKind::Ellipse,
                    Tool::Line => ElementKind::Line,
                    _ => ElementKind::Rect,
                };
                app.canvas.drag = Some(DragKind::Draw { kind, start: world });
            }
        }
        Tool::Text => {
            if resp.clicked_by(egui::PointerButton::Primary) {
                let mut e = Element::new(ElementKind::Text);
                e.x = world.x;
                e.y = world.y;
                app.push_undo();
                let id = app.design.add(e, None);
                app.selection = vec![id];
                app.canvas.tool = Tool::Move;
                app.dirty = true;
            }
        }
        Tool::Move => {
            // resize handles first (single selection)
            if app.selection.len() == 1 {
                let id = app.selection[0].clone();
                let zoom = app.canvas.zoom;
                let handles = match app.design.elem(&id) {
                    Some(e) => element_handles(app.design.abs_rect(e), zoom),
                    None => Vec::new(),
                };
                for (h, hrect) in handles {
                    if hrect.contains(world) {
                        if resp.drag_started_by(egui::PointerButton::Primary) {
                            let start = app
                                .design
                                .elem(&id)
                                .map(|e| app.design.abs_rect(e))
                                .unwrap_or(egui::Rect::ZERO);
                            let parent_pos = app
                                .design
                                .elem(&id)
                                .and_then(|e| e.parent.clone())
                                .map(|p| app.design.abs_pos(&p))
                                .unwrap_or_default();
                            let start_screen = resp.interact_pointer_pos().unwrap_or_default();
                            let children = if app
                                .design
                                .elem(&id)
                                .map_or(false, |e| e.kind == ElementKind::Group)
                            {
                                resize_child_snapshot(&app.design, &id)
                            } else {
                                Vec::new()
                            };
                            app.push_undo();
                            app.canvas.drag = Some(DragKind::Resize {
                                id,
                                handle: h,
                                start,
                                parent_pos,
                                start_screen,
                                children,
                            });
                        }
                        return;
                    }
                }
            }

            let hit = app.design.hit_test(world);
            let primary = resp.drag_started_by(egui::PointerButton::Primary)
                || resp.clicked_by(egui::PointerButton::Primary);
            if primary {
                match hit {
                    Some(leaf) => {
                        let target = if resp.double_clicked() {
                            leaf
                        } else {
                            app.design.outer_group(&leaf).unwrap_or(leaf)
                        };
                        let shift = ctx.input(|i| i.modifiers.shift);
                        if shift {
                            if let Some(pos) = app.selection.iter().position(|s| *s == target) {
                                app.selection.remove(pos);
                            } else {
                                app.selection.push(target);
                            }
                        } else if !app.selection.contains(&target) {
                            app.selection = vec![target];
                        }
                        let origins: Vec<(String, Pos2)> = app
                            .selection
                            .iter()
                            .filter_map(|id| {
                                app.design
                                    .elem(id)
                                    .map(|e| (e.id.clone(), Pos2::new(e.x, e.y)))
                            })
                            .collect();
                        let bbox = app
                            .design
                            .selection_bbox(&app.selection)
                            .unwrap_or(egui::Rect::ZERO);
                        if resp.drag_started_by(egui::PointerButton::Primary) && !origins.is_empty()
                        {
                            let start_screen = resp.interact_pointer_pos().unwrap_or_default();
                            app.push_undo();
                            app.canvas.drag = Some(DragKind::Move {
                                origins,
                                bbox,
                                start_screen,
                            });
                        }
                    }
                    None => {
                        if resp.drag_started_by(egui::PointerButton::Primary) {
                            if !ctx.input(|i| i.modifiers.shift) {
                                app.selection.clear();
                            }
                            app.canvas.drag = Some(DragKind::Marquee { start: world });
                        }
                    }
                }
            }
        }
    }
}

/// World-space handle grab areas for an absolute element rect.
pub fn element_handles(rect: Rect, zoom: f32) -> Vec<(Handle, Rect)> {
    let pad = 5.0 / zoom;
    Handle::ALL
        .iter()
        .copied()
        .map(|h| {
            (
                h,
                Rect::from_center_size(h.anchor(rect), Vec2::splat(pad * 2.0)),
            )
        })
        .collect()
}

// ── painting ─────────────────────────────────────────────────────────────

fn paint_canvas(p: &mut PaintCtx, resp: &Response, view: &CanvasView, _snap: bool) {
    let artboard = p.design.artboard.rect();
    let screen_ab = p.to_screen_rect(artboard);

    // page backdrop + label
    if let Some(bg) = p.design.resolve(&p.design.artboard.background) {
        let radius = if p.design.artboard.radius < 0.0 {
            (screen_ab.width().min(screen_ab.height()) * 0.5).min(60.0)
        } else {
            p.design.artboard.radius * p.zoom
        };
        p.painter.rect_filled(screen_ab, radius, bg);
        p.painter.rect_stroke(
            screen_ab,
            radius,
            egui::Stroke::new(1.0, with_alpha(ARTBOARD_TINT, 0.35)),
            egui::StrokeKind::Middle,
        );
    }
    p.painter.text(
        screen_ab.left_top() + Vec2::new(0.0, -18.0),
        egui::Align2::LEFT_BOTTOM,
        format!(
            "{}   {} x {}",
            p.design.name,
            artboard.width() as i32,
            artboard.height() as i32
        ),
        egui::FontId::proportional(12.5),
        ARTBOARD_TINT,
    );

    if view.show_grid {
        paint_grid(p, screen_ab);
    }

    // elements (z ascending)
    let roots: Vec<String> = p
        .design
        .children_of(None)
        .iter()
        .map(|e| e.id.clone())
        .collect();
    for id in roots {
        if let Some(e) = p.design.elem(&id) {
            paint_element(p, e, Pos2::ZERO, 1.0);
        }
    }

    // in-progress shape draft
    if let Some((kind, a, b)) = view.draft {
        let r = p.to_screen_rect(Rect::from_two_pos(a, b));
        let draft_stroke = egui::Stroke::new(1.0, SEL);
        match kind {
            ElementKind::Ellipse => {
                p.painter
                    .circle_stroke(r.center(), r.width().min(r.height()) * 0.5, draft_stroke);
            }
            _ => {
                p.painter
                    .rect_stroke(r, 0.0, draft_stroke, egui::StrokeKind::Middle);
            }
        }
    }

    // marquee
    if let Some(mar) = view.marquee {
        let r = p.to_screen_rect(mar);
        p.painter.rect_filled(r, 0.0, with_alpha(SEL, 0.08));
        p.painter.rect_stroke(
            r,
            0.0,
            egui::Stroke::new(1.0, SEL),
            egui::StrokeKind::Middle,
        );
    }

    // selection overlays
    for id in &view.selection {
        if let Some(e) = p.design.elem(id) {
            let r = p.to_screen_rect(p.design.abs_rect(e));
            let stroke = egui::Stroke::new(1.5, SEL);
            match e.kind {
                ElementKind::Ellipse => {
                    p.painter.circle_stroke(
                        r.center(),
                        r.width().min(r.height()) * 0.5 + 1.0,
                        stroke,
                    );
                }
                _ => {
                    p.painter
                        .rect_stroke(r, 1.0, stroke, egui::StrokeKind::Middle);
                }
            }
        }
    }
    if view.selection.len() == 1 {
        let id = &view.selection[0];
        if let Some(e) = p.design.elem(id) {
            let abs = p.design.abs_rect(e);
            for (_, hrect) in element_handles(abs, p.zoom) {
                let center = p.to_screen(hrect.center());
                let square = Rect::from_center_size(center, Vec2::splat(8.0));
                p.painter.rect_filled(square, 2.0, Color32::WHITE);
                p.painter.rect_stroke(
                    square,
                    2.0,
                    egui::Stroke::new(1.0, SEL),
                    egui::StrokeKind::Middle,
                );
            }
            let r = p.to_screen_rect(abs);
            p.painter.text(
                r.left_bottom() + Vec2::new(0.0, 14.0),
                egui::Align2::LEFT_TOP,
                format!("{} x {}", e.w.round() as i32, e.h.round() as i32),
                egui::FontId::proportional(11.0),
                SEL,
            );
        }
    }

    // smart guides (full-length lines + center cross)
    if let Some((guides, crosses)) = &view.last_snap {
        let visible =
            Rect::from_min_max(p.to_screen(Pos2::ZERO), p.to_screen(artboard.max)).expand(400.0);
        for g in guides {
            match *g {
                Guide::VLine(x) => {
                    let sx = p.to_screen(Pos2::new(x, 0.0)).x;
                    p.painter.line_segment(
                        [
                            Pos2::new(sx, visible.top()),
                            Pos2::new(sx, visible.bottom()),
                        ],
                        egui::Stroke::new(1.0, GUIDE),
                    );
                }
                Guide::HLine(y) => {
                    let sy = p.to_screen(Pos2::new(0.0, y)).y;
                    p.painter.line_segment(
                        [
                            Pos2::new(visible.left(), sy),
                            Pos2::new(visible.right(), sy),
                        ],
                        egui::Stroke::new(1.0, GUIDE),
                    );
                }
            }
        }
        for c in crosses {
            let sc = p.to_screen(*c);
            p.painter.line_segment(
                [
                    sc - Vec2::new(CROSS_HALF_LEN, 0.0),
                    sc + Vec2::new(CROSS_HALF_LEN, 0.0),
                ],
                egui::Stroke::new(1.6, GUIDE),
            );
            p.painter.line_segment(
                [
                    sc - Vec2::new(0.0, CROSS_HALF_LEN),
                    sc + Vec2::new(0.0, CROSS_HALF_LEN),
                ],
                egui::Stroke::new(1.6, GUIDE),
            );
        }
    }

    // placement ghost
    if let Some(placement) = &view.placement {
        if let Some(pointer) = resp.interact_pointer_pos() {
            let world = ((pointer - p.origin - p.pan) / p.zoom).to_pos2();
            let (w, h, template) = match placement {
                Placement::Library(i) => {
                    let item = &library::LIBRARY[*i];
                    let t = (item.build)();
                    (t.width, t.height, Some(t))
                }
                Placement::Component(id) => {
                    let comp = p.design.component(id).cloned();
                    match comp {
                        Some(c) => {
                            let t = library::ComponentTemplate {
                                width: c.width,
                                height: c.height,
                                elements: c.elements,
                            };
                            (t.width, t.height, Some(t))
                        }
                        None => (0.0, 0.0, None),
                    }
                }
            };
            let at = Pos2::new(world.x - w * 0.5, world.y - h * 0.5);
            let r = p.to_screen_rect(Rect::from_min_size(at, Vec2::new(w, h)));
            p.painter.rect_filled(r, 8.0, with_alpha(SEL, 0.10));
            p.painter.rect_stroke(
                r,
                8.0,
                egui::Stroke::new(1.0, SEL),
                egui::StrokeKind::Middle,
            );
            if let Some(t) = template {
                paint_template(p, &t, at, 0.55);
            }
        }
    }

    // playback badge
    if view.playing {
        p.painter.text(
            Pos2::new(resp.rect.center().x, resp.rect.top() + 14.0),
            egui::Align2::CENTER_CENTER,
            format!("Playing  {:.2}s", view.playing_ms / 1000.0),
            egui::FontId::proportional(12.0),
            GUIDE,
        );
    }
}

fn paint_grid(p: &PaintCtx, screen_ab: Rect) {
    let zoom = p.zoom;
    if zoom >= 1.5 {
        let step = 8.0 * zoom;
        let color = Color32::from_black_alpha(10);
        let mut x = screen_ab.left() - (screen_ab.left() % step + step) % step;
        while x <= screen_ab.right() {
            p.painter.line_segment(
                [
                    Pos2::new(x, screen_ab.top()),
                    Pos2::new(x, screen_ab.bottom()),
                ],
                egui::Stroke::new(0.5, color),
            );
            x += step;
        }
        let mut y = screen_ab.top() - (screen_ab.top() % step + step) % step;
        while y <= screen_ab.bottom() {
            p.painter.line_segment(
                [
                    Pos2::new(screen_ab.left(), y),
                    Pos2::new(screen_ab.right(), y),
                ],
                egui::Stroke::new(0.5, color),
            );
            y += step;
        }
    }
    let step = 64.0 * zoom;
    let color = Color32::from_black_alpha(26);
    let mut x = screen_ab.left() - (screen_ab.left() % step + step) % step;
    while x <= screen_ab.right() {
        p.painter.line_segment(
            [
                Pos2::new(x, screen_ab.top()),
                Pos2::new(x, screen_ab.bottom()),
            ],
            egui::Stroke::new(1.0, color),
        );
        x += step;
    }
    let mut y = screen_ab.top() - (screen_ab.top() % step + step) % step;
    while y <= screen_ab.bottom() {
        p.painter.line_segment(
            [
                Pos2::new(screen_ab.left(), y),
                Pos2::new(screen_ab.right(), y),
            ],
            egui::Stroke::new(1.0, color),
        );
        y += step;
    }
}

/// Paint a library template (ghosts + palette previews). Template elements
/// have empty ids and never match overrides.
pub fn paint_template(p: &mut PaintCtx, t: &library::ComponentTemplate, at: Pos2, alpha: f32) {
    for e in &t.elements {
        paint_element(p, e, at, alpha);
    }
}

/// The element painter - the same renderer the canvas, palette previews and
/// placement ghosts share.
pub fn paint_element(p: &mut PaintCtx, e: &Element, offset: Pos2, alpha_chain: f32) {
    if !e.visible {
        return;
    }
    // animation overrides
    let mut x = e.x;
    let mut y = e.y;
    let mut w = e.w;
    let mut h = e.h;
    let mut rotation = e.rotation;
    let mut opacity = e.opacity;
    let mut radius = e.radius;
    if let Some(ov) = p.overrides.and_then(|o| o.get(&e.id)) {
        for (prop, v) in ov {
            match prop {
                AnimProp::OffsetX => x += *v,
                AnimProp::OffsetY => y += *v,
                AnimProp::Rotation => rotation += *v,
                AnimProp::Opacity => opacity *= v.clamp(0.0, 2.0),
                AnimProp::Radius => radius = *v,
                AnimProp::Width => w = *v,
                AnimProp::Height => h = *v,
                AnimProp::Scale => {
                    w *= *v;
                    h *= *v;
                }
            }
        }
    }
    let alpha = alpha_chain * opacity.clamp(0.0, 1.0);

    match e.kind {
        ElementKind::Group => {
            let children: Vec<String> = p
                .design
                .children_of(Some(&e.id))
                .iter()
                .map(|c| c.id.clone())
                .collect();
            let base = offset + Vec2::new(x, y);
            for cid in children {
                if let Some(child) = p.design.elem(&cid) {
                    paint_element(p, child, base, alpha);
                }
            }
        }
        ElementKind::Instance => {
            let comp = e
                .component
                .as_ref()
                .and_then(|c| p.design.component(c))
                .cloned();
            if let Some(comp) = comp {
                let base = offset + Vec2::new(x, y);
                for child in &comp.elements {
                    paint_element(p, child, base, alpha);
                }
            } else {
                // missing component: dashed placeholder
                let r = p.to_screen_rect(Rect::from_min_size(
                    offset + Vec2::new(x, y),
                    Vec2::new(w, h),
                ));
                p.painter.rect_stroke(
                    r,
                    4.0 * p.zoom,
                    egui::Stroke::new(1.0, with_alpha(Color32::from_rgb(0xe5, 0x73, 0x73), alpha)),
                    egui::StrokeKind::Middle,
                );
                p.painter.text(
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    "missing component",
                    egui::FontId::proportional(11.0),
                    with_alpha(Color32::from_rgb(0xe5, 0x73, 0x73), alpha),
                );
            }
        }
        ElementKind::Text => paint_text(p, e, offset, Pos2::new(x, y), Vec2::new(w, h), alpha),
        ElementKind::Line => {
            let c = offset + Vec2::new(x, y) + Vec2::new(w, h) * 0.5;
            let dir = Vec2::new(rotation.to_radians().cos(), rotation.to_radians().sin());
            let a = c - dir * (w * 0.5);
            let b = c + dir * (w * 0.5);
            let stroke_color = p
                .design
                .resolve(&e.stroke)
                .or_else(|| p.design.resolve(&e.fill))
                .map(|c| with_alpha(c, alpha));
            if let Some(color) = stroke_color {
                let width = if e.stroke_w > 0.0 { e.stroke_w } else { 2.0 } * p.zoom;
                p.painter.line_segment(
                    [p.to_screen(a), p.to_screen(b)],
                    egui::Stroke::new(width, color),
                );
            }
        }
        ElementKind::Image => paint_image(
            p,
            e,
            offset,
            Pos2::new(x, y),
            Vec2::new(w, h),
            radius,
            alpha,
        ),
        ElementKind::Ellipse => {
            let world = Rect::from_min_size(offset + Vec2::new(x, y), Vec2::new(w, h));
            let fill = p.design.resolve(&e.fill).map(|c| with_alpha(c, alpha));
            let stroke = stroke_color(p, e, alpha);
            if rotation.abs() > 1e-3 || (world.width() - world.height()).abs() > 0.5 {
                let pts = squircle_outline(world, 2.0);
                paint_outline(p, &pts, world.center(), rotation, fill, stroke, e.stroke_w);
            } else {
                let screen = p.to_screen_rect(world);
                let fill_c = fill.unwrap_or(Color32::TRANSPARENT);
                p.painter.add(egui::Shape::circle_filled(
                    screen.center(),
                    screen.width() * 0.5,
                    fill_c,
                ));
                if let Some(sc) = stroke {
                    p.painter.circle_stroke(
                        screen.center(),
                        screen.width() * 0.5,
                        egui::Stroke::new(e.stroke_w * p.zoom, sc),
                    );
                }
            }
        }
        ElementKind::Rect => {
            let world = Rect::from_min_size(offset + Vec2::new(x, y), Vec2::new(w, h));
            let fill = p.design.resolve(&e.fill).map(|c| with_alpha(c, alpha));
            let stroke = stroke_color(p, e, alpha);
            if rotation.abs() > 1e-3 {
                let pts = crate::shapes::rounded_rect_outline(world, radius);
                paint_outline(p, &pts, world.center(), rotation, fill, stroke, e.stroke_w);
            } else {
                let screen = p.to_screen_rect(world);
                let r = if radius < 0.0 {
                    screen.width().min(screen.height()) * 0.5
                } else {
                    radius * p.zoom
                };
                if let Some(f) = fill {
                    p.painter.rect_filled(screen, r, f);
                }
                if let Some(sc) = stroke {
                    p.painter.rect_stroke(
                        screen,
                        r,
                        egui::Stroke::new(e.stroke_w * p.zoom, sc),
                        egui::StrokeKind::Middle,
                    );
                }
            }
        }
        ElementKind::Squircle
        | ElementKind::Cookie
        | ElementKind::Burst
        | ElementKind::Star
        | ElementKind::Polygon => {
            let world = Rect::from_min_size(offset + Vec2::new(x, y), Vec2::new(w, h));
            let fill = p.design.resolve(&e.fill).map(|c| with_alpha(c, alpha));
            let stroke = stroke_color(p, e, alpha);
            let pts = match e.kind {
                ElementKind::Squircle => squircle_outline(world, e.exponent),
                ElementKind::Cookie => cookie_outline(world, e.sides),
                ElementKind::Burst => burst_outline(world, e.sides),
                ElementKind::Star => star_outline(world, e.sides),
                _ => polygon_outline(world, e.sides),
            };
            if is_radial_shape(e.kind) {
                paint_radial_outline(p, &pts, world.center(), rotation, fill, stroke, e.stroke_w);
            } else {
                paint_outline(p, &pts, world.center(), rotation, fill, stroke, e.stroke_w);
            }
        }
    }
}

fn stroke_color(p: &PaintCtx, e: &Element, alpha: f32) -> Option<Color32> {
    if e.stroke_w <= 0.0 {
        return None;
    }
    p.design.resolve(&e.stroke).map(|c| with_alpha(c, alpha))
}

/// Fill + stroke an arbitrary outline (rotated and expressive shapes).
fn paint_outline(
    p: &mut PaintCtx,
    pts: &[Pos2],
    center: Pos2,
    rotation: f32,
    fill: Option<Color32>,
    stroke: Option<Color32>,
    stroke_w: f32,
) {
    paint_outline_impl(p, pts, center, rotation, fill, stroke, stroke_w, false)
}

/// Same as `paint_outline`, but fills a radial ring with a center fan (no
/// crossing diagonals) for the scalloped/burst shapes.
fn paint_radial_outline(
    p: &mut PaintCtx,
    pts: &[Pos2],
    center: Pos2,
    rotation: f32,
    fill: Option<Color32>,
    stroke: Option<Color32>,
    stroke_w: f32,
) {
    paint_outline_impl(p, pts, center, rotation, fill, stroke, stroke_w, true)
}

fn paint_outline_impl(
    p: &mut PaintCtx,
    pts: &[Pos2],
    center: Pos2,
    rotation: f32,
    fill: Option<Color32>,
    stroke: Option<Color32>,
    stroke_w: f32,
    radial_fan: bool,
) {
    let rotated: Vec<Pos2> = if rotation.abs() > 1e-3 {
        pts.iter()
            .map(|q| rotate_point(*q, center, rotation))
            .collect()
    } else {
        pts.to_vec()
    };
    let screen: Vec<Pos2> = rotated.iter().map(|q| p.to_screen(*q)).collect();
    if let Some(f) = fill {
        if screen.len() >= 3 {
            if radial_fan {
                let c = p.to_screen(center);
                for i in 0..screen.len() {
                    let tri = vec![c, screen[i], screen[(i + 1) % screen.len()]];
                    p.painter
                        .add(egui::Shape::convex_polygon(tri, f, egui::Stroke::NONE));
                }
            } else if is_convex(&screen) {
                let mut ring = screen.clone();
                ring.push(screen[0]);
                p.painter
                    .add(egui::Shape::convex_polygon(ring, f, egui::Stroke::NONE));
            } else {
                for tri in ear_clip(&screen) {
                    let tri_pts: Vec<Pos2> = tri.iter().map(|i| screen[*i]).collect();
                    p.painter
                        .add(egui::Shape::convex_polygon(tri_pts, f, egui::Stroke::NONE));
                }
            }
        }
    }
    if let (Some(sc), true) = (stroke, stroke_w > 0.0) {
        if screen.len() >= 2 {
            let mut ring = screen.clone();
            ring.push(screen[0]);
            p.painter.add(egui::Shape::line(
                ring,
                egui::Stroke::new(stroke_w * p.zoom, sc),
            ));
        }
    }
}

fn paint_text(p: &mut PaintCtx, e: &Element, offset: Pos2, pos: Pos2, size: Vec2, alpha: f32) {
    let Some(color) = p.design.resolve(&e.color).map(|c| with_alpha(c, alpha)) else {
        return;
    };
    let (font_size, _lh, bold) = p.design.text_metrics(e);
    let family = if bold || e.bold {
        egui::FontFamily::Name("Bold".into())
    } else {
        egui::FontFamily::Proportional
    };
    let font_id = egui::FontId::new(font_size * p.zoom, family);
    let world = Rect::from_min_size(offset + pos.to_vec2(), size);
    let screen = p.to_screen_rect(world);
    let wrap = screen.width().max(10.0);
    let galley = p.painter.layout(e.text.clone(), font_id, color, wrap);
    let anchor = match (e.align, e.valign) {
        (AlignH::Left, AlignV::Top) => egui::Align2::LEFT_TOP,
        (AlignH::Left, AlignV::Center) => egui::Align2::LEFT_CENTER,
        (AlignH::Left, AlignV::Bottom) => egui::Align2::LEFT_BOTTOM,
        (AlignH::Center, AlignV::Top) => egui::Align2::CENTER_TOP,
        (AlignH::Center, AlignV::Center) => egui::Align2::CENTER_CENTER,
        (AlignH::Center, AlignV::Bottom) => egui::Align2::CENTER_BOTTOM,
        (AlignH::Right, AlignV::Top) => egui::Align2::RIGHT_TOP,
        (AlignH::Right, AlignV::Center) => egui::Align2::RIGHT_CENTER,
        (AlignH::Right, AlignV::Bottom) => egui::Align2::RIGHT_BOTTOM,
    };
    // Align the laid-out galley inside the text box so centered/right-aligned
    // labels stay inside their button bounds instead of starting at the box's
    // left edge.
    let text_rect = anchor.align_size_within_rect(galley.size(), screen);
    p.painter.galley(text_rect.min, galley, color);
}

fn paint_image(
    p: &mut PaintCtx,
    e: &Element,
    offset: Pos2,
    pos: Pos2,
    size: Vec2,
    radius: f32,
    alpha: f32,
) {
    let world = Rect::from_min_size(offset + pos.to_vec2(), size);
    let screen = p.to_screen_rect(world);
    let src = e.src.clone().unwrap_or_default();
    let r_screen = if radius < 0.0 {
        screen.width().min(screen.height()) * 0.5
    } else {
        radius * p.zoom
    };
    if !p.images.contains_key(&src) {
        let handle = load_texture(p.egui_ctx, &src);
        p.images.insert(src.clone(), handle);
    }
    match p.images.get(&src).cloned().flatten() {
        Some(tex) => {
            let mut mesh = egui::Mesh::default();
            let c = Color32::WHITE;
            mesh.vertices = vec![
                egui::epaint::Vertex {
                    pos: screen.left_top(),
                    uv: egui::Pos2::new(0.0, 0.0),
                    color: c,
                },
                egui::epaint::Vertex {
                    pos: screen.right_bottom(),
                    uv: egui::Pos2::new(1.0, 1.0),
                    color: c,
                },
                egui::epaint::Vertex {
                    pos: screen.right_top(),
                    uv: egui::Pos2::new(1.0, 0.0),
                    color: c,
                },
                egui::epaint::Vertex {
                    pos: screen.left_bottom(),
                    uv: egui::Pos2::new(0.0, 1.0),
                    color: c,
                },
            ];
            mesh.indices = vec![0, 1, 2, 1, 3, 2];
            mesh.texture_id = tex.id();
            p.painter.add(egui::Shape::mesh(mesh));
        }
        None => {
            let line = with_alpha(Color32::from_rgb(0x9e, 0x9e, 0x9e), alpha);
            p.painter.rect_stroke(
                screen,
                r_screen,
                egui::Stroke::new(1.0, line),
                egui::StrokeKind::Middle,
            );
            p.painter.text(
                screen.center(),
                egui::Align2::CENTER_CENTER,
                src,
                egui::FontId::proportional((12.0 * p.zoom).clamp(8.0, 16.0)),
                line,
            );
        }
    }
}

fn load_texture(ctx: &egui::Context, path: &str) -> Option<egui::TextureHandle> {
    let img = image::open(path).ok()?;
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    Some(ctx.load_texture(path, color_image, egui::TextureOptions::LINEAR))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Design;
    use crate::element::{Element, ElementKind};

    #[test]
    fn handles_cover_all_corners_and_edges() {
        let r = Rect::from_min_size(Pos2::ZERO, Vec2::new(100.0, 50.0));
        for h in Handle::ALL {
            assert!(r.contains(h.anchor(r)), "{h:?} anchor outside rect");
        }
    }

    #[test]
    fn zoom_bounds_sanity() {
        assert!(MIN_ZOOM < 1.0 && MAX_ZOOM > 1.0);
    }

    #[test]
    fn group_resize_scales_all_descendants_from_snapshot() {
        let mut d = Design::new();
        let group = d.add(Element::new(ElementKind::Group), None);

        let mut kid = Element::new(ElementKind::Rect);
        kid.x = 10.0;
        kid.y = 20.0;
        kid.w = 40.0;
        kid.h = 30.0;
        let kid = d.add(kid, Some(&group));

        let mut nested = Element::new(ElementKind::Group);
        nested.x = 5.0;
        nested.y = 6.0;
        nested.w = 50.0;
        nested.h = 40.0;
        let nested = d.add(nested, Some(&group));

        let mut leaf = Element::new(ElementKind::Rect);
        leaf.x = 1.0;
        leaf.y = 2.0;
        leaf.w = 8.0;
        leaf.h = 1.0;
        let leaf = d.add(leaf, Some(&nested));

        let snapshot = resize_child_snapshot(&d, &group);
        apply_group_child_scale(&mut d, &snapshot, 2.0, 0.5);

        let kid = d.elem(&kid).unwrap();
        assert_eq!((kid.x, kid.y, kid.w, kid.h), (20.0, 10.0, 80.0, 15.0));

        let nested = d.elem(&nested).unwrap();
        assert_eq!((nested.x, nested.y, nested.w, nested.h), (10.0, 3.0, 100.0, 20.0));

        let leaf = d.elem(&leaf).unwrap();
        assert_eq!((leaf.x, leaf.y, leaf.w, leaf.h), (2.0, 1.0, 16.0, 1.0));

        // A second frame uses the same snapshot, so it scales from the
        // original geometry rather than compounding the first scale.
        apply_group_child_scale(&mut d, &snapshot, 3.0, 2.0);
        let kid = d.elem(&kid).unwrap();
        assert_eq!((kid.x, kid.y, kid.w, kid.h), (30.0, 40.0, 120.0, 60.0));
    }
}
