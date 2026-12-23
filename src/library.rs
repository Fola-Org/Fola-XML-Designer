//! The pre-installed Material 3 Expressive component library - the assets a
//! user pulls onto the canvas. Every component is a small group of primitive
//! elements styled with M3 color roles and the FolaMC corner-radius scale
//! (R_CHIP = 8, R_ROW = 14, R_CARD = 20) so dropped components land fully
//! themed: switching the document scheme re-themes the whole design.

use crate::color::ColorRef;
use crate::element::{AlignH, AlignV, Element, ElementKind};

/// Corner radii FolaMC's widget library uses.
pub const R_CHIP: f32 = 8.0;
#[allow(dead_code)]
pub const R_ROW: f32 = 14.0;
pub const R_CARD: f32 = 20.0;
/// M3E "full" (stadium) radius marker.
pub const R_FULL: f32 = -1.0;

/// A palette entry: name, category and a template builder.
pub struct LibraryItem {
    pub name: &'static str,
    pub category: &'static str,
    pub build: fn() -> ComponentTemplate,
}

/// A component template: size + child elements (relative coords, ids
/// assigned when the item is placed).
pub struct ComponentTemplate {
    pub width: f32,
    pub height: f32,
    pub elements: Vec<Element>,
}

pub const LIBRARY: &[LibraryItem] = &[
    // ── Buttons ──────────────────────────────────────────────────────────
    LibraryItem { name: "Filled Button", category: "Buttons", build: filled_button },
    LibraryItem { name: "Tonal Button", category: "Buttons", build: tonal_button },
    LibraryItem { name: "Outlined Button", category: "Buttons", build: outlined_button },
    LibraryItem { name: "Elevated Button", category: "Buttons", build: elevated_button },
    LibraryItem { name: "Text Button", category: "Buttons", build: text_button },
    LibraryItem { name: "FAB", category: "Buttons", build: fab },
    LibraryItem { name: "Extended FAB", category: "Buttons", build: extended_fab },
    LibraryItem { name: "Segmented Button", category: "Buttons", build: segmented_button },
    // ── Text fields ──────────────────────────────────────────────────────
    LibraryItem { name: "Outlined Text Field", category: "Text fields", build: outlined_text_field },
    LibraryItem { name: "Filled Text Field", category: "Text fields", build: filled_text_field },
    // ── Cards ────────────────────────────────────────────────────────────
    LibraryItem { name: "Elevated Card", category: "Cards", build: elevated_card },
    LibraryItem { name: "Filled Card", category: "Cards", build: filled_card },
    LibraryItem { name: "Outlined Card", category: "Cards", build: outlined_card },
    // ── Selection ────────────────────────────────────────────────────────
    LibraryItem { name: "Switch", category: "Selection", build: switch },
    LibraryItem { name: "Checkbox (checked)", category: "Selection", build: checkbox_checked },
    LibraryItem { name: "Radio (selected)", category: "Selection", build: radio_selected },
    LibraryItem { name: "Slider", category: "Selection", build: slider },
    // ── Progress / feedback ──────────────────────────────────────────────
    LibraryItem { name: "Linear Progress", category: "Progress & feedback", build: linear_progress },
    LibraryItem { name: "Ring", category: "Progress & feedback", build: progress_ring },
    LibraryItem { name: "Badge", category: "Progress & feedback", build: badge },
    LibraryItem { name: "Tooltip", category: "Progress & feedback", build: tooltip },
    LibraryItem { name: "Snackbar", category: "Progress & feedback", build: snackbar },
    // ── Chips ────────────────────────────────────────────────────────────
    LibraryItem { name: "Assist Chip", category: "Chips", build: assist_chip },
    LibraryItem { name: "Filter Chip (selected)", category: "Chips", build: filter_chip },
    // ── Navigation ───────────────────────────────────────────────────────
    LibraryItem { name: "Top App Bar", category: "Navigation", build: top_app_bar },
    LibraryItem { name: "Navigation Bar", category: "Navigation", build: navigation_bar },
    LibraryItem { name: "Navigation Rail", category: "Navigation", build: navigation_rail },
    LibraryItem { name: "Search Bar", category: "Navigation", build: search_bar },
    // ── Dialogs & sheets ─────────────────────────────────────────────────
    LibraryItem { name: "Dialog", category: "Dialogs & sheets", build: dialog },
    LibraryItem { name: "Bottom Sheet", category: "Dialogs & sheets", build: bottom_sheet },
    // ── Expressive shapes ────────────────────────────────────────────────
    LibraryItem { name: "Cookie 9", category: "Expressive shapes", build: cookie_9 },
    LibraryItem { name: "Cookie 12", category: "Expressive shapes", build: cookie_12 },
    LibraryItem { name: "Soft Burst 12", category: "Expressive shapes", build: soft_burst_12 },
    LibraryItem { name: "Flower", category: "Expressive shapes", build: flower },
    LibraryItem { name: "Squircle", category: "Expressive shapes", build: squircle },
    LibraryItem { name: "Pill", category: "Expressive shapes", build: pill },
    LibraryItem { name: "Arch", category: "Expressive shapes", build: arch },
    // ── Basics ───────────────────────────────────────────────────────────
    LibraryItem { name: "Divider", category: "Basics", build: divider },
];

// ── element helpers ─────────────────────────────────────────────────────

fn rect(x: f32, y: f32, w: f32, h: f32, tonal: &str) -> Element {
    let mut e = Element::new(ElementKind::Rect);
    e.x = x;
    e.y = y;
    e.w = w;
    e.h = h;
    e.fill = ColorRef::role(tonal);
    e
}

fn shadow_rect(x: f32, y: f32, w: f32, h: f32, radius: f32) -> Element {
    let mut e = rect(x, y, w, h, "none");
    // A soft elevation: translucent black behind the component.
    e.fill = ColorRef::Hex(egui::Color32::from_rgba_unmultiplied(0, 0, 0, 26));
    e.radius = radius;
    e
}

fn ellipse(x: f32, y: f32, w: f32, h: f32, tonal: &str) -> Element {
    let mut e = Element::new(ElementKind::Ellipse);
    e.x = x;
    e.y = y;
    e.w = w;
    e.h = h;
    e.fill = ColorRef::role(tonal);
    e
}

fn label(x: f32, y: f32, w: f32, text: &str, on: &str, role: &str) -> Element {
    let mut e = Element::new(ElementKind::Text);
    e.x = x;
    e.y = y;
    e.w = w;
    e.h = 20.0;
    e.text = text.to_string();
    e.color = ColorRef::role(on);
    e.type_role = Some(role.to_string());
    e.align = AlignH::Center;
    e.valign = AlignV::Center;
    e
}

fn button(fill: Option<&str>, stroke: Option<&str>, on: &str, text: &str) -> ComponentTemplate {
    let mut elements = Vec::new();
    let mut bg = rect(0.0, 0.0, 140.0, 40.0, fill.unwrap_or("none"));
    bg.radius = R_FULL;
    bg.fill = fill
        .map(ColorRef::role)
        .unwrap_or(ColorRef::None);
    if let Some(s) = stroke {
        bg.stroke = ColorRef::role(s);
        bg.stroke_w = 1.0;
    }
    elements.push(bg);
    elements.push(label(12.0, 10.0, 116.0, text, on, "LabelLarge"));
    ComponentTemplate { width: 140.0, height: 40.0, elements }
}

fn filled_button() -> ComponentTemplate {
    button(Some("primary"), None, "on_primary", "Filled")
}
fn tonal_button() -> ComponentTemplate {
    button(Some("secondary_container"), None, "on_secondary_container", "Tonal")
}
fn outlined_button() -> ComponentTemplate {
    button(None, Some("outline"), "primary", "Outlined")
}
fn elevated_button() -> ComponentTemplate {
    let mut t = button(Some("surface_container_low"), None, "primary", "Elevated");
    t.elements[0].radius = R_FULL;
    t.elements.insert(0, shadow_rect(0.0, 3.0, 140.0, 40.0, R_FULL));
    t
}
fn text_button() -> ComponentTemplate {
    button(None, None, "primary", "Text Button")
}

fn fab() -> ComponentTemplate {
    ComponentTemplate {
        width: 56.0,
        height: 56.0,
        elements: vec![
            {
                let mut e = rect(0.0, 0.0, 56.0, 56.0, "primary_container");
                e.radius = 16.0;
                e
            },
            {
                // "+" glyph from two bars
                let mut v = rect(26.0, 16.0, 4.0, 24.0, "on_primary_container");
                v.radius = 2.0;
                v
            },
            {
                let mut h = rect(16.0, 26.0, 24.0, 4.0, "on_primary_container");
                h.radius = 2.0;
                h
            },
        ],
    }
}

fn extended_fab() -> ComponentTemplate {
    let mut t = fab();
    let mut bg = rect(0.0, 0.0, 160.0, 56.0, "primary_container");
    bg.radius = 16.0;
    let mut lab = label(60.0, 18.0, 90.0, "Create", "on_primary_container", "LabelLarge");
    lab.align = AlignH::Left;
    let mut plus_v = rect(20.0, 16.0, 4.0, 24.0, "on_primary_container");
    plus_v.radius = 2.0;
    let mut plus_h = rect(10.0, 26.0, 24.0, 4.0, "on_primary_container");
    plus_h.radius = 2.0;
    t.width = 160.0;
    t.elements = vec![bg, plus_v, plus_h, lab];
    t
}

fn segmented_button() -> ComponentTemplate {
    let cell = |x: f32, w: f32, active: bool| -> Element {
        let mut e = rect(x, 0.0, w, 40.0, if active { "secondary_container" } else { "surface" });
        e.radius = if x == 0.0 { R_FULL } else if x + w >= 288.0 { R_FULL } else { 0.0 };
        e.stroke = ColorRef::role("outline");
        e.stroke_w = 1.0;
        e
    };
    let text = |x: f32, w: f32, active: bool, label_text: &'static str| -> Element {
        let l = label(x + 6.0, 10.0, w - 12.0, label_text, if active { "on_secondary_container" } else { "on_surface" }, "LabelLarge");
        l
    };
    ComponentTemplate {
        width: 288.0,
        height: 40.0,
        elements: vec![
            cell(0.0, 96.0, true),
            cell(96.0, 96.0, false),
            cell(192.0, 96.0, false),
            text(0.0, 96.0, true, "One"),
            text(96.0, 96.0, false, "Two"),
            text(192.0, 96.0, false, "Three"),
        ],
    }
}

// ── text fields ──────────────────────────────────────────────────────────

fn outlined_text_field() -> ComponentTemplate {
    let mut border = rect(0.0, 0.0, 280.0, 56.0, "surface");
    border.radius = 4.0;
    border.stroke = ColorRef::role("outline");
    border.stroke_w = 1.0;
    // The floating label "notch": a small surface rect over the border.
    let mut notch = rect(12.0, -8.0, 44.0, 16.0, "surface");
    notch.radius = 2.0;
    let mut lab = label(12.0, -8.0, 44.0, "Label", "primary", "LabelMedium");
    lab.h = 16.0;
    let mut ph = label(16.0, 18.0, 248.0, "Placeholder", "on_surface_variant", "BodyMedium");
    ph.align = AlignH::Left;
    ComponentTemplate { width: 280.0, height: 56.0, elements: vec![border, notch, lab, ph] }
}

fn filled_text_field() -> ComponentTemplate {
    let mut bg = rect(0.0, 0.0, 280.0, 56.0, "surface_container_highest");
    bg.radius = 4.0;
    let mut bottom = rect(0.0, 54.0, 280.0, 2.0, "on_surface_variant");
    bottom.radius = 1.0;
    let mut lab = label(16.0, 8.0, 248.0, "Label", "on_surface_variant", "LabelMedium");
    lab.align = AlignH::Left;
    let mut ph = label(16.0, 24.0, 248.0, "Placeholder", "on_surface", "BodyLarge");
    ph.align = AlignH::Left;
    ComponentTemplate { width: 280.0, height: 56.0, elements: vec![bg, bottom, lab, ph] }
}

// ── cards ────────────────────────────────────────────────────────────────

fn elevated_card() -> ComponentTemplate {
    let mut t = filled_card();
    t.elements.insert(0, shadow_rect(0.0, 4.0, 280.0, 160.0, R_CARD));
    let mut bg = rect(0.0, 0.0, 280.0, 160.0, "surface_container_low");
    bg.radius = R_CARD;
    t.elements[1] = bg;
    t
}

fn filled_card() -> ComponentTemplate {
    let mut bg = rect(0.0, 0.0, 280.0, 160.0, "surface_container_high");
    bg.radius = R_CARD;
    let mut title = label(24.0, 24.0, 232.0, "Filled card", "on_surface", "TitleMedium");
    title.align = AlignH::Left;
    let mut body = label(24.0, 56.0, 232.0, "Supporting text", "on_surface_variant", "BodyMedium");
    body.align = AlignH::Left;
    ComponentTemplate { width: 280.0, height: 160.0, elements: vec![bg, title, body] }
}

fn outlined_card() -> ComponentTemplate {
    let mut bg = rect(0.0, 0.0, 280.0, 160.0, "surface");
    bg.radius = R_CARD;
    bg.stroke = ColorRef::role("outline_variant");
    bg.stroke_w = 1.0;
    let mut title = label(24.0, 24.0, 232.0, "Outlined card", "on_surface", "TitleMedium");
    title.align = AlignH::Left;
    let mut body = label(24.0, 56.0, 232.0, "Supporting text", "on_surface_variant", "BodyMedium");
    body.align = AlignH::Left;
    ComponentTemplate { width: 280.0, height: 160.0, elements: vec![bg, title, body] }
}

// ── selection ───────────────────────────────────────────────────────────

fn switch() -> ComponentTemplate {
    ComponentTemplate {
        width: 52.0,
        height: 32.0,
        elements: vec![
            {
                let mut track = rect(0.0, 0.0, 52.0, 32.0, "surface_container_highest");
                track.radius = R_FULL;
                track.stroke = ColorRef::role("outline");
                track.stroke_w = 2.0;
                track
            },
            {
                let handle = ellipse(6.0, 8.0, 16.0, 16.0, "on_surface_variant");
                handle
            },
        ],
    }
}

fn checkbox_checked() -> ComponentTemplate {
    // 18x18 M3 checkbox with a drawn checkmark
    let mut box_bg = rect(0.0, 0.0, 18.0, 18.0, "primary");
    box_bg.radius = 2.0;
    let mut a = rect(4.0, 9.0, 5.0, 2.0, "on_primary");
    a.rotation = 45.0;
    let mut b = rect(7.0, 10.0, 9.0, 2.0, "on_primary");
    b.rotation = -45.0;
    ComponentTemplate { width: 18.0, height: 18.0, elements: vec![box_bg, a, b] }
}

fn radio_selected() -> ComponentTemplate {
    let mut outer = ellipse(0.0, 0.0, 20.0, 20.0, "none");
    outer.stroke = ColorRef::role("primary");
    outer.stroke_w = 2.0;
    let dot = ellipse(5.0, 5.0, 10.0, 10.0, "primary");
    ComponentTemplate { width: 20.0, height: 20.0, elements: vec![outer, dot] }
}

fn slider() -> ComponentTemplate {
    ComponentTemplate {
        width: 280.0,
        height: 44.0,
        elements: vec![
            {
                let mut track = rect(0.0, 20.0, 280.0, 4.0, "secondary_container");
                track.radius = 2.0;
                track
            },
            {
                let mut active = rect(0.0, 20.0, 140.0, 4.0, "primary");
                active.radius = 2.0;
                active
            },
            ellipse(130.0, 12.0, 20.0, 20.0, "primary"),
        ],
    }
}

// ── progress & feedback ──────────────────────────────────────────────────

fn linear_progress() -> ComponentTemplate {
    ComponentTemplate {
        width: 280.0,
        height: 4.0,
        elements: vec![
            {
                let mut track = rect(0.0, 0.0, 280.0, 4.0, "surface_container_highest");
                track.radius = R_FULL;
                track
            },
            {
                let mut bar = rect(0.0, 0.0, 140.0, 4.0, "primary");
                bar.radius = R_FULL;
                bar
            },
        ],
    }
}

fn progress_ring() -> ComponentTemplate {
    let mut track = ellipse(0.0, 0.0, 48.0, 48.0, "none");
    track.stroke = ColorRef::role("surface_container_highest");
    track.stroke_w = 4.0;
    ComponentTemplate { width: 48.0, height: 48.0, elements: vec![track] }
}

fn badge() -> ComponentTemplate {
    ComponentTemplate {
        width: 16.0,
        height: 16.0,
        elements: vec![
            ellipse(0.0, 0.0, 16.0, 16.0, "error"),
            label(0.0, -1.0, 16.0, "3", "on_error", "LabelMedium"),
        ],
    }
}

fn tooltip() -> ComponentTemplate {
    let mut bg = rect(0.0, 0.0, 96.0, 32.0, "inverse_surface");
    bg.radius = 4.0;
    let mut lab = label(0.0, 6.0, 96.0, "Tooltip", "inverse_on_surface", "LabelMedium");
    lab.h = 20.0;
    ComponentTemplate { width: 96.0, height: 32.0, elements: vec![bg, lab] }
}

fn snackbar() -> ComponentTemplate {
    let mut bg = rect(0.0, 0.0, 340.0, 48.0, "inverse_surface");
    bg.radius = 8.0;
    let mut msg = label(16.0, 14.0, 220.0, "Message sent", "inverse_on_surface", "BodyMedium");
    msg.align = AlignH::Left;
    let mut action = label(240.0, 14.0, 84.0, "Action", "inverse_primary", "LabelLarge");
    action.align = AlignH::Right;
    ComponentTemplate { width: 340.0, height: 48.0, elements: vec![bg, msg, action] }
}

// ── chips ────────────────────────────────────────────────────────────────

fn assist_chip() -> ComponentTemplate {
    let mut bg = rect(0.0, 0.0, 120.0, 32.0, "surface");
    bg.radius = R_CHIP;
    bg.stroke = ColorRef::role("outline_variant");
    bg.stroke_w = 1.0;
    let mut lab = label(16.0, 6.0, 88.0, "Assist", "on_surface", "LabelLarge");
    lab.h = 20.0;
    ComponentTemplate { width: 120.0, height: 32.0, elements: vec![bg, lab] }
}

fn filter_chip() -> ComponentTemplate {
    let mut bg = rect(0.0, 0.0, 130.0, 32.0, "secondary_container");
    bg.radius = R_CHIP;
    let mut a = rect(10.0, 15.0, 4.0, 2.0, "on_secondary_container");
    a.rotation = 45.0;
    let mut b = rect(13.0, 16.0, 9.0, 2.0, "on_secondary_container");
    b.rotation = -45.0;
    let mut lab = label(26.0, 6.0, 90.0, "Filter", "on_secondary_container", "LabelLarge");
    lab.h = 20.0;
    ComponentTemplate { width: 130.0, height: 32.0, elements: vec![bg, a, b, lab] }
}

// ── navigation ───────────────────────────────────────────────────────────

fn top_app_bar() -> ComponentTemplate {
    let mut bg = rect(0.0, 0.0, 480.0, 64.0, "surface");
    bg.radius = 0.0;
    let mut title = label(16.0, 22.0, 280.0, "Fola XML Designer", "on_surface", "TitleLarge");
    title.align = AlignH::Left;
    let mut action1 = ellipse(396.0, 16.0, 32.0, 32.0, "surface_container_high");
    let mut action2 = ellipse(436.0, 16.0, 32.0, 32.0, "surface_container_high");
    action1.radius = R_FULL;
    action2.radius = R_FULL;
    ComponentTemplate { width: 480.0, height: 64.0, elements: vec![bg, title, action1, action2] }
}

fn navigation_bar() -> ComponentTemplate {
    let bg = rect(0.0, 0.0, 480.0, 80.0, "surface");
    let item = |x: f32, active: bool, text: &'static str| -> Vec<Element> {
        let pill_w = 64.0;
        let mut out = Vec::new();
        if active {
            let mut pill = rect(x, 12.0, pill_w, 32.0, "secondary_container");
            pill.radius = R_FULL;
            out.push(pill);
        }
        let mut icon = ellipse(x + pill_w / 2.0 - 10.0, 18.0, 20.0, 20.0, if active { "on_secondary_container" } else { "on_surface_variant" });
        icon.w = 20.0;
        icon.h = 20.0;
        let mut lab = label(x, 48.0, pill_w, text, if active { "on_surface" } else { "on_surface_variant" }, "LabelMedium");
        lab.h = 16.0;
        out.push(icon);
        out.push(lab);
        out
    };
    let mut elements = vec![bg];
    elements.extend(item(24.0, true, "Home"));
    elements.extend(item(136.0, false, "Search"));
    elements.extend(item(248.0, false, "Design"));
    elements.extend(item(360.0, false, "You"));
    ComponentTemplate { width: 480.0, height: 80.0, elements }
}

fn navigation_rail() -> ComponentTemplate {
    let bg = rect(0.0, 0.0, 80.0, 480.0, "surface");
    let mut elements = vec![bg];
    for (i, active) in [true, false, false, false].iter().enumerate() {
        let y = 24.0 + i as f32 * 72.0;
        let pill_w = 56.0;
        if *active {
            let mut pill = rect(12.0, y, pill_w, 32.0, "secondary_container");
            pill.radius = R_FULL;
            elements.push(pill);
        }
        let mut icon = ellipse(28.0, y + 6.0, 20.0, 20.0, if *active { "on_secondary_container" } else { "on_surface_variant" });
        icon.w = 24.0;
        icon.h = 24.0;
        icon.x = 28.0;
        icon.y = y + 4.0;
        elements.push(icon);
    }
    ComponentTemplate { width: 80.0, height: 480.0, elements }
}

fn search_bar() -> ComponentTemplate {
    let mut bg = rect(0.0, 0.0, 360.0, 48.0, "surface_container");
    bg.radius = R_FULL;
    // magnifier: circle + handle line
    let mut lens = ellipse(16.0, 12.0, 20.0, 20.0, "none");
    lens.stroke = ColorRef::role("on_surface_variant");
    lens.stroke_w = 2.0;
    let mut handle = rect(31.0, 30.0, 10.0, 2.0, "on_surface_variant");
    handle.rotation = -45.0;
    let mut ph = label(52.0, 14.0, 280.0, "Search", "on_surface_variant", "BodyLarge");
    ph.align = AlignH::Left;
    ComponentTemplate { width: 360.0, height: 48.0, elements: vec![bg, lens, handle, ph] }
}

// ── dialogs & sheets ─────────────────────────────────────────────────────

fn dialog() -> ComponentTemplate {
    let mut scrim = rect(-140.0, -80.0, 600.0, 400.0, "#000000");
    scrim.opacity = 0.30;
    scrim.radius = 0.0;
    let mut panel = rect(0.0, 0.0, 320.0, 200.0, "surface_container_high");
    panel.radius = 28.0;
    let mut headline = label(24.0, 16.0, 272.0, "Dialog title", "on_surface", "HeadlineSmall");
    headline.align = AlignH::Left;
    let mut body = label(24.0, 64.0, 272.0, "Dialog body text goes here.", "on_surface_variant", "BodyMedium");
    body.align = AlignH::Left;
    let mut cancel = label(152.0, 152.0, 70.0, "Cancel", "primary", "LabelLarge");
    cancel.align = AlignH::Center;
    let mut ok = label(228.0, 152.0, 70.0, "Confirm", "primary", "LabelLarge");
    ok.align = AlignH::Center;
    ComponentTemplate { width: 320.0, height: 200.0, elements: vec![scrim, panel, headline, body, cancel, ok] }
}

fn bottom_sheet() -> ComponentTemplate {
    let mut scrim = rect(-140.0, -120.0, 760.0, 600.0, "#000000");
    scrim.opacity = 0.30;
    let mut panel = rect(0.0, 0.0, 480.0, 240.0, "surface_container_low");
    panel.radius = 28.0;
    let mut handle = rect(224.0, 12.0, 32.0, 4.0, "on_surface_variant");
    handle.radius = 2.0;
    let mut title = label(24.0, 40.0, 432.0, "Bottom sheet", "on_surface", "TitleLarge");
    title.align = AlignH::Left;
    let mut body = label(24.0, 88.0, 432.0, "Swipe up to expand.", "on_surface_variant", "BodyMedium");
    body.align = AlignH::Left;
    ComponentTemplate { width: 480.0, height: 240.0, elements: vec![scrim, panel, handle, title, body] }
}

fn divider() -> ComponentTemplate {
    let mut e = rect(0.0, 0.0, 280.0, 1.0, "outline_variant");
    e.radius = 0.5;
    ComponentTemplate { width: 280.0, height: 1.0, elements: vec![e] }
}

// ── expressive shapes ─────────────────────────────────────────────────────

fn expressive_shape(
    kind: ElementKind,
    w: f32,
    h: f32,
    role: &str,
    sides: u8,
    exponent: f32,
) -> ComponentTemplate {
    let mut e = Element::new(kind);
    e.x = 0.0;
    e.y = 0.0;
    e.w = w;
    e.h = h;
    e.fill = ColorRef::role(role);
    if kind.has_sides() {
        e.sides = sides;
    }
    if kind.has_shape_params() {
        e.exponent = exponent;
    }
    ComponentTemplate { width: w, height: h, elements: vec![e] }
}

fn cookie_9() -> ComponentTemplate {
    expressive_shape(ElementKind::Cookie, 120.0, 120.0, "primary_container", 9, 4.0)
}

fn cookie_12() -> ComponentTemplate {
    expressive_shape(ElementKind::Cookie, 120.0, 120.0, "secondary_container", 12, 4.0)
}

fn soft_burst_12() -> ComponentTemplate {
    expressive_shape(ElementKind::Burst, 140.0, 140.0, "tertiary_container", 12, 4.0)
}

fn squircle() -> ComponentTemplate {
    expressive_shape(ElementKind::Squircle, 120.0, 120.0, "tertiary_container", 3, 4.0)
}

fn flower() -> ComponentTemplate {
    // Six soft petals plus a contrasting center; a group so every part scales
    // together when the placed shape is resized.
    let petals = [
        (37.0, 5.0, 46.0, 46.0, "primary_container"),
        (65.0, 21.0, 46.0, 46.0, "secondary_container"),
        (65.0, 53.0, 46.0, 46.0, "primary_container"),
        (37.0, 69.0, 46.0, 46.0, "secondary_container"),
        (9.0, 53.0, 46.0, 46.0, "primary_container"),
        (9.0, 21.0, 46.0, 46.0, "secondary_container"),
    ];
    let mut elements = Vec::with_capacity(petals.len() + 1);
    for (i, (x, y, w, h, role)) in petals.into_iter().enumerate() {
        let mut petal = ellipse(x, y, w, h, role);
        petal.name = format!("Petal {}", i + 1);
        elements.push(petal);
    }
    let mut center = ellipse(42.0, 42.0, 36.0, 36.0, "tertiary");
    center.name = "Flower center".to_string();
    elements.push(center);
    ComponentTemplate { width: 120.0, height: 120.0, elements }
}

fn pill() -> ComponentTemplate {
    let mut e = rect(0.0, 0.0, 160.0, 80.0, "primary_container");
    e.name = "Pill".to_string();
    e.radius = R_FULL;
    ComponentTemplate { width: 160.0, height: 80.0, elements: vec![e] }
}

fn arch() -> ComponentTemplate {
    // A full circular crown overlapped by a straight-sided body reads as the
    // M3 Expressive arch while staying editable with existing primitives.
    let mut crown = ellipse(0.0, 0.0, 120.0, 120.0, "secondary_container");
    crown.name = "Arch crown".to_string();
    let mut body = rect(0.0, 60.0, 120.0, 100.0, "secondary_container");
    body.name = "Arch body".to_string();
    ComponentTemplate { width: 120.0, height: 160.0, elements: vec![crown, body] }
}

/// Every distinct category, in library order.
pub fn categories() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for item in LIBRARY {
        if !out.contains(&item.category) {
            out.push(item.category);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::element::ElementKind;

    #[test]
    fn every_item_builds_valid_elements() {
        for item in LIBRARY {
            let t = (item.build)();
            assert!(t.width.is_finite() && t.width > 0.0, "{} width", item.name);
            assert!(t.height.is_finite() && t.height >= 0.0, "{} height", item.name);
            assert!(!t.elements.is_empty(), "{} has no elements", item.name);
            for e in &t.elements {
                assert!(e.w.is_finite() && e.h.is_finite());
                assert!(e.x.is_finite() && e.y.is_finite());
            }
        }
    }

    #[test]
    fn buttons_use_the_full_radius() {
        let t = filled_button();
        assert_eq!(t.elements[0].radius, R_FULL);
        assert_eq!(t.elements[1].text, "Filled");
    }

    #[test]
    fn expressive_shapes_are_in_the_palette() {
        for name in [
            "Cookie 9",
            "Cookie 12",
            "Soft Burst 12",
            "Flower",
            "Squircle",
            "Pill",
            "Arch",
        ] {
            assert!(
                LIBRARY
                    .iter()
                    .any(|item| item.name == name && item.category == "Expressive shapes"),
                "{name} is missing from the expressive shapes palette"
            );
        }

        let cookie = LIBRARY.iter().find(|item| item.name == "Cookie 9").unwrap();
        let t = (cookie.build)();
        assert_eq!(t.elements[0].kind, ElementKind::Cookie);
        assert_eq!(t.elements[0].sides, 9);

        let burst = LIBRARY
            .iter()
            .find(|item| item.name == "Soft Burst 12")
            .unwrap();
        let t = (burst.build)();
        assert_eq!(t.elements[0].kind, ElementKind::Burst);
        assert_eq!(t.elements[0].sides, 12);

        let pill = LIBRARY.iter().find(|item| item.name == "Pill").unwrap();
        let t = (pill.build)();
        assert_eq!(t.elements[0].radius, R_FULL);
    }
}
