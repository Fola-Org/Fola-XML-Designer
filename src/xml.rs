//! The `.fxd` format: Fola XML Design documents.
//!
//! A `.fxd` file is an XML document whose root is `<FXD>`. The vocabulary
//! follows FolaMC's declarative XML screens: colors are M3 role names
//! (`tonal="PRIMARY"`, `on="ON_SURFACE"`), text sizes are type roles
//! (`role="DisplayLarge"`), and animations are `<Animate>` elements with
//! `from:to` property spans sampled along M3 Expressive motion tokens:
//!
//! ```xml
//! <FXD version="1.0">
//!   <Design name="Landing" width="1280" height="720"
//!           background="SURFACE" scheme="expressive" mode="dark"/>
//!   <Motion>
//!     <Token name="expressive_fast_spatial" duration="350"
//!            bezier="0.42,1.67,0.21,0.90" spring="350,0.80"/>
//!   </Motion>
//!   <Elements>
//!     <Rect id="e1" x="0" y="0" z="1" w="1280" h="720" tonal="SURFACE"/>
//!     <Text id="e2" x="64" y="72" w="600" role="DisplayLarge"
//!           text="Fola XML Designer" on="ON_SURFACE"/>
//!     <Group id="e3" x="64" y="480" w="320" h="120">
//!       <Ellipse id="e4" x="0" y="0" w="64" h="64" tonal="PRIMARY_CONTAINER"/>
//!     </Group>
//!   </Elements>
//!   <Animate id="a1" target="e2" token="expressive_default_spatial"
//!            opacity="0:1" offset_y="24:0"/>
//! </FXD>
//! ```

use std::collections::HashMap;

use quick_xml::events::{BytesDecl, BytesEnd, BytesStart, BytesText, Event};
use quick_xml::{Reader, Writer};

use crate::animation::{AnimProp, Animation, Trigger, parse_span};
use crate::color::{ColorRef, Scheme};
use crate::document::{ComponentDef, Design};
use crate::element::{AlignH, AlignV, Element, ElementKind};
use crate::motion::{BUILTIN_TOKENS, MotionToken};

/// A parse/validate problem, with a line number when known.
#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub message: String,
    pub line: usize,
}

impl Diagnostic {
    fn new(message: impl Into<String>, line: usize) -> Diagnostic {
        Diagnostic {
            message: message.into(),
            line,
        }
    }
}

pub fn line_of_offset(text: &str, offset: usize) -> usize {
    text[..offset.min(text.len())]
        .bytes()
        .filter(|b| *b == b'\n')
        .count()
        + 1
}

/// The outcome of loading / examining an XML document.
#[derive(Debug)]
pub struct ParseOutcome {
    /// The parsed design - present only when the document loaded.
    pub design: Option<Design>,
    pub diagnostics: Vec<Diagnostic>,
}

// ── helpers ──────────────────────────────────────────────────────────────

/// Minimal XML entity decoding for text content (quick-xml hands us the raw
/// escaped string via `Deref<str>`).
fn xml_unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(idx) = rest.find('&') {
        out.push_str(&rest[..idx]);
        rest = &rest[idx..];
        let end = rest.find(';').map(|e| e + 1).unwrap_or(rest.len());
        let entity = &rest[..end];
        match entity {
            "&amp;" => out.push('&'),
            "&lt;" => out.push('<'),
            "&gt;" => out.push('>'),
            "&quot;" => out.push('"'),
            "&apos;" => out.push('\''),
            _ => out.push_str(entity),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

// ── loading ─────────────────────────────────────────────────────────────

/// Parse a `.fxd` (or any XML) document. Unknown tags and attributes are
/// collected as diagnostics; a document with errors still loads whenever the
/// structure is recoverable.
pub fn load_fxd(text: &str) -> ParseOutcome {
    let mut diag = Vec::new();
    let root = match parse_tree(text, &mut diag) {
        Some(tree) => tree,
        None => {
            return ParseOutcome {
                design: None,
                diagnostics: diag,
            };
        }
    };
    let design = match design_from_tree(&root, &mut diag) {
        Some(d) => d,
        None => {
            return ParseOutcome {
                design: None,
                diagnostics: diag,
            };
        }
    };
    finalize_design(design, diag)
}

/// Import any XML UI document (the `File > Import XML` command).
///
/// This is the lenient counterpart of [`load_fxd`]: the file being imported is
/// a plain `.xml` UI file, so every reasonable layout is accepted -
///
///  - a full `<FXD>` document (identical to a `.fxd`),
///  - a bare `<Design>` root (a design without the `<FXD>` wrapper),
///  - any other root holding FXD sections (`<Elements>`, `<Components>`,
///    `<Motion>`, `<Animate>`, ...),
///  - a root with loose element children (`<UI><Rect/><Text/></UI>`),
///  - a single element as the document (`<Button>...</Button>`).
///
/// Unknown tags become diagnostics (the design still loads), and design-level
/// attributes on a foreign root (`width`, `height`, `name`, `mode`, ...) are
/// lifted into the artboard.
pub fn load_any(text: &str) -> ParseOutcome {
    let mut diag = Vec::new();
    let root = match parse_tree(text, &mut diag) {
        Some(tree) => tree,
        None => {
            return ParseOutcome {
                design: None,
                diagnostics: diag,
            };
        }
    };
    if root.tag.eq_ignore_ascii_case("FXD") {
        // identical to a .fxd document
        let design = match design_from_tree(&root, &mut diag) {
            Some(d) => d,
            None => {
                return ParseOutcome {
                    design: None,
                    diagnostics: diag,
                };
            }
        };
        return finalize_design(design, diag);
    }

    let mut shell = XmlNode {
        tag: "FXD".into(),
        ..XmlNode::default()
    };
    if root.tag.eq_ignore_ascii_case("DESIGN") {
        // a bare <Design> root: its attributes configure the artboard and its
        // children are treated like <FXD> sections
        shell.children.push(root.clone());
        shell.children.extend(root.children);
    } else if crate::element::ElementKind::from_tag(&root.tag).is_some() {
        // the whole document is a single element subtree
        shell.children.push(XmlNode {
            tag: "Elements".into(),
            attrs: Vec::new(),
            text: String::new(),
            children: vec![root],
        });
    } else {
        // foreign root (<UI>, <App>, <Window>, ...): categorize its children
        // exactly like an <FXD> document's sections.
        const SECTIONS: [&str; 8] = [
            "design",
            "motion",
            "components",
            "elements",
            "animate",
            "anim",
            "animation",
            "animations",
        ];
        let mut elements = XmlNode {
            tag: "Elements".into(),
            ..XmlNode::default()
        };
        for child in root.children {
            if SECTIONS.contains(&child.tag.to_ascii_lowercase().as_str()) {
                shell.children.push(child);
            } else {
                // loose children are imported as elements (validated later)
                elements.children.push(child);
            }
        }
        if !elements.children.is_empty() {
            shell.children.push(elements);
        }
        if shell.children.is_empty() {
            diag.push(Diagnostic::new(
                format!(
                    "nothing to import: root <{}> holds no FXD sections or elements",
                    root.tag
                ),
                1,
            ));
        }
        // lift design-level attributes from the foreign root into the artboard
        let design_attrs: Vec<(String, String)> = root
            .attrs
            .iter()
            .filter(|(k, _)| {
                matches!(
                    k.to_ascii_lowercase().as_str(),
                    "name" | "width" | "height" | "background" | "radius" | "scheme" | "mode"
                )
            })
            .cloned()
            .collect();
        if !design_attrs.is_empty() {
            shell.children.insert(
                0,
                XmlNode {
                    tag: "Design".into(),
                    attrs: design_attrs,
                    text: String::new(),
                    children: Vec::new(),
                },
            );
        }
    }
    let design = match design_from_tree(&shell, &mut diag) {
        Some(d) => d,
        None => {
            return ParseOutcome {
                design: None,
                diagnostics: diag,
            };
        }
    };
    finalize_design(design, diag)
}

/// Force element id uniqueness (fresh ids are assigned outside the iteration
/// borrow) and package the outcome.
fn finalize_design(mut design: Design, diag: Vec<Diagnostic>) -> ParseOutcome {
    let mut seen: HashMap<String, ()> = HashMap::new();
    let mut reassign: Vec<usize> = Vec::new();
    for (i, e) in design.elements.iter().enumerate() {
        if e.id.is_empty() || seen.contains_key(&e.id) {
            reassign.push(i);
        }
        seen.insert(e.id.clone(), ());
    }
    for i in reassign {
        design.elements[i].id = design.fresh_id("e");
    }
    ParseOutcome {
        design: Some(design),
        diagnostics: diag,
    }
}

/// A raw generic XML node (the XML examiner's tree).
#[derive(Debug, Clone, Default)]
pub struct XmlNode {
    pub tag: String,
    pub attrs: Vec<(String, String)>,
    pub text: String,
    pub children: Vec<XmlNode>,
}

/// Well-formedness parse into a generic tree. On a syntax error, the
/// diagnostic carries the reader's byte offset as the line.
pub fn parse_tree(text: &str, diag: &mut Vec<Diagnostic>) -> Option<XmlNode> {
    let mut reader = Reader::from_str(text);
    let mut stack: Vec<XmlNode> = vec![XmlNode::default()];
    let mut root: Option<XmlNode> = None;
    loop {
        let offset = reader.buffer_position();
        match reader.read_event() {
            Ok(Event::Decl(_)) => {}
            Ok(Event::Comment(_) | Event::PI(_) | Event::DocType(_) | Event::GeneralRef(_)) => {}
            Ok(Event::Start(e)) => {
                stack.push(node_from_start(&e));
            }
            Ok(Event::Empty(e)) => {
                let node = node_from_start(&e);
                if stack.len() == 1 {
                    root = Some(node);
                } else {
                    stack.last_mut().expect("stack").children.push(node);
                }
            }
            Ok(Event::Text(t)) => {
                let escaped = &*t;
                let text_content = xml_unescape(escaped);
                stack
                    .last_mut()
                    .expect("stack")
                    .text
                    .push_str(&text_content);
            }
            Ok(Event::CData(t)) => {
                stack
                    .last_mut()
                    .expect("stack")
                    .text
                    .push_str(&t.into_inner());
            }
            Ok(Event::End(_)) => {
                let node = stack.pop().expect("unbalanced end");
                if stack.is_empty() {
                    diag.push(Diagnostic::new(
                        "unbalanced XML: extra end tag",
                        line_of_offset(text, offset as usize),
                    ));
                    return None;
                }
                if stack.len() == 1 {
                    root = Some(node);
                } else {
                    stack.last_mut().expect("stack").children.push(node);
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                diag.push(Diagnostic::new(
                    format!("XML error: {e}"),
                    line_of_offset(text, offset as usize),
                ));
                return None;
            }
        }
    }
    if root.is_none() && diag.is_empty() {
        diag.push(Diagnostic::new(
            "XML error: no root element found (empty document?)",
            1,
        ));
        return None;
    }
    if stack.len() != 1 {
        diag.push(Diagnostic::new(
            "XML error: unclosed tags",
            text.lines().count(),
        ));
        return None;
    }
    root
}

fn node_from_start(e: &BytesStart) -> XmlNode {
    let mut node = XmlNode {
        tag: e.name().as_ref().to_string(),
        ..Default::default()
    };
    for a in e.attributes().flatten() {
        let key = a.key.as_ref().to_string();
        let raw = a.value.to_string();
        let value = xml_unescape(&raw);
        node.attrs.push((key, value));
    }
    node
}

fn tree_attr(node: &XmlNode, name: &str) -> Option<String> {
    node.attrs
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v.clone())
}

fn tree_num(node: &XmlNode, name: &str, diag: &mut Vec<Diagnostic>) -> Option<f32> {
    let raw = tree_attr(node, name)?;
    match raw.trim().parse::<f32>() {
        Ok(v) => Some(v),
        Err(_) => {
            diag.push(Diagnostic::new(
                format!("<{}> attribute `{name}`: not a number ({raw})", node.tag),
                0,
            ));
            None
        }
    }
}

fn tree_int(node: &XmlNode, name: &str, diag: &mut Vec<Diagnostic>) -> Option<i64> {
    let raw = tree_attr(node, name)?;
    match raw.trim().parse::<i64>() {
        Ok(v) => Some(v),
        Err(_) => {
            diag.push(Diagnostic::new(
                format!("<{}> attribute `{name}`: not an integer ({raw})", node.tag),
                0,
            ));
            None
        }
    }
}

fn tree_bool(node: &XmlNode, name: &str) -> Option<bool> {
    let raw = tree_attr(node, name)?;
    Some(matches!(raw.trim(), "true" | "1" | "yes"))
}

/// Build a Design from the generic tree. Returns `None` when the root is not
/// `<FXD>`.
fn design_from_tree(root: &XmlNode, diag: &mut Vec<Diagnostic>) -> Option<Design> {
    if !root.tag.eq_ignore_ascii_case("FXD") {
        diag.push(Diagnostic::new(
            format!(
                "root element is <{}> - a .fxd document must start with <FXD>",
                root.tag
            ),
            1,
        ));
        return None;
    }
    let mut design = Design::new();

    for child in &root.children {
        match child.tag.to_ascii_lowercase().as_str() {
            "design" => {
                design.name = tree_attr(child, "name").unwrap_or_else(|| "Untitled".into());
                if let Some(w) = tree_num(child, "width", diag) {
                    design.artboard.width = w.max(16.0);
                }
                if let Some(h) = tree_num(child, "height", diag) {
                    design.artboard.height = h.max(16.0);
                }
                if let Some(bg) = tree_attr(child, "background") {
                    design.artboard.background = ColorRef::parse(&bg);
                }
                if let Some(r) = tree_num(child, "radius", diag) {
                    design.artboard.radius = r;
                }
                if let Some(scheme) = tree_attr(child, "scheme") {
                    if scheme.eq_ignore_ascii_case("expressive") {
                        design.scheme = Scheme::Expressive;
                    } else if scheme.eq_ignore_ascii_case("baseline") {
                        design.scheme = Scheme::Baseline;
                    } else {
                        diag.push(Diagnostic::new(
                            format!("unknown scheme `{scheme}` (use baseline or expressive)"),
                            0,
                        ));
                    }
                }
                if let Some(mode) = tree_attr(child, "mode") {
                    design.dark = mode.eq_ignore_ascii_case("dark");
                }
            }
            "motion" => {
                for token in &child.children {
                    if !token.tag.eq_ignore_ascii_case("token") {
                        continue;
                    }
                    let name = tree_attr(token, "name").unwrap_or_default();
                    if name.is_empty() {
                        continue;
                    }
                    let duration = tree_num(token, "duration", diag).unwrap_or(500.0);
                    let bezier_raw = tree_attr(token, "bezier").unwrap_or_else(|| {
                        crate::motion::EXPRESSIVE_DEFAULT_SPATIAL
                            .bezier
                            .iter()
                            .map(|v| v.to_string())
                            .collect::<Vec<_>>()
                            .join(",")
                    });
                    let bezier = crate::motion::resolve_easing(&bezier_raw);
                    let spring_raw = tree_attr(token, "spring");
                    let (response, damping) = match spring_raw {
                        Some(s) => {
                            let mut it = s.split(',');
                            let r = it.next().and_then(|v| v.trim().parse().ok());
                            let d = it.next().and_then(|v| v.trim().parse().ok());
                            (r.unwrap_or(duration), d.unwrap_or(0.8))
                        }
                        None => (duration, 0.8),
                    };
                    let token_def = MotionToken {
                        duration_ms: duration,
                        bezier,
                        spring_response_ms: response,
                        spring_damping: damping,
                    };
                    if let Some(slot) = design.motion.iter_mut().find(|(n, _)| *n == name) {
                        slot.1 = token_def;
                    } else {
                        design.motion.push((name, token_def));
                    }
                }
            }
            "components" => {
                for comp in &child.children {
                    if !comp.tag.eq_ignore_ascii_case("component") {
                        continue;
                    }
                    let mut def = ComponentDef {
                        id: tree_attr(comp, "id").unwrap_or_default(),
                        name: tree_attr(comp, "name").unwrap_or_else(|| "Component".into()),
                        width: tree_num(comp, "width", diag).unwrap_or(160.0),
                        height: tree_num(comp, "height", diag).unwrap_or(56.0),
                        elements: Vec::new(),
                    };
                    for el_node in &comp.children {
                        if let Some(mut el) = element_from_node(el_node, None, diag, &mut design) {
                            if el.id.is_empty() {
                                el.id = design.fresh_id("e");
                            }
                            def.elements.push(el);
                        }
                    }
                    if def.id.is_empty() {
                        def.id = design.fresh_id("c");
                    }
                    design.components.push(def);
                }
            }
            "elements" => {
                for el_node in &child.children {
                    collect_element(el_node, None, diag, &mut design);
                }
            }
            "animate" | "anim" | "animation" => {
                if let Some(a) = animation_from_node(child, diag, &mut design) {
                    design.animations.push(a);
                }
            }
            _ => {
                // <Animations> wrapper is also accepted
                if child.tag.eq_ignore_ascii_case("animations") {
                    for anim in &child.children {
                        if let Some(a) = animation_from_node(anim, diag, &mut design) {
                            design.animations.push(a);
                        }
                    }
                } else {
                    diag.push(Diagnostic::new(
                        format!("unknown tag <{}> under <FXD>", child.tag),
                        0,
                    ));
                }
            }
        }
    }

    Some(design)
}

fn collect_element(
    node: &XmlNode,
    parent: Option<&str>,
    diag: &mut Vec<Diagnostic>,
    design: &mut Design,
) {
    if let Some(el) = element_from_node(node, parent, diag, design) {
        let id = design.add(el, parent);
        let parent_id = Some(id);
        for child in &node.children {
            collect_element(child, parent_id.as_deref(), diag, design);
        }
    } else if !node.children.is_empty() {
        // Unknown container: preserve its children by importing it as a group.
        let mut group = Element::new(ElementKind::Group);
        group.parent = parent.map(|s| s.to_string());
        group.id = tree_attr(node, "id").unwrap_or_default();
        group.name = tree_attr(node, "name").unwrap_or_else(|| node.tag.clone());
        group.x = tree_num(node, "x", diag).or_else(|| tree_num(node, "left", diag)).unwrap_or(0.0);
        group.y = tree_num(node, "y", diag).or_else(|| tree_num(node, "top", diag)).unwrap_or(0.0);
        group.w = tree_num(node, "w", diag).or_else(|| tree_num(node, "width", diag)).unwrap_or(group.w);
        group.h = tree_num(node, "h", diag).or_else(|| tree_num(node, "height", diag)).unwrap_or(group.h);
        if let Some(v) = tree_attr(node, "tonal").or_else(|| tree_attr(node, "fill")).or_else(|| tree_attr(node, "background")) {
            group.fill = ColorRef::parse(&v);
        }
        let id = design.add(group, parent);
        diag.push(Diagnostic::new(
            format!("mapped unknown container <{}> as <Group>", node.tag),
            0,
        ));
        let parent_id = Some(id);
        for child in &node.children {
            collect_element(child, parent_id.as_deref(), diag, design);
        }
    } else {
        // not a known element kind - say so instead of skipping silently
        diag.push(Diagnostic::new(
            format!("unknown element <{}> - skipped", node.tag),
            0,
        ));
    }
}

fn fallback_kind_for_tag(tag: &str, node: &XmlNode) -> Option<ElementKind> {
    let lower = tag.to_ascii_lowercase();
    match lower.as_str() {
        "text" | "label" | "textblock" | "string" => Some(ElementKind::Text),
        "image" | "img" | "icon" | "bitmap" => Some(ElementKind::Image),
        "line" | "divider" | "separator" => Some(ElementKind::Line),
        "ellipse" | "circle" | "oval" => Some(ElementKind::Ellipse),
        "group" | "frame" | "layer" | "canvas" | "container" | "panel" | "box" | "row"
        | "column" | "stack" | "vstack" | "hstack" | "zstack" | "screen" | "view"
        | "layout" | "window" | "surface" => Some(ElementKind::Group),
        "rect" | "rectangle" | "button" | "card" | "input" | "textfield" | "field"
        | "chip" | "badge" | "shape" => Some(ElementKind::Rect),
        _ => {
            if !node.children.is_empty() {
                Some(ElementKind::Group)
            } else if tree_attr(node, "text").is_some() || !node.text.trim().is_empty() {
                Some(ElementKind::Text)
            } else if tree_attr(node, "src").is_some() || tree_attr(node, "image").is_some() {
                Some(ElementKind::Image)
            } else if tree_attr(node, "x").is_some()
                || tree_attr(node, "y").is_some()
                || tree_attr(node, "w").is_some()
                || tree_attr(node, "h").is_some()
                || tree_attr(node, "width").is_some()
                || tree_attr(node, "height").is_some()
                || tree_attr(node, "left").is_some()
                || tree_attr(node, "top").is_some()
            {
                Some(ElementKind::Rect)
            } else {
                None
            }
        }
    }
}

/// Node -> Element (children handled by the caller).
fn element_from_node(
    node: &XmlNode,
    parent: Option<&str>,
    diag: &mut Vec<Diagnostic>,
    design: &mut Design,
) -> Option<Element> {
    let (kind, mapped) = match ElementKind::from_tag(&node.tag) {
        Some(k) => (k, false),
        None => (fallback_kind_for_tag(&node.tag, node)?, true),
    };
    if mapped {
        diag.push(Diagnostic::new(
            format!("mapped unknown element <{}> as <{}>", node.tag, kind.tag()),
            0,
        ));
    }
    let mut e = Element::new(kind);
    e.parent = parent.map(|s| s.to_string());
    e.id = tree_attr(node, "id").unwrap_or_default();
    e.name = tree_attr(node, "name").unwrap_or_else(|| {
        if mapped {
            node.tag.clone()
        } else {
            kind.tag().to_string()
        }
    });
    e.x = tree_num(node, "x", diag)
        .or_else(|| tree_num(node, "left", diag))
        .unwrap_or(0.0);
    e.y = tree_num(node, "y", diag)
        .or_else(|| tree_num(node, "top", diag))
        .unwrap_or(0.0);
    e.z = tree_int(node, "z", diag).unwrap_or(0);
    e.w = tree_num(node, "w", diag)
        .or_else(|| tree_num(node, "width", diag))
        .unwrap_or(e.w);
    e.h = tree_num(node, "h", diag)
        .or_else(|| tree_num(node, "height", diag))
        .unwrap_or(e.h);
    if let Some(rot) = tree_num(node, "rotation", diag) {
        e.rotation = rot;
    }
    if let Some(op) = tree_num(node, "opacity", diag) {
        e.opacity = op.clamp(0.0, 1.0);
    }
    if let Some(v) = tree_bool(node, "visible") {
        e.visible = v;
    }
    if let Some(v) = tree_bool(node, "locked") {
        e.locked = v;
    }
    if let Some(v) = tree_attr(node, "tonal") {
        e.fill = ColorRef::parse(&v);
    }
    if let Some(v) = tree_attr(node, "stroke") {
        e.stroke = ColorRef::parse(&v);
    }
    if let Some(v) = tree_num(node, "strokeWidth", diag) {
        e.stroke_w = v;
    }
    if let Some(v) = tree_attr(node, "radius") {
        e.radius = if v.trim().eq_ignore_ascii_case("full") {
            -1.0
        } else {
            v.trim().parse().unwrap_or(0.0)
        };
    }
    if let Some(v) = tree_int(node, "sides", diag) {
        e.sides = v.clamp(3, 32) as u8;
    }
    if let Some(v) = tree_num(node, "exponent", diag) {
        e.exponent = v.clamp(2.0, 12.0);
    }
    // text
    if let Some(v) = tree_attr(node, "text") {
        e.text = v;
    } else if !node.text.trim().is_empty() {
        e.text = node.text.trim().to_string();
    }
    if let Some(v) = tree_attr(node, "role") {
        e.type_role = if v.eq_ignore_ascii_case("none") {
            None
        } else {
            Some(v)
        };
    }
    if let Some(v) = tree_num(node, "fontSize", diag) {
        e.font_size = v;
    }
    if let Some(v) = tree_bool(node, "bold") {
        e.bold = v;
    }
    if let Some(v) = tree_bool(node, "italic") {
        e.italic = v;
    }
    if let Some(v) = tree_attr(node, "weight") {
        if let Some(weight) = crate::typography::weight_from_str(&v) {
            e.bold = weight >= 600;
        }
    }
    if let Some(v) = tree_attr(node, "on") {
        e.color = ColorRef::parse(&v);
    }
    if let Some(v) = tree_attr(node, "align") {
        e.align = AlignH::from_str(&v);
    }
    if let Some(v) = tree_attr(node, "valign") {
        e.valign = AlignV::from_str(&v);
    }
    if let Some(v) = tree_num(node, "lineHeight", diag) {
        e.line_height_factor = v.max(0.1);
    }
    if let Some(v) = tree_attr(node, "src") {
        e.src = Some(v);
        if e.text.is_empty() {
            e.text = e.src.clone().unwrap_or_default();
        }
    }
    if let Some(v) = tree_attr(node, "component") {
        e.component = Some(v);
    }
    if e.id.is_empty() {
        e.id = design.fresh_id("e");
    }
    Some(e)
}

fn animation_from_node(
    node: &XmlNode,
    diag: &mut Vec<Diagnostic>,
    design: &mut Design,
) -> Option<Animation> {
    let target = tree_attr(node, "target").or_else(|| tree_attr(node, "for"))?;
    let mut a = Animation::new(target);
    a.id = tree_attr(node, "id").unwrap_or_default();
    a.name = tree_attr(node, "name").unwrap_or_else(|| "Animation".into());
    a.token = tree_attr(node, "token").unwrap_or_else(|| "expressive_default_spatial".into());
    if design.motion_token(&a.token).is_none() {
        diag.push(Diagnostic::new(
            format!("animation `{}`: unknown motion token `{}`", a.name, a.token),
            0,
        ));
    }
    a.duration_ms = tree_num(node, "duration", diag);
    a.delay_ms = tree_num(node, "delay", diag).unwrap_or(0.0);
    if let Some(t) = tree_attr(node, "trigger") {
        a.trigger = Trigger::from_str(&t);
    }
    if let Some(v) = tree_bool(node, "enabled") {
        a.enabled = v;
    }
    a.spans.clear();
    for prop in AnimProp::ALL {
        if let Some(raw) = tree_attr(node, prop.xml_name()) {
            if let Some((from, to)) = parse_span(&raw) {
                a.spans.push((prop, from, to));
            } else if let Ok(value) = raw.trim().parse::<f32>() {
                a.spans.push((prop, value, value));
            } else {
                diag.push(Diagnostic::new(
                    format!(
                        "animation `{}`: span `{}` should be `from:to` ({raw})",
                        a.name,
                        prop.xml_name()
                    ),
                    0,
                ));
            }
        }
    }
    if a.spans.is_empty() {
        diag.push(Diagnostic::new(
            format!("animation `{}` has no properties to animate", a.name),
            0,
        ));
    }
    if a.id.is_empty() {
        a.id = design.fresh_id("a");
    }
    Some(a)
}

// ── saving ──────────────────────────────────────────────────────────────

/// Serialize a design to pretty-printed XML with a UTF-8 declaration.
pub fn save_fxd(design: &Design) -> String {
    save_fxd_impl(design, false)
}

/// Export design as XML with artboard-relative coordinates for all elements.
pub fn save_xml_export(design: &Design) -> String {
    save_fxd_impl(design, true)
}

fn save_fxd_impl(design: &Design, export_abs: bool) -> String {
    let mut w = Writer::new_with_indent(Vec::new(), b' ', 2);
    let _ = w.write_event(Event::Decl(BytesDecl::new("1.0", Some("UTF-8"), None)));
    let mut root = BytesStart::new("FXD");
    root.push_attribute(("version", "1.0"));
    let _ = w.write_event(Event::Start(root));

    // <Design .../>
    let mut design_tag = BytesStart::new("Design");
    design_tag.push_attribute(("name", design.name.as_str()));
    design_tag.push_attribute(("width", design.artboard.width.to_string().as_str()));
    design_tag.push_attribute(("height", design.artboard.height.to_string().as_str()));
    if !matches!(design.artboard.background, ColorRef::None) {
        design_tag.push_attribute(("background", design.artboard.background.to_xml().as_str()));
    }
    if design.artboard.radius > 0.0 {
        design_tag.push_attribute(("radius", design.artboard.radius.to_string().as_str()));
    }
    design_tag.push_attribute(("scheme", design.scheme.label().to_lowercase().as_str()));
    design_tag.push_attribute(("mode", if design.dark { "dark" } else { "light" }));
    let _ = w.write_event(Event::Empty(design_tag));

    // <Motion>
    if !design.motion.is_empty() {
        let _ = w.write_event(Event::Start(BytesStart::new("Motion")));
        for (name, token) in &design.motion {
            let mut t = BytesStart::new("Token");
            t.push_attribute(("name", name.as_str()));
            t.push_attribute(("duration", token.duration_ms.to_string().as_str()));
            let bezier = token
                .bezier
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(",");
            t.push_attribute(("bezier", bezier.as_str()));
            let spring = format!("{},{}", token.spring_response_ms, token.spring_damping);
            t.push_attribute(("spring", spring.as_str()));
            let _ = w.write_event(Event::Empty(t));
        }
        let _ = w.write_event(Event::End(BytesEnd::new("Motion")));
    }

    // <Components>
    if !design.components.is_empty() {
        let _ = w.write_event(Event::Start(BytesStart::new("Components")));
        for comp in &design.components {
            let mut c = BytesStart::new("Component");
            c.push_attribute(("id", comp.id.as_str()));
            c.push_attribute(("name", comp.name.as_str()));
            c.push_attribute(("width", comp.width.to_string().as_str()));
            c.push_attribute(("height", comp.height.to_string().as_str()));
            let _ = w.write_event(Event::Start(c));
            for el in &comp.elements {
                // Component definitions keep component-local coordinates; only
                // the placed <Elements> are exported artboard-relative.
                write_element(&mut w, el, design, &comp.elements, false);
            }
            let _ = w.write_event(Event::End(BytesEnd::new("Component")));
        }
        let _ = w.write_event(Event::End(BytesEnd::new("Components")));
    }

    // <Elements>
    if !design.elements.is_empty() {
        let _ = w.write_event(Event::Start(BytesStart::new("Elements")));
        if export_abs {
            // Export as a flat list with artboard-relative coordinates.
            for el in &design.elements {
                write_element(&mut w, el, design, &design.elements, true);
            }
        } else {
            for el in &design.elements {
                if el.parent.is_none() {
                    write_element_tree(&mut w, el, design);
                }
            }
        }
        let _ = w.write_event(Event::End(BytesEnd::new("Elements")));
    }

    // <Animate> entries
    for a in &design.animations {
        let mut t = BytesStart::new("Animate");
        t.push_attribute(("id", a.id.as_str()));
        t.push_attribute(("name", a.name.as_str()));
        t.push_attribute(("target", a.target.as_str()));
        t.push_attribute(("token", a.token.as_str()));
        if a.duration_ms.is_some() {
            let dur = a.duration_ms.unwrap_or_default().to_string();
            t.push_attribute(("duration", dur.as_str()));
        }
        if a.delay_ms != 0.0 {
            t.push_attribute(("delay", a.delay_ms.to_string().as_str()));
        }
        if a.trigger != Trigger::OnLoad {
            t.push_attribute(("trigger", a.trigger.as_str()));
        }
        if !a.enabled {
            t.push_attribute(("enabled", "false"));
        }
        for (prop, from, to) in &a.spans {
            t.push_attribute((prop.xml_name(), format!("{from}:{to}").as_str()));
        }
        let _ = w.write_event(Event::Empty(t));
    }

    let _ = w.write_event(Event::End(BytesEnd::new("FXD")));
    String::from_utf8(w.into_inner()).unwrap_or_default()
}

fn write_element_tree(w: &mut Writer<Vec<u8>>, el: &Element, design: &Design) {
    write_element(w, el, design, &design.elements, false);
}

fn write_element(w: &mut Writer<Vec<u8>>, el: &Element, design: &Design, pool: &[Element], export_abs: bool) {
    let mut tag = BytesStart::new(el.kind.tag());
    tag.push_attribute(("id", el.id.as_str()));
    if el.name != el.kind.tag() {
        tag.push_attribute(("name", el.name.as_str()));
    }
    let (x, y) = if export_abs {
        let p = design.abs_pos(&el.id);
        (p.x, p.y)
    } else {
        (el.x, el.y)
    };
    tag.push_attribute(("x", fmt(x).as_str()));
    tag.push_attribute(("y", fmt(y).as_str()));
    if el.z != 0 {
        tag.push_attribute(("z", el.z.to_string().as_str()));
    }
    if el.kind != crate::element::ElementKind::Line {
        tag.push_attribute(("w", fmt(el.w).as_str()));
        tag.push_attribute(("h", fmt(el.h).as_str()));
    } else {
        tag.push_attribute(("w", fmt(el.w).as_str()));
    }
    if el.rotation != 0.0 {
        tag.push_attribute(("rotation", fmt(el.rotation).as_str()));
    }
    if el.opacity != 1.0 {
        tag.push_attribute(("opacity", fmt(el.opacity).as_str()));
    }
    if !el.visible {
        tag.push_attribute(("visible", "false"));
    }
    if el.locked {
        tag.push_attribute(("locked", "true"));
    }
    if el.kind != ElementKind::Line {
        if !matches!(el.fill, ColorRef::None) {
            tag.push_attribute(("tonal", el.fill.to_xml().as_str()));
        }
    } else if el.stroke_w == 0.0 {
        // lines default to their stroke color
        if let ColorRef::Role(_) = el.fill {
            tag.push_attribute(("stroke", el.fill.to_xml().as_str()));
        }
    }
    if !matches!(el.stroke, ColorRef::None) {
        tag.push_attribute(("stroke", el.stroke.to_xml().as_str()));
    }
    if el.stroke_w > 0.0 {
        tag.push_attribute(("strokeWidth", fmt(el.stroke_w).as_str()));
    }
    if el.radius != 0.0 {
        if el.radius < 0.0 {
            tag.push_attribute(("radius", "full"));
        } else {
            tag.push_attribute(("radius", fmt(el.radius).as_str()));
        }
    }
    if el.kind.has_sides() {
        tag.push_attribute(("sides", el.sides.to_string().as_str()));
    }
    if el.kind == ElementKind::Squircle && el.exponent != 4.0 {
        tag.push_attribute(("exponent", fmt(el.exponent).as_str()));
    }
    match el.kind {
        ElementKind::Text => {
            tag.push_attribute(("on", el.color.to_xml().as_str()));
            if let Some(role) = &el.type_role {
                tag.push_attribute(("role", role.as_str()));
            }
            if el.type_role.is_none() {
                tag.push_attribute(("fontSize", fmt(el.font_size).as_str()));
            }
            if el.bold {
                tag.push_attribute(("weight", "semibold"));
            }
            if el.italic {
                tag.push_attribute(("italic", "true"));
            }
            if el.align != AlignH::Left || el.valign != AlignV::Center {
                tag.push_attribute(("align", el.align.as_str()));
                tag.push_attribute(("valign", el.valign.as_str()));
            }
            if el.text.contains('\n') {
                let _ = w.write_event(Event::Start(tag));
                let _ = w.write_event(Event::Text(BytesText::new(&el.text)));
                let _ = w.write_event(Event::End(BytesEnd::new(el.kind.tag())));
            } else {
                tag.push_attribute(("text", el.text.as_str()));
                let _ = w.write_event(Event::Empty(tag));
            }
            return;
        }
        ElementKind::Group => {
            if !export_abs {
                // Saved .fxd files keep groups nested with local coordinates.
                let _ = w.write_event(Event::Start(tag));
                for child in pool
                    .iter()
                    .filter(|c| c.parent.as_deref() == Some(el.id.as_str()))
                {
                    write_element(w, child, design, pool, false);
                }
                let _ = w.write_event(Event::End(BytesEnd::new("Group")));
                return;
            }
            // Flat XML export emits every element once, so groups are empty
            // tags here and children are written by the top-level loop.
        }
        ElementKind::Image => {
            if let Some(src) = &el.src {
                tag.push_attribute(("src", src.as_str()));
            }
        }
        ElementKind::Instance => {
            if let Some(comp) = &el.component {
                tag.push_attribute(("component", comp.as_str()));
            }
        }
        _ => {}
    }
    let _ = w.write_event(Event::Empty(tag));
}

fn fmt(v: f32) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Serialize just one element subtree (the inspector's XML tab).
pub fn element_to_xml(el: &Element, design: &Design) -> String {
    let mut w = Writer::new_with_indent(Vec::new(), b' ', 2);
    write_element(&mut w, el, design, &design.elements, false);
    String::from_utf8(w.into_inner()).unwrap_or_default()
}

/// Count how many built-in tokens are present (used by the examiner stats).
#[allow(dead_code)]
pub fn builtin_token_count() -> usize {
    BUILTIN_TOKENS.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::element::ElementKind;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<FXD version="1.0">
  <Design name="Round trip" width="800" height="600" background="SURFACE" scheme="expressive" mode="dark" radius="0"/>
  <Motion/>
  <Elements>
    <Rect id="hero" name="Hero" x="0" y="0" z="1" w="800" h="240" tonal="PRIMARY_CONTAINER" radius="0"/>
    <Text id="title" x="64" y="96" z="2" w="600" role="DisplayLarge" on="ON_PRIMARY_CONTAINER" text="A &lt;b&gt;bold&lt;/b&gt; &amp; fancy title"/>
    <Group id="g1" name="Card" x="64" y="300" z="3" w="300" h="120">
      <Ellipse id="dot" x="0" y="0" w="64" h="64" tonal="SECONDARY" radius="full"/>
    </Group>
    <Cookie id="cookie" x="500" y="300" z="4" w="160" h="160" tonal="TERTIARY_CONTAINER" sides="9"/>
    <Line id="ln" x="100" y="500" z="5" w="200" stroke="OUTLINE" strokeWidth="2"/>
  </Elements>
  <Animate id="a1" target="title" token="expressive_default_spatial" opacity="0:1" offset_y="24:0"/>
</FXD>
"#;

    #[test]
    fn round_trip_preserves_the_document() {
        let outcome = load_fxd(SAMPLE);
        assert!(outcome.design.is_some(), "{:?}", outcome.diagnostics);
        let design = outcome.design.unwrap();
        assert_eq!(design.name, "Round trip");
        assert_eq!(design.scheme, Scheme::Expressive);
        assert!(design.dark);
        assert_eq!(design.artboard.width, 800.0);
        assert_eq!(design.elements.len(), 6);

        let title = design.elem("title").unwrap();
        assert_eq!(title.text, "A <b>bold</b> & fancy title"); // entities decoded once
        assert_eq!(title.type_role.as_deref(), Some("DisplayLarge"));

        let dot = design.elem("dot").unwrap();
        assert_eq!(dot.parent.as_deref(), Some("g1"));
        assert_eq!(dot.radius, -1.0);

        let cookie = design.elem("cookie").unwrap();
        assert_eq!(cookie.sides, 9);

        let saved = save_fxd(&design);
        let re = load_fxd(&saved);
        assert!(re.design.is_some(), "{:?}", re.diagnostics);
        let d2 = re.design.unwrap();
        assert_eq!(d2.elements.len(), design.elements.len());
        let t2 = d2.elem("title").unwrap();
        assert_eq!(t2.text, title.text);
        let dot2 = d2.elem("dot").unwrap();
        assert_eq!(dot2.parent.as_deref(), Some("g1"));
        assert_eq!(d2.animations.len(), 1);
        assert_eq!(d2.animations[0].target, "title");
        assert_eq!(d2.animations[0].spans.len(), 2);
    }

    #[test]
    fn element_grouping_survives_through_xml() {
        let out = load_fxd(SAMPLE).design.unwrap();
        let xml = save_fxd(&out);
        assert!(xml.contains("<Group"), "groups serialize: {xml}");
        assert!(xml.contains("<Ellipse id=\"dot\""), "children nest: {xml}");
        let back = load_fxd(&xml).design.unwrap();
        assert_eq!(back.elem("dot").unwrap().parent.as_deref(), Some("g1"));
    }

    #[test]
    fn animations_load_with_tokens_and_spans() {
        let out = load_fxd(SAMPLE).design.unwrap();
        let a = &out.animations[0];
        assert_eq!(a.token, "expressive_default_spatial");
        assert!(a.spans.contains(&(AnimProp::Opacity, 0.0, 1.0)));
        assert!(a.spans.contains(&(AnimProp::OffsetY, 24.0, 0.0)));
    }

    #[test]
    fn bad_root_reports_error() {
        let outcome = load_fxd("<html><body>nope</body></html>");
        assert!(outcome.design.is_none());
        assert!(!outcome.diagnostics.is_empty());
    }

    #[test]
    fn malformed_xml_reports_no_design() {
        let outcome = load_fxd("<FXD><Rect></FXD>");
        assert!(outcome.design.is_none());
        assert!(!outcome.diagnostics.is_empty());
    }

    #[test]
    fn defaults_load_with_builtin_motion() {
        let out = load_fxd("<FXD version=\"1.0\"/>");
        assert!(out.design.is_some());
        let d = out.design.unwrap();
        assert_eq!(d.motion.len(), BUILTIN_TOKENS.len());
        assert_eq!(d.artboard.width, 1280.0);
    }

    #[test]
    fn text_content_element_loads() {
        let xml =
            r#"<FXD><Elements><Text id="t1" role="BodyMedium">Hello world</Text></Elements></FXD>"#;
        let d = load_fxd(xml).design.unwrap();
        assert_eq!(d.elem("t1").unwrap().text, "Hello world");
    }

    #[test]
    fn bundled_sample_loads() {
        // the sample shipped with the app must parse into a full design
        let out = load_fxd(include_str!("../assets/samples/landing.fxd"));
        assert!(out.design.is_some(), "{:?}", out.diagnostics);
        let d = out.design.unwrap();
        assert!(d.elements.len() >= 6);
        assert_eq!(d.components.len(), 3);
        assert_eq!(d.animations.len(), 5);
        assert!(d.elements.iter().any(|e| e.kind == ElementKind::Instance));
        // every animation target must exist
        for a in &d.animations {
            assert!(d.elem(&a.target).is_some(), "missing target {}", a.target);
        }
        // motion tokens resolved with the expressive values
        let token = d.motion_token("expressive_fast_spatial").unwrap();
        assert_eq!(token.duration_ms, 350.0);
        assert_eq!(token.bezier[1], 1.67);
    }

    #[test]
    fn duplicate_ids_get_reassigned() {
        let xml = r#"<FXD><Elements>
            <Rect id="dupe" x="0" y="0" w="10" h="10"/>
            <Rect id="dupe" x="0" y="0" w="10" h="10"/>
        </Elements></FXD>"#;
        let d = load_fxd(xml).design.unwrap();
        let ids: Vec<&str> = d.elements.iter().map(|e| e.id.as_str()).collect();
        assert_ne!(ids[0], ids[1]);
    }

    // ── load_any: the lenient XML importer ──────────────────────────────

    #[test]
    fn import_accepts_a_full_fxd_document() {
        let out = load_any(SAMPLE);
        assert!(out.design.is_some(), "{:?}", out.diagnostics);
        assert_eq!(out.design.unwrap().name, "Round trip");
    }

    #[test]
    fn import_accepts_a_bare_design_root() {
        let xml = r#"<Design name="Bare" width="360" height="640" mode="dark">
            <Elements>
                <Rect id="bg" x="0" y="0" w="360" h="640" tonal="SURFACE"/>
                <Text id="hi" x="24" y="48" w="300" text="Hello" on="ON_SURFACE"/>
            </Elements>
        </Design>"#;
        let out = load_any(xml);
        assert!(out.design.is_some(), "{:?}", out.diagnostics);
        let d = out.design.unwrap();
        assert_eq!(d.name, "Bare");
        assert_eq!(d.artboard.width, 360.0);
        assert_eq!(d.artboard.height, 640.0);
        assert!(d.dark);
        assert_eq!(d.elements.len(), 2);
    }

    #[test]
    fn import_accepts_loose_elements_under_a_foreign_root() {
        let xml = r#"<UI width="800" height="600">
            <Rect id="card" x="40" y="40" w="320" h="200" tonal="PRIMARY_CONTAINER" radius="16"/>
            <Text id="label" x="56" y="64" w="280" text="Imported" on="ON_PRIMARY_CONTAINER"/>
        </UI>"#;
        let out = load_any(xml);
        assert!(out.design.is_some(), "{:?}", out.diagnostics);
        let d = out.design.unwrap();
        // design-level attributes lifted from the foreign root
        assert_eq!(d.artboard.width, 800.0);
        assert_eq!(d.artboard.height, 600.0);
        assert_eq!(d.elements.len(), 2);
        assert!(d.elements.iter().any(|e| e.id == "card"));
    }

    #[test]
    fn import_accepts_a_single_element_document() {
        let xml = r#"<Rect id="solo" x="0" y="0" w="150" h="40" tonal="PRIMARY" radius="16"/>"#;
        let out = load_any(xml);
        assert!(out.design.is_some(), "{:?}", out.diagnostics);
        let d = out.design.unwrap();
        assert_eq!(d.elements.len(), 1);
        assert_eq!(d.elements[0].id, "solo");
    }

    #[test]
    fn import_still_loads_when_some_tags_are_unknown() {
        let xml = r#"<UI>
            <NotAnElement/>
            <Rect id="ok" x="0" y="0" w="10" h="10"/>
        </UI>"#;
        let out = load_any(xml);
        assert!(out.design.is_some(), "{:?}", out.diagnostics);
        assert_eq!(out.design.unwrap().elements.len(), 1);
        assert!(!out.diagnostics.is_empty());
    }

    #[test]
    fn import_of_broken_xml_reports_and_fails() {
        let out = load_any("<UI><Rect></UI>");
        assert!(out.design.is_none());
        assert!(!out.diagnostics.is_empty());
    }

    #[test]
    fn xml_export_is_flat_and_artboard_relative() {
        let xml = r#"<FXD><Elements>
            <Group id="g" x="40" y="50" w="100" h="60">
                <Rect id="child" x="10" y="10" w="20" h="20"/>
            </Group>
        </Elements></FXD>"#;
        let d = load_fxd(xml).design.unwrap();
        let out = save_xml_export(&d);
        assert_eq!(out.matches("id=\"child\"").count(), 1, "flat export must not duplicate children");
        assert!(out.contains("x=\"50\""), "child x should be artboard-relative: {out}");
        assert!(out.contains("y=\"60\""), "child y should be artboard-relative: {out}");
    }
}
