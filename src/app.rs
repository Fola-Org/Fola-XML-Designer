//! The application: state, commands, undo/redo, shortcuts, file open/save,
//! animation playback, and the frame loop that wires the panels together.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::animation::{Animation, Playback, Trigger};
use crate::canvas::{self, AnimOverrides, Placement, Tool};
use crate::document::Design;
use crate::element::{Element, ElementKind};
use crate::library;
use crate::theme::Theme;
use crate::ui;

/// Editor state.
pub struct DesignerApp {
    pub design: Design,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub undo: Vec<Design>,
    pub redo: Vec<Design>,
    pub selection: Vec<String>,
    pub canvas: CanvasUi,
    pub canvas_size: Option<egui::Vec2>,
    pub playback: Option<Playback>,
    pub anim_overrides: Option<AnimOverrides>,
    pub images: HashMap<String, Option<egui::TextureHandle>>,
    pub clipboard: Vec<Element>,
    pub placement: Option<Placement>,
    pub status: String,
    pub theme: Theme,
    /// XML examiner popup window
    pub show_xml: bool,
    pub xml_text: String,
    pub xml_report: String,
    /// Error popup message (file open/import/export problems)
    pub error_message: Option<String>,
    /// About window
    pub show_about: bool,
    /// Selected animation (timeline)
    pub selected_animation: Option<String>,
    /// Right panel tab: false = Design, true = XML
    pub inspector_xml_tab: bool,
    /// Next-frame command queue (requests that can't run mid-borrow)
    pub commands: Vec<Command>,
    /// Set from `FXD_PLAY=1`: start playback on the first frame (CI screenshots).
    autoplay_once: bool,
    /// Set from `FXD_XML=1`: open the XML examiner popup on the first frame.
    open_xml_once: bool,
    /// Fit the whole artboard on the first laid-out frame.
    fit_once: bool,
}

#[derive(Clone, Debug)]
pub enum Command {
    New,
    Open,
    Import,
    Save,
    SaveAs,
    Export,
    Undo,
    Redo,
    Delete,
    Duplicate,
    Group,
    Ungroup,
    CreateComponent,
    DetachInstance,
    PlayAll,
    Stop,
    ZoomFit,
    Zoom(f32),
    Nudge(egui::Vec2),
}

/// Canvas UI state.
pub struct CanvasUi {
    pub tool: Tool,
    pub pan: egui::Vec2,
    pub zoom: f32,
    pub drag: Option<canvas::DragKind>,
    pub marquee: Option<egui::Rect>,
    pub draft: Option<(ElementKind, egui::Pos2, egui::Pos2)>,
    pub last_snap: Option<(Vec<crate::guides::Guide>, Vec<egui::Pos2>)>,
    pub snap_enabled: bool,
    pub show_grid: bool,
}

impl CanvasUi {
    pub fn new() -> CanvasUi {
        CanvasUi {
            tool: Tool::Move,
            pan: egui::Vec2::ZERO,
            zoom: 1.0,
            drag: None,
            marquee: None,
            draft: None,
            last_snap: None,
            snap_enabled: true,
            show_grid: false,
        }
    }
}

impl Default for CanvasUi {
    fn default() -> Self {
        CanvasUi::new()
    }
}

impl DesignerApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> DesignerApp {
        // Fonts: register a real bold family next to egui's defaults.
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert(
            "LiberationSans-Bold".to_owned(),
            std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
                "../assets/fonts/LiberationSans-Bold.ttf"
            ))),
        );
        fonts
            .families
            .entry(egui::FontFamily::Name("Bold".into()))
            .or_default()
            .push("LiberationSans-Bold".to_owned());
        cc.egui_ctx.set_fonts(fonts);

        // App chrome theme (dark by default, like a design tool).
        let theme = Theme::dark();
        theme.apply(&cc.egui_ctx);

        let mut app = DesignerApp {
            fit_once: true,
            design: Design::new(),
            path: None,
            dirty: false,
            undo: Vec::new(),
            redo: Vec::new(),
            selection: Vec::new(),
            canvas: CanvasUi::new(),
            canvas_size: None,
            playback: None,
            anim_overrides: None,
            images: HashMap::new(),
            clipboard: Vec::new(),
            placement: None,
            status: "Welcome - New design (untitled)".to_string(),
            theme,
            show_xml: false,
            xml_text: String::new(),
            xml_report: String::new(),
            error_message: None,
            show_about: false,
            selected_animation: None,
            inspector_xml_tab: false,
            commands: Vec::new(),
            autoplay_once: std::env::var("FXD_PLAY").ok().as_deref() == Some("1"),
            open_xml_once: std::env::var("FXD_XML").ok().as_deref() == Some("1"),
        };
        app.startup_sample();
        app
    }

    /// Load the bundled sample so the canvas is alive on first run.
    fn startup_sample(&mut self) {
        if let Ok(outcome) = std::panic::catch_unwind(|| {
            crate::xml::load_fxd(include_str!("../assets/samples/landing.fxd"))
        }) {
            if let Some(design) = outcome.design {
                self.design = design;
                self.status = "Sample design loaded (assets/samples/landing.fxd)".into();
            }
        }
    }

    // ── undo ─────────────────────────────────────────────────────────────

    pub fn push_undo(&mut self) {
        self.undo.push(self.design.clone());
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn undo(&mut self) {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.design, prev));
            self.selection.retain(|id| self.design.elem(id).is_some());
            self.dirty = true;
            self.status = "Undo".into();
        }
    }

    fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.design, next));
            self.selection.retain(|id| self.design.elem(id).is_some());
            self.dirty = true;
            self.status = "Redo".into();
        }
    }

    // ── file commands ────────────────────────────────────────────────────

    fn new_doc(&mut self) {
        self.push_undo();
        self.design = Design::new();
        self.selection.clear();
        self.path = None;
        self.dirty = false;
        self.playback = None;
        self.status = "New design".into();
    }

    fn open_doc(&mut self) {
        // Open is for .fxd designs; plain XML files come in via Import XML
        let picked = rfd::FileDialog::new()
            .set_title("Open a Fola design (.fxd)")
            .add_filter("Fola design (*.fxd)", &["fxd"])
            .pick_file();
        let Some(path) = picked else { return };
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let outcome = crate::xml::load_fxd(&text);
                if let Some(design) = outcome.design {
                    self.push_undo();
                    self.design = design;
                    self.selection.clear();
                    self.path = Some(path.clone());
                    self.dirty = false;
                    self.playback = None;
                    self.status = format!(
                        "Opened {}{}",
                        path.display(),
                        if outcome.diagnostics.is_empty() {
                            String::new()
                        } else {
                            format!(" - {} warning(s)", outcome.diagnostics.len())
                        }
                    );
                } else {
                    // not a .fxd design: report it instead of dumping the text
                    // into the examiner - plain XML belongs in File > Import XML
                    self.status = format!("{} is not a .fxd design", path.display());
                    self.error_message = Some(format!(
                        "Could not open {}.\n\n{}\n\nA .fxd design must start with an <FXD> \
                         element. To load a plain XML UI file, use File > Import XML.",
                        path.display(),
                        ui::format_diagnostics(&outcome.diagnostics),
                    ));
                }
            }
            Err(err) => {
                self.status = format!("Could not read file: {err}");
                self.error_message = Some(format!("Could not read {}: {err}", path.display()));
            }
        }
    }

    /// Import a plain `.xml` UI file: try to load it as a design and open it
    /// on the canvas (the same way a `.fxd` opens - it never lands in the
    /// examiner).
    fn import_xml(&mut self) {
        let picked = rfd::FileDialog::new()
            .set_title("Import XML UI file")
            .add_filter("XML file (*.xml)", &["xml"])
            .pick_file();
        let Some(path) = picked else { return };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) => {
                self.status = format!("Could not read file: {err}");
                self.error_message = Some(format!("Could not read {}: {err}", path.display()));
                return;
            }
        };
        let outcome = crate::xml::load_any(&text);
        let Some(mut design) = outcome.design else {
            self.status = format!("Could not import {} as a design", path.display());
            self.error_message = Some(format!(
                "Could not import {}.\n\n{}",
                path.display(),
                ui::format_diagnostics(&outcome.diagnostics),
            ));
            return;
        };
        // a design without a name inherits the file's
        if design.name == "Untitled" {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                design.name = stem.to_string();
            }
        }
        let warnings = outcome.diagnostics.len();
        let n_elements = design.elements.len();
        self.push_undo();
        self.design = design;
        self.selection.clear();
        // an imported file is not a saved document yet - Save asks for a .fxd
        self.path = None;
        self.dirty = true;
        self.playback = None;
        self.status = format!(
            "Imported {} - {n_elements} element(s){}",
            path.display(),
            if warnings == 0 {
                String::new()
            } else {
                format!(" - {warnings} warning(s)")
            }
        );
    }

    /// Export the current design as a plain `.xml` file.
    pub fn export_xml(&mut self) {
        let mut dialog = rfd::FileDialog::new()
            .set_title("Export design as XML")
            .add_filter("XML file (*.xml)", &["xml"])
            .set_file_name(format!("{}.xml", self.design.name));
        if let Some(dir) = std::env::current_dir().ok() {
            dialog = dialog.set_directory(dir);
        }
        let Some(picked) = dialog.save_file() else {
            return;
        };
        // always write with the .xml extension
        let path = match picked.extension().and_then(|e| e.to_str()) {
            Some("xml") => picked,
            Some(_) => picked.with_extension("xml"),
            None => PathBuf::from(format!("{}.xml", picked.display())),
        };
        let xml = crate::xml::save_xml_export(&self.design);
        match std::fs::write(&path, &xml) {
            Ok(()) => self.status = format!("Exported {}", path.display()),
            Err(err) => {
                self.status = format!("Could not export: {err}");
                self.error_message = Some(format!("Could not export {}: {err}", path.display()));
            }
        }
    }

    fn save_doc(&mut self) {
        let Some(path) = self.path.clone() else {
            self.save_doc_as();
            return;
        };
        self.write_doc(path);
    }

    fn save_doc_as(&mut self) {
        let mut dialog = rfd::FileDialog::new()
            .set_title("Save a Fola design (.fxd)")
            .add_filter("Fola design (*.fxd)", &["fxd"])
            .set_file_name(format!("{}.fxd", self.design.name));
        if let Some(dir) = std::env::current_dir().ok() {
            dialog = dialog.set_directory(dir);
        }
        if let Some(path) = dialog.save_file() {
            // keep the .fxd extension
            let path = if path.extension().is_none() {
                PathBuf::from(format!("{}.fxd", path.display()))
            } else {
                path
            };
            self.path = Some(path.clone());
            self.write_doc(path);
        }
    }

    fn write_doc(&mut self, path: PathBuf) {
        let xml = crate::xml::save_fxd(&self.design);
        match std::fs::write(&path, &xml) {
            Ok(()) => {
                self.dirty = false;
                self.status = format!("Saved {}", path.display());
            }
            Err(err) => self.status = format!("Could not save: {err}"),
        }
    }

    // ── edit commands ────────────────────────────────────────────────────

    fn delete_selection(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        self.push_undo();
        let ids = self.selection.clone();
        self.design.remove(&ids);
        self.selection.clear();
        self.dirty = true;
        self.status = "Deleted".into();
    }

    fn duplicate_selection(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        self.push_undo();
        let ids = self.selection.clone();
        let new_ids = self.design.duplicate(&ids);
        // nudge the copy so it reads as a copy
        self.design.translate(&new_ids, 16.0, 16.0);
        self.selection = new_ids;
        self.dirty = true;
        self.status = "Duplicated".into();
    }

    fn copy_selection(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        self.clipboard = self
            .selection
            .iter()
            .filter_map(|id| {
                self.design.elem(id).cloned().map(|mut e| {
                    e.x += 16.0;
                    e.y += 16.0;
                    e
                })
            })
            .collect();
        self.status = format!("Copied {} element(s)", self.clipboard.len());
    }

    fn paste_clipboard(&mut self) {
        if self.clipboard.is_empty() {
            return;
        }
        self.push_undo();
        let mut pasted = Vec::new();
        for src in &self.clipboard {
            let mut copy = src.clone();
            copy.id = self.design.fresh_id("e");
            copy.x += 16.0;
            copy.y += 16.0;
            let id = self.design.add(copy, None);
            pasted.push(id);
        }
        self.selection = pasted;
        self.dirty = true;
        self.status = "Pasted".into();
    }

    fn select_all(&mut self) {
        self.selection = self
            .design
            .elements
            .iter()
            .filter(|e| e.parent.is_none())
            .map(|e| e.id.clone())
            .collect();
    }

    /// Wrap the selection in a group, keeping world positions stable.
    fn group_selection(&mut self) {
        if self.selection.len() < 2 {
            self.status = "Select at least two elements to group".into();
            return;
        }
        self.push_undo();
        let Some(bbox) = self.design.selection_bbox(&self.selection) else {
            return;
        };
        // remember absolute positions, reparent under the group, restore
        let abs: Vec<(String, egui::Pos2)> = self
            .selection
            .iter()
            .filter_map(|id| {
                if self.design.elem(id).is_some() {
                    let pos = self.design.abs_pos(id);
                    Some((id.clone(), pos))
                } else {
                    None
                }
            })
            .collect();
        let mut group = Element::new(ElementKind::Group);
        group.name = "Group".into();
        group.x = bbox.min.x;
        group.y = bbox.min.y;
        group.w = bbox.width();
        group.h = bbox.height();
        let gid = self.design.add(group, None);
        for (id, abs) in &abs {
            if let Some(e) = self.design.elem_mut(id) {
                e.parent = Some(gid.clone());
                e.x = abs.x - bbox.min.x;
                e.y = abs.y - bbox.min.y;
            }
        }
        self.selection = vec![gid];
        self.dirty = true;
        self.status = "Grouped".into();
    }

    /// Dissolve the selected group(s), children keep their world position.
    fn ungroup_selection(&mut self) {
        let groups: Vec<String> = self
            .selection
            .iter()
            .filter(|id| self.design.elem(id).map(|e| e.kind) == Some(ElementKind::Group))
            .cloned()
            .collect();
        if groups.is_empty() {
            self.status = "Select a group to ungroup".into();
            return;
        }
        self.push_undo();
        let mut freed = Vec::new();
        for gid in &groups {
            let group_pos = self.design.abs_pos(gid);
            let group_parent = self.design.elem(gid).and_then(|g| g.parent.clone());
            let kids: Vec<String> = self
                .design
                .elements
                .iter()
                .filter(|e| e.parent.as_deref() == Some(gid.as_str()))
                .map(|e| e.id.clone())
                .collect();
            for kid in kids {
                if let Some(e) = self.design.elem_mut(&kid) {
                    e.x += group_pos.x;
                    e.y += group_pos.y;
                    e.parent = group_parent.clone();
                }
                freed.push(kid);
            }
        }
        self.design.remove(&groups);
        self.selection = freed;
        self.dirty = true;
        self.status = "Ungrouped".into();
    }

    /// Turn the selected group into a reusable component (instance replaces it).
    pub fn create_component(&mut self) {
        let group = self
            .selection
            .iter()
            .find(|id| self.design.elem(id).map(|e| e.kind) == Some(ElementKind::Group))
            .cloned();
        let Some(group_id) = group else {
            self.status = "Group the elements first (Ctrl+G), then create a component".into();
            return;
        };
        self.push_undo();
        let name = self
            .design
            .elem(&group_id)
            .map(|e| e.name.clone())
            .unwrap_or_else(|| "Component".into());
        if let Some(cid) = self.design.add_component(&name, &group_id) {
            let abs = self
                .design
                .abs_rect(self.design.elem(&group_id).expect("group"));
            self.design.remove(&[group_id]);
            let mut inst = Element::new(ElementKind::Instance);
            inst.name = name;
            inst.component = Some(cid);
            inst.x = abs.min.x;
            inst.y = abs.min.y;
            inst.w = abs.width();
            inst.h = abs.height();
            let iid = self.design.add(inst, None);
            self.selection = vec![iid];
            self.dirty = true;
            self.status = "Component created (see Components panel)".into();
        }
    }

    /// Detach an instance into an editable copy of its component.
    pub fn detach_instance(&mut self) {
        let inst = self
            .selection
            .iter()
            .find(|id| self.design.elem(id).map(|e| e.kind) == Some(ElementKind::Instance))
            .cloned();
        let Some(iid) = inst else {
            self.status = "Select an instance to detach".into();
            return;
        };
        let Some(instance) = self.design.elem(&iid).cloned() else {
            return;
        };
        let Some(cid) = instance.component.clone() else {
            return;
        };
        let Some(comp) = self.design.component(&cid).cloned() else {
            return;
        };
        self.push_undo();
        let mut group = Element::new(ElementKind::Group);
        group.name = comp.name.clone();
        group.x = instance.x;
        group.y = instance.y;
        group.w = instance.w;
        group.h = instance.h;
        let gid = self.design.add(group, instance.parent.as_deref());
        for src in &comp.elements {
            let mut copy = src.clone();
            copy.id = self.design.fresh_id("e");
            let id = self.design.add(copy, Some(&gid));
            let _ = id;
        }
        self.design.remove(&[iid]);
        self.selection = vec![gid];
        self.dirty = true;
        self.status = "Detached into an editable group".into();
    }

    // ── z-order ─────────────────────────────────────────────────────────

    pub fn z_bump(&mut self, delta: i64) {
        if self.selection.is_empty() {
            return;
        }
        self.push_undo();
        let ids = self.selection.clone();
        self.design.shift_z(&ids, delta);
        self.dirty = true;
    }

    pub fn z_front(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        self.push_undo();
        let ids = self.selection.clone();
        self.design.bring_to_front(&ids);
        self.dirty = true;
    }

    pub fn z_back(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        self.push_undo();
        let ids = self.selection.clone();
        self.design.send_to_back(&ids);
        self.dirty = true;
    }

    // ── library / components ────────────────────────────────────────────

    /// Drop the armed library component at `world`.
    pub fn drop_placement(&mut self, world: egui::Pos2) {
        let Some(placement) = self.placement.take() else {
            return;
        };
        self.push_undo();
        match placement {
            Placement::Library(index) => {
                let item = &library::LIBRARY[index];
                let t = (item.build)();
                let at = egui::Pos2::new(world.x - t.width * 0.5, world.y - t.height * 0.5);
                let id = self.place_template(&t, at, item.name);
                self.status = format!("Placed {}", item.name);
                let _ = id;
            }
            Placement::Component(cid) => {
                let Some(comp) = self.design.component(&cid).cloned() else {
                    return;
                };
                let mut inst = Element::new(ElementKind::Instance);
                inst.name = comp.name.clone();
                inst.component = Some(cid);
                inst.x = world.x - comp.width * 0.5;
                inst.y = world.y - comp.height * 0.5;
                inst.w = comp.width;
                inst.h = comp.height;
                let iid = self.design.add(inst, None);
                self.selection = vec![iid];
                self.status = format!("Placed component {}", comp.name);
            }
        }
        self.dirty = true;
    }

    /// Place a template as a group at `at`; returns the group id.
    pub fn place_template(
        &mut self,
        t: &library::ComponentTemplate,
        at: egui::Pos2,
        name: &str,
    ) -> String {
        let mut group = Element::new(ElementKind::Group);
        group.name = name.to_string();
        group.x = at.x;
        group.y = at.y;
        group.w = t.width;
        group.h = t.height;
        let gid = self.design.add(group, None);
        for src in &t.elements {
            let mut copy = src.clone();
            copy.id = String::new();
            self.design.add(copy, Some(&gid));
        }
        self.selection = vec![gid.clone()];
        gid
    }

    /// Drop a library item at the artboard center (double-click in palette).
    pub fn place_library_at_center(&mut self, index: usize) {
        let item = &library::LIBRARY[index];
        let t = (item.build)();
        let center = egui::Pos2::new(
            self.design.artboard.width * 0.5,
            self.design.artboard.height * 0.5,
        );
        let at = egui::Pos2::new(center.x - t.width * 0.5, center.y - t.height * 0.5);
        self.push_undo();
        self.place_template(&t, at, item.name);
        self.dirty = true;
        self.status = format!("Placed {} at artboard center", item.name);
    }

    pub fn place_component_at_center(&mut self, cid: &str) {
        let Some(comp) = self.design.component(cid).cloned() else {
            return;
        };
        self.push_undo();
        let mut inst = Element::new(ElementKind::Instance);
        inst.name = comp.name.clone();
        inst.component = Some(cid.to_string());
        inst.x = self.design.artboard.width * 0.5 - comp.width * 0.5;
        inst.y = self.design.artboard.height * 0.5 - comp.height * 0.5;
        inst.w = comp.width;
        inst.h = comp.height;
        let iid = self.design.add(inst, None);
        self.selection = vec![iid];
        self.dirty = true;
        self.status = format!("Placed component {}", comp.name);
    }

    // ── animations ───────────────────────────────────────────────────────

    pub fn add_animation(&mut self, target: String) {
        self.push_undo();
        let mut a = Animation::new(target);
        a.id = self.design.fresh_id("a");
        a.name = "New animation".into();
        let id = a.id.clone();
        self.design.animations.push(a);
        self.selected_animation = Some(id);
        self.dirty = true;
    }

    pub fn delete_animation(&mut self, id: &str) {
        self.push_undo();
        self.design.animations.retain(|a| a.id != id);
        if self.selected_animation.as_deref() == Some(id) {
            self.selected_animation = None;
        }
        self.dirty = true;
    }

    fn play_all(&mut self) {
        if self.design.animations.is_empty() {
            self.status = "No animations to play".into();
            return;
        }
        self.playback = Some(Playback {
            start: std::time::Instant::now(),
            loop_all: true,
        });
        self.status = "Playing animations".into();
    }

    /// Rebuild the paint overrides for the current playback time.
    fn rebuild_overrides(&mut self) {
        let Some(playback) = &self.playback else {
            self.anim_overrides = None;
            return;
        };
        let t = playback.elapsed_ms();
        let mut map = AnimOverrides::new();
        for a in &self.design.animations {
            if !a.enabled {
                continue;
            }
            let span = match a.trigger {
                Trigger::Loop => {
                    let total = a.duration() + a.delay_ms;
                    if total <= 0.0 { 0.0 } else { t % total }
                }
                _ => t,
            };
            for (prop, v) in a.sample(span) {
                map.entry(a.target.clone()).or_default().push((prop, v));
            }
        }
        self.anim_overrides = Some(map);
    }

    // ── view ─────────────────────────────────────────────────────────────

    pub fn zoom_fit(&mut self) {
        let Some(size) = self.canvas_size else { return };
        let ab = self.design.artboard.rect();
        let pad = 48.0;
        // Fit the whole artboard inside the *canvas viewport* (which is
        // already the space between the left/right panels and timeline), then
        // center it instead of pinning its top-left with a zero pan.
        let zx = (size.x - pad * 2.0) / ab.width().max(1.0);
        let zy = (size.y - pad * 2.0) / ab.height().max(1.0);
        self.canvas.zoom = zx.min(zy).clamp(canvas::MIN_ZOOM, canvas::MAX_ZOOM);
        let fitted = ab.size() * self.canvas.zoom;
        self.canvas.pan = egui::Vec2::new(
            (size.x - fitted.x) * 0.5,
            (size.y - fitted.y) * 0.5,
        );
        self.status = format!("Zoom {:.0}%", self.canvas.zoom * 100.0);
    }

    // ── commands ─────────────────────────────────────────────────────────

    fn run_command(&mut self, cmd: Command) {
        match cmd {
            Command::New => self.new_doc(),
            Command::Open => self.open_doc(),
            Command::Import => self.import_xml(),
            Command::Save => self.save_doc(),
            Command::SaveAs => self.save_doc_as(),
            Command::Export => self.export_xml(),
            Command::Undo => self.undo(),
            Command::Redo => self.redo(),
            Command::Delete => self.delete_selection(),
            Command::Duplicate => self.duplicate_selection(),
            Command::Group => self.group_selection(),
            Command::Ungroup => self.ungroup_selection(),
            Command::CreateComponent => self.create_component(),
            Command::DetachInstance => self.detach_instance(),
            Command::PlayAll => self.play_all(),
            Command::Stop => {
                self.playback = None;
                self.anim_overrides = None;
                self.status = "Stopped".into();
            }
            Command::ZoomFit => self.zoom_fit(),
            Command::Zoom(f) => {
                self.canvas.zoom = f.clamp(canvas::MIN_ZOOM, canvas::MAX_ZOOM);
            }
            Command::Nudge(d) => {
                if !self.selection.is_empty() {
                    self.push_undo();
                    let ids = self.selection.clone();
                    self.design.translate(&ids, d.x, d.y);
                    self.dirty = true;
                }
            }
        }
    }

    pub fn queue(&mut self, cmd: Command) {
        self.commands.push(cmd);
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let typing = ctx.egui_wants_keyboard_input();
        let (ctrl, shift) = ctx.input(|i| (i.modifiers.ctrl, i.modifiers.shift));
        let _ = shift;

        let mut commands = Vec::new();
        let mut select_all = false;
        ctx.input(|i| {
            use egui::Key as K;
            let pressed = |k: &egui::Key| i.key_pressed(*k);
            if typing {
                return;
            }
            if ctrl && pressed(&K::S) {
                if shift {
                    commands.push(Command::SaveAs);
                } else {
                    commands.push(Command::Save);
                }
            }
            if ctrl && !shift && pressed(&K::O) {
                commands.push(Command::Open);
            }
            if ctrl && !shift && pressed(&K::I) {
                commands.push(Command::Import);
            }
            if ctrl && !shift && pressed(&K::E) {
                // toggle the examiner popup and refresh it from the design
                self.show_xml = !self.show_xml;
                if self.show_xml {
                    self.xml_text = crate::xml::save_fxd(&self.design);
                    self.xml_report.clear();
                }
            }
            if ctrl && shift && pressed(&K::E) {
                commands.push(Command::Export);
            }
            if ctrl && pressed(&K::N) {
                commands.push(Command::New);
            }
            if ctrl && pressed(&K::Z) {
                if shift {
                    commands.push(Command::Redo);
                } else {
                    commands.push(Command::Undo);
                }
            }
            if ctrl && pressed(&K::Y) {
                commands.push(Command::Redo);
            }
            if ctrl && pressed(&K::D) {
                commands.push(Command::Duplicate);
            }
            if ctrl && pressed(&K::C) {
                // copy handled inline below (needs clipboard access)
            }
            if ctrl && pressed(&K::A) {
                select_all = true;
            }
            if ctrl && pressed(&K::G) {
                if shift {
                    commands.push(Command::Ungroup);
                } else {
                    commands.push(Command::Group);
                }
            }
            if ctrl && shift && pressed(&K::K) {
                commands.push(Command::CreateComponent);
            }
            if pressed(&K::Delete) || pressed(&K::Backspace) {
                commands.push(Command::Delete);
            }
            if pressed(&K::F) {
                commands.push(Command::ZoomFit);
            }
            if !ctrl && (pressed(&K::V) || pressed(&K::M)) {
                self.canvas.tool = Tool::Move;
            }
            if !ctrl && pressed(&K::H) {
                self.canvas.tool = Tool::Hand;
            }
            if !ctrl && pressed(&K::R) {
                self.canvas.tool = Tool::Rect;
            }
            if !ctrl && pressed(&K::O) {
                self.canvas.tool = Tool::Ellipse;
            }
            if !ctrl && pressed(&K::T) {
                self.canvas.tool = Tool::Text;
            }
            if !ctrl && pressed(&K::L) {
                self.canvas.tool = Tool::Line;
            }
            if !ctrl && pressed(&K::Space) {
                // avoid the space-pan toggle interfering on release
            }
            if pressed(&K::Escape) {
                self.selection.clear();
                self.placement = None;
            }
            if pressed(&K::Enter) && self.playback.is_none() {
                commands.push(Command::PlayAll);
            }
            // arrow nudges
            let step = if i.modifiers.shift { 10.0 } else { 1.0 };
            let mut delta = egui::Vec2::ZERO;
            if pressed(&K::ArrowLeft) {
                delta.x -= step;
            }
            if pressed(&K::ArrowRight) {
                delta.x += step;
            }
            if pressed(&K::ArrowUp) {
                delta.y -= step;
            }
            if pressed(&K::ArrowDown) {
                delta.y += step;
            }
            if delta != egui::Vec2::ZERO {
                commands.push(Command::Nudge(delta));
            }
            // clipboard events
            for event in &i.events {
                if let egui::Event::Paste(text) = event {
                    self.status = format!("Pasted {} chars of text", text.len());
                }
            }
        });

        // copy/paste via keyboard (clipboard of elements)
        if ctrl && !typing {
            let (c, v) = ctx.input(|i| (i.key_pressed(egui::Key::C), i.key_pressed(egui::Key::V)));
            if c {
                self.copy_selection();
            }
            if v {
                self.paste_clipboard();
            }
        }

        for cmd in commands {
            self.run_command(cmd);
        }
        if select_all {
            self.select_all();
        }
    }

    // ── frame ────────────────────────────────────────────────────────────
}

impl eframe::App for DesignerApp {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if self.autoplay_once {
            self.autoplay_once = false;
            self.play_all();
        }
        if self.open_xml_once {
            self.open_xml_once = false;
            self.show_xml = true;
            self.xml_text = crate::xml::save_fxd(&self.design);
            self.xml_report.clear();
        }
        if self.fit_once && self.canvas_size.is_some() {
            self.fit_once = false;
            self.zoom_fit();
        }
        // panel order: menu (top), left, right, bottom (timeline), canvas last
        let ctx = root.ctx().clone();
        ui::menubar::show(self, root);
        ui::left::show(self, root);
        ui::right::show(self, root);
        ui::timeline::show(self, root);
        canvas::show(self, root);
        ui::xmlview::show(self, &ctx);
        ui::about::show(self, &ctx);
        ui::error_popup(self, &ctx);

        self.handle_shortcuts(&ctx);

        // run queued commands
        let commands = std::mem::take(&mut self.commands);
        for cmd in commands {
            self.run_command(cmd);
        }

        // animation playback ticking
        if self.playback.is_some() {
            self.rebuild_overrides();
            // stop once every animation has finished (unless any loops)
            let loops = self
                .design
                .animations
                .iter()
                .any(|a| a.enabled && a.trigger == Trigger::Loop);
            if !loops {
                let total: f32 = self
                    .design
                    .animations
                    .iter()
                    .filter(|a| a.enabled)
                    .map(|a| a.duration() + a.delay_ms)
                    .fold(0.0f32, f32::max);
                if self
                    .playback
                    .as_ref()
                    .map(|p| p.elapsed_ms())
                    .unwrap_or(0.0)
                    > total + 50.0
                {
                    // hold the final frame briefly, then stop
                    if self
                        .playback
                        .as_ref()
                        .map(|p| p.elapsed_ms())
                        .unwrap_or(0.0)
                        > total + 600.0
                    {
                        self.playback = None;
                        self.anim_overrides = None;
                    }
                }
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grouping_keeps_world_positions() {
        let mut app = DesignerApp {
            design: Design::new(),
            path: None,
            dirty: false,
            undo: vec![],
            redo: vec![],
            selection: vec![],
            canvas: CanvasUi::new(),
            canvas_size: None,
            playback: None,
            anim_overrides: None,
            images: HashMap::new(),
            clipboard: vec![],
            placement: None,
            status: String::new(),
            theme: crate::theme::Theme::dark(),
            show_xml: false,
            xml_text: String::new(),
            xml_report: String::new(),
            error_message: None,
            show_about: false,
            selected_animation: None,
            inspector_xml_tab: false,
            commands: vec![],
            autoplay_once: false,
            open_xml_once: false,
            fit_once: false,
        };
        let mut a = Element::new(ElementKind::Rect);
        a.x = 100.0;
        a.y = 200.0;
        let mut b = Element::new(ElementKind::Ellipse);
        b.x = 200.0;
        b.y = 260.0;
        let id_a = app.design.add(a, None);
        let id_b = app.design.add(b, None);
        app.selection = vec![id_a.clone(), id_b.clone()];
        app.group_selection();

        let group = app.selection[0].clone();
        assert_eq!(app.design.elem(&group).unwrap().kind, ElementKind::Group);
        // world positions preserved
        assert_eq!(app.design.abs_pos(&id_a), egui::Pos2::new(100.0, 200.0));
        assert_eq!(app.design.abs_pos(&id_b), egui::Pos2::new(200.0, 260.0));

        // and ungroup restores flat coordinates
        app.selection = vec![group];
        app.ungroup_selection();
        assert_eq!(app.design.abs_pos(&id_a), egui::Pos2::new(100.0, 200.0));
        assert!(app.design.elem(&id_a).unwrap().parent.is_none());
    }
}
