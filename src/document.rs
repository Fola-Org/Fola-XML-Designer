//! The design document: artboard, elements, components, animations, and the
//! tree operations every editor command builds on.

use std::collections::HashMap;

use egui::{Pos2, Rect, Vec2};

use crate::animation::Animation;
use egui::Color32;

use crate::color::{ColorRef, Scheme};
use crate::element::{Element, ElementKind};
use crate::motion::MotionToken;
use crate::typography::type_role;

/// The design's canvas/page.
#[derive(Clone, Debug)]
pub struct Artboard {
    pub width: f32,
    pub height: f32,
    pub background: ColorRef,
    pub radius: f32,
}

impl Artboard {
    pub fn rect(&self) -> Rect {
        Rect::from_min_size(Pos2::ZERO, Vec2::new(self.width, self.height))
    }
}

/// A (user-defined) component: a named, reusable group of elements.
#[derive(Clone, Debug)]
pub struct ComponentDef {
    pub id: String,
    pub name: String,
    pub width: f32,
    pub height: f32,
    /// Children with coordinates relative to the component origin.
    pub elements: Vec<Element>,
}

/// A `.fxd` document.
#[derive(Clone, Debug)]
pub struct Design {
    pub name: String,
    pub scheme: Scheme,
    pub dark: bool,
    pub artboard: Artboard,
    pub elements: Vec<Element>,
    pub components: Vec<ComponentDef>,
    pub animations: Vec<Animation>,
    /// Motion token table (built-ins plus document `<Token>` overrides).
    pub motion: Vec<(String, MotionToken)>,
    id_counter: u64,
}

impl Default for Design {
    fn default() -> Self {
        Design::new()
    }
}

impl Design {
    pub fn new() -> Design {
        Design {
            name: "Untitled".to_string(),
            scheme: Scheme::Baseline,
            dark: false,
            artboard: Artboard {
                width: 1280.0,
                height: 720.0,
                background: ColorRef::role("surface"),
                radius: 0.0,
            },
            elements: Vec::new(),
            components: Vec::new(),
            animations: Vec::new(),
            motion: crate::motion::BUILTIN_TOKENS
                .iter()
                .map(|(n, t)| (n.to_string(), *t))
                .collect(),
            id_counter: 1,
        }
    }

    // ── ids & lookup ──────────────────────────────────────────────────────

    fn bump_id(&mut self) -> u64 {
        self.id_counter += 1;
        self.id_counter
    }

    /// A fresh unique id for `prefix` (`e`, `c`, `a`, `g`).
    pub fn fresh_id(&mut self, prefix: &str) -> String {
        loop {
            let candidate = format!("{prefix}{}", self.bump_id());
            if !self.id_exists(&candidate) {
                return candidate;
            }
        }
    }

    pub fn id_exists(&self, id: &str) -> bool {
        self.elements.iter().any(|e| e.id == id)
            || self.components.iter().any(|c| c.id == id)
            || self.animations.iter().any(|a| a.id == id)
    }

    pub fn elem(&self, id: &str) -> Option<&Element> {
        self.elements.iter().find(|e| e.id == id)
    }

    pub fn elem_mut(&mut self, id: &str) -> Option<&mut Element> {
        self.elements.iter_mut().find(|e| e.id == id)
    }

    pub fn component(&self, id: &str) -> Option<&ComponentDef> {
        self.components.iter().find(|c| c.id == id)
    }

    pub fn animation(&self, id: &str) -> Option<&Animation> {
        self.animations.iter().find(|a| a.id == id)
    }

    pub fn animation_mut(&mut self, id: &str) -> Option<&mut Animation> {
        self.animations.iter_mut().find(|a| a.id == id)
    }

    /// Motion token lookup: document overrides first, then built-ins.
    pub fn motion_token(&self, name: &str) -> Option<MotionToken> {
        self.motion
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, t)| *t)
            .or_else(|| crate::motion::builtin_token(name))
    }

    // ── tree queries ─────────────────────────────────────────────────────

    /// Direct children of `parent` (`None` = artboard root), z-ascending.
    pub fn children_of(&self, parent: Option<&str>) -> Vec<&Element> {
        let mut kids: Vec<&Element> = self
            .elements
            .iter()
            .filter(|e| e.parent.as_deref() == parent)
            .collect();
        kids.sort_by_key(|e| e.z);
        kids
    }

    /// All descendants of `id` (not including itself).
    pub fn descendants(&self, id: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut queue = vec![id.to_string()];
        while let Some(cur) = queue.pop() {
            for e in &self.elements {
                if e.parent.as_deref() == Some(cur.as_str()) {
                    out.push(e.id.clone());
                    queue.push(e.id.clone());
                }
            }
        }
        out
    }

    /// The outermost group ancestor of `id` (the group Figma would select on
    /// a first click).
    pub fn outer_group(&self, id: &str) -> Option<String> {
        let mut current = id.to_string();
        let mut outermost = None;
        while let Some(e) = self.elem(&current) {
            match &e.parent {
                Some(p) => {
                    if let Some(pe) = self.elem(p) {
                        if pe.kind == ElementKind::Group {
                            outermost = Some(p.clone());
                            current = p.clone();
                            continue;
                        }
                    }
                    break;
                }
                None => break,
            }
        }
        outermost
    }

    /// Absolute position (artboard space), walking up the parent chain.
    pub fn abs_pos(&self, id: &str) -> Pos2 {
        let mut pos = Pos2::ZERO;
        let mut current = Some(id.to_string());
        while let Some(cur) = current {
            if let Some(e) = self.elem(&cur) {
                pos += Vec2::new(e.x, e.y);
                current = e.parent.clone();
            } else {
                break;
            }
        }
        pos
    }

    /// Absolute (artboard-space) rect of an element.
    pub fn abs_rect(&self, e: &Element) -> Rect {
        let pos = self.abs_pos(&e.id);
        Rect::from_min_size(pos, Vec2::new(e.w, e.h))
    }

    /// Union of the absolute rects of `ids` (children move with groups).
    pub fn selection_bbox(&self, ids: &[String]) -> Option<Rect> {
        let mut bbox: Option<Rect> = None;
        for id in ids {
            let e = self.elem(id)?;
            let r = self.abs_rect(e);
            bbox = Some(match bbox {
                Some(b) => b.union(r),
                None => r,
            });
        }
        bbox
    }

    /// Visibility walking the parent chain.
    pub fn chain_visible(&self, e: &Element) -> bool {
        if !e.visible {
            return false;
        }
        match &e.parent {
            Some(p) => self.elem(p).map(|pe| self.chain_visible(pe)).unwrap_or(true),
            None => true,
        }
    }

    // ── edits (callers push undo snapshots) ───────────────────────────────

    /// Append an element under `parent`, assigning id / z as needed.
    /// Returns the element id.
    pub fn add(&mut self, mut e: Element, parent: Option<&str>) -> String {
        if e.id.is_empty() || self.id_exists(&e.id) {
            e.id = self.fresh_id("e");
        }
        e.parent = parent.map(|p| p.to_string());
        e.z = self.max_z(parent) + 1;
        let id = e.id.clone();
        self.elements.push(e);
        id
    }

    pub fn max_z(&self, parent: Option<&str>) -> i64 {
        self.elements
            .iter()
            .filter(|e| e.parent.as_deref() == parent)
            .map(|e| e.z)
            .max()
            .unwrap_or(0)
    }

    /// Remove elements (and their descendants).
    pub fn remove(&mut self, ids: &[String]) {
        let mut all: Vec<String> = Vec::new();
        for id in ids {
            all.push(id.clone());
            all.extend(self.descendants(id));
        }
        self.elements.retain(|e| !all.contains(&e.id));
        self.animations.retain(|a| !all.contains(&a.target));
    }

    /// Move elements (top-level movers only: moving a group child moves the
    /// child alone; moving a group moves the whole subtree through paint).
    pub fn translate(&mut self, ids: &[String], dx: f32, dy: f32) {
        for id in ids {
            if let Some(e) = self.elem_mut(id) {
                e.x += dx;
                e.y += dy;
            }
        }
    }

    /// Duplicate `ids` + descendants, preserving hierarchy. New ids returned.
    pub fn duplicate(&mut self, ids: &[String]) -> Vec<String> {
        let mut id_map: HashMap<String, String> = HashMap::new();
        let mut new_roots = Vec::new();
        for id in ids {
            let mut to_clone = vec![id.clone()];
            to_clone.extend(self.descendants(id));
            for old in &to_clone {
                if id_map.contains_key(old) {
                    continue;
                }
                id_map.insert(old.clone(), self.fresh_id("e"));
            }
        }
        for id in ids {
            let mut to_clone = vec![id.clone()];
            to_clone.extend(self.descendants(id));
            for old in &to_clone {
                let Some(src) = self.elem(old) else { continue };
                let mut copy = src.clone();
                copy.id = id_map[old].clone();
                copy.parent = src.parent.as_ref().map(|p| {
                    id_map.get(p).cloned().unwrap_or_else(|| p.clone())
                });
                self.elements.push(copy);
            }
            new_roots.push(id_map[id].clone());
        }
        new_roots
    }

    /// Z-order nudging among siblings.
    pub fn shift_z(&mut self, ids: &[String], delta: i64) {
        for id in ids {
            if let Some(e) = self.elem_mut(id) {
                e.z = (e.z + delta).max(i64::MIN);
            }
        }
    }

    pub fn bring_to_front(&mut self, ids: &[String]) {
        for id in ids {
            let parent = self.elem(id).and_then(|e| e.parent.clone());
            let top = self.max_z(parent.as_deref()) + 1;
            if let Some(e) = self.elem_mut(id) {
                e.z = top;
            }
        }
    }

    pub fn send_to_back(&mut self, ids: &[String]) {
        let min: i64 = self.elements.iter().map(|e| e.z).min().unwrap_or(0);
        for id in ids {
            if let Some(e) = self.elem_mut(id) {
                e.z = min - 1;
            }
        }
    }

    // ── hit testing ──────────────────────────────────────────────────────

    /// Topmost element whose (rotated) bounds contain `pos`. Groups are
    /// skipped - clicking inside a group selects its topmost child, exactly
    /// like clicking into a Figma frame picks the child.
    pub fn hit_test(&self, pos: Pos2) -> Option<String> {
        let mut sorted: Vec<&Element> = self.elements.iter().collect();
        sorted.sort_by(|a, b| b.z.cmp(&a.z));
        for e in sorted {
            if e.kind == ElementKind::Group
                || !self.chain_visible(e)
                || e.locked
                || !self.chain_unlocked(e)
            {
                continue;
            }
            let r = self.abs_rect(e);
            if crate::shapes::point_in_rotated_rect(pos, r, e.rotation) {
                return Some(e.id.clone());
            }
        }
        None
    }

    fn chain_unlocked(&self, e: &Element) -> bool {
        if e.locked {
            return false;
        }
        match &e.parent {
            Some(p) => self.elem(p).map(|pe| self.chain_unlocked(pe)).unwrap_or(true),
            None => true,
        }
    }

    // ── component ops ────────────────────────────────────────────────────

    /// Add a component definition from an existing group's subtree.
    pub fn add_component(&mut self, name: &str, group_id: &str) -> Option<String> {
        let group = self.elem(group_id)?;
        let mut def = ComponentDef {
            id: String::new(),
            name: name.to_string(),
            width: group.w,
            height: group.h,
            elements: Vec::new(),
        };
        // children (recursively) copied with relative coords, re-id'd
        let mut map: HashMap<String, String> = HashMap::new();
        let mut to_clone = vec![group_id.to_string()];
        to_clone.extend(self.descendants(group_id));
        for old in &to_clone {
            if old == group_id {
                continue;
            }
            map.insert(old.clone(), self.fresh_id("e"));
        }
        for old in &to_clone {
            if old == group_id {
                continue;
            }
            let src = self.elem(old)?.clone();
            let mut copy = src.clone();
            copy.id = map[old].clone();
            // the group's direct children become the component's roots;
            // deeper children keep pointing at their (re-id'd) parents
            copy.parent = match src.parent.as_deref() {
                Some(p) if p == group_id => None,
                Some(p) => map.get(p).cloned(),
                None => None,
            };
            def.elements.push(copy);
        }
        def.id = self.fresh_id("c");
        let id = def.id.clone();
        self.components.push(def);
        Some(id)
    }

    /// Delete a component definition (instances become "missing").
    pub fn remove_component(&mut self, id: &str) {
        self.components.retain(|c| c.id != id);
    }

    // ── text metrics ─────────────────────────────────────────────────────

    /// Effective font size / line height / bold for a text element.
    pub fn text_metrics(&self, e: &Element) -> (f32, f32, bool) {
        if let Some(role) = &e.type_role {
            if let Some(tr) = type_role(role) {
                let bold = e.bold || tr.weight >= 500;
                return (
                    tr.size,
                    tr.line_height * e.line_height_factor,
                    bold,
                );
            }
        }
        (e.font_size, e.font_size * 1.35 * e.line_height_factor, e.bold)
    }

    // ── color ────────────────────────────────────────────────────────────

    pub fn resolve(&self, cref: &ColorRef) -> Option<Color32> {
        cref.resolve(self.scheme, self.dark)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc_with(elements: Vec<Element>) -> Design {
        let mut d = Design::new();
        let mut ids = Vec::new();
        for e in elements {
            ids.push(d.add(e, None));
        }
        d
    }

    #[test]
    fn add_assigns_unique_ids_and_z() {
        let d = doc_with(vec![
            Element::new(ElementKind::Rect),
            Element::new(ElementKind::Ellipse),
        ]);
        let ids: Vec<String> = d.elements.iter().map(|e| e.id.clone()).collect();
        assert_ne!(ids[0], ids[1]);
        assert_eq!(d.elements[0].z, 1);
        assert_eq!(d.elements[1].z, 2);
    }

    #[test]
    fn hit_test_prefers_higher_z() {
        let d = doc_with(vec![
            Element::new(ElementKind::Rect),
            Element::new(ElementKind::Ellipse),
        ]);
        let hit = d.hit_test(Pos2::new(10.0, 10.0));
        assert_eq!(hit.as_deref(), Some(d.elements[1].id.as_str()));
    }

    #[test]
    fn hit_test_skips_groups_and_invisible() {
        let mut d = Design::new();
        let g = d.add(Element::new(ElementKind::Group), None);
        let mut child = Element::new(ElementKind::Rect);
        child.w = 100.0;
        child.h = 100.0;
        let cid = d.add(child, Some(&g));
        assert_eq!(d.hit_test(Pos2::new(10.0, 10.0)).as_deref(), Some(cid.as_str()));
        d.elem_mut(&cid).unwrap().visible = false;
        assert!(d.hit_test(Pos2::new(10.0, 10.0)).is_none());
    }

    #[test]
    fn abs_pos_walks_parents() {
        let mut d = Design::new();
        let g = d.add(Element::new(ElementKind::Group), None);
        d.elem_mut(&g).unwrap().x = 100.0;
        d.elem_mut(&g).unwrap().y = 50.0;
        let mut child = Element::new(ElementKind::Rect);
        child.x = 10.0;
        child.y = 5.0;
        let cid = d.add(child, Some(&g));
        assert_eq!(d.abs_pos(&cid), Pos2::new(110.0, 55.0));
    }

    #[test]
    fn outer_group_finds_outermost() {
        let mut d = Design::new();
        let g1 = d.add(Element::new(ElementKind::Group), None);
        let g2 = d.add(Element::new(ElementKind::Group), Some(&g1));
        let leaf = d.add(Element::new(ElementKind::Rect), Some(&g2));
        assert_eq!(d.outer_group(&leaf).as_deref(), Some(g1.as_str()));
        assert_eq!(d.outer_group(&g2).as_deref(), Some(g1.as_str()));
        assert_eq!(d.outer_group(&g1), None);
    }

    #[test]
    fn duplicate_remaps_ids_and_parents() {
        let mut d = Design::new();
        let g = d.add(Element::new(ElementKind::Group), None);
        let child = d.add(Element::new(ElementKind::Rect), Some(&g));
        let roots = d.duplicate(&[g.clone()]);
        assert_ne!(roots[0], g);
        let new_child = d
            .elements
            .iter()
            .find(|e| e.parent == Some(roots[0].clone()))
            .expect("child reparented to new group");
        assert_ne!(new_child.id, child);
        assert_eq!(d.elements.len(), 4);
    }

    #[test]
    fn remove_kills_descendants_and_their_animations() {
        let mut d = Design::new();
        let g = d.add(Element::new(ElementKind::Group), None);
        let child = d.add(Element::new(ElementKind::Rect), Some(&g));
        d.animations.push(Animation::new(child.clone()));
        d.remove(&[g.clone()]);
        assert!(d.elem(&child).is_none());
        assert!(d.animations.is_empty());
    }

    #[test]
    fn text_metrics_use_type_roles() {
        let mut e = Element::new(ElementKind::Text);
        e.type_role = Some("DisplayLarge".into());
        let d = Design::new();
        let (size, lh, bold) = d.text_metrics(&e);
        assert_eq!((size, lh, bold), (57.0, 64.0, false));
        e.bold = true;
        assert!(d.text_metrics(&e).2);
    }
}
