//! Color roles of the Material 3 color system, resolved against the Baseline
//! and Expressive schemes (the same schemes FolaMC renders with, extracted
//! from gpui-kit-material - see `m3data.rs`).

use egui::Color32;

use crate::m3data::{BASELINE_DARK, BASELINE_LIGHT, EXPRESSIVE_DARK, EXPRESSIVE_LIGHT, ROLES};

/// The two shipped Material 3 schemes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scheme {
    Baseline,
    Expressive,
}

impl Scheme {
    pub const ALL: [Scheme; 2] = [Scheme::Baseline, Scheme::Expressive];

    pub fn label(self) -> &'static str {
        match self {
            Scheme::Baseline => "Baseline",
            Scheme::Expressive => "Expressive",
        }
    }

    fn light_row(self) -> &'static [u32; 52] {
        match self {
            Scheme::Baseline => &BASELINE_LIGHT,
            Scheme::Expressive => &EXPRESSIVE_LIGHT,
        }
    }

    fn dark_row(self) -> &'static [u32; 52] {
        match self {
            Scheme::Baseline => &BASELINE_DARK,
            Scheme::Expressive => &EXPRESSIVE_DARK,
        }
    }
}

/// Normalize any role spelling (`ON_SURFACE`, `on-surface`, `OnSurface`)
/// to the canonical snake_case form used by `ROLES`.
///
/// SCREAMING_SNAKE splits on `_` first (so every word is not treated as a
/// camelCase run); PascalCase / camelCase words then split at the
/// lowercase-to-uppercase boundary.
pub fn normalize_role(name: &str) -> String {
    let raw = name.trim().trim_matches('"');
    let mut out = String::with_capacity(raw.len() + 4);
    for (si, segment) in raw.split('_').enumerate() {
        if si > 0 {
            out.push('_');
        }
        let mut prev_lower = false;
        for ch in segment.chars() {
            if ch.is_ascii_uppercase() {
                if prev_lower {
                    out.push('_');
                }
                prev_lower = false;
                out.push(ch.to_ascii_lowercase());
            } else if ch == '-' || ch == '.' || ch == ' ' || ch == '/' {
                out.push('_');
                prev_lower = false;
            } else {
                out.push(ch.to_ascii_lowercase());
                prev_lower = true;
            }
        }
    }
    while out.contains("__") {
        out = out.replace("__", "_");
    }
    out.trim_matches('_').to_string()
}

/// Aliases the Figma Material 3 kit ships on top of the reference roles.
const ROLE_ALIASES: [(&str, &str); 4] = [
    ("background", "surface"),
    ("on_background", "on_surface"),
    ("surface_tint", "primary"),
    ("surface_tint_color", "primary"),
];

/// Index of a role in the reference table (after normalization + aliases).
pub fn role_index(role: &str) -> Option<usize> {
    let norm = normalize_role(role);
    if let Some(i) = ROLES.iter().position(|r| *r == norm) {
        return Some(i);
    }
    ROLE_ALIASES
        .iter()
        .find(|(alias, _)| *alias == norm)
        .and_then(|(_, target)| ROLES.iter().position(|r| r == target))
}

/// Resolve a color role name against a scheme + mode. `None` when unknown.
pub fn resolve_role(role: &str, scheme: Scheme, dark: bool) -> Option<Color32> {
    let idx = role_index(role)?;
    let row = if dark {
        scheme.dark_row()
    } else {
        scheme.light_row()
    };
    let rgb = row[idx];
    Some(Color32::from_rgb(
        (rgb >> 16) as u8,
        (rgb >> 8) as u8,
        rgb as u8,
    ))
}

/// Parse a hex literal (`#RRGGBB`, `RRGGBB`, `#AARRGGBB`).
pub fn parse_hex(s: &str) -> Option<Color32> {
    let s = s.trim().trim_start_matches('#').trim();
    if s.len() == 6 || s.len() == 8 {
        let v = u32::from_str_radix(s, 16).ok()?;
        if s.len() == 6 {
            return Some(Color32::from_rgb(
                (v >> 16) as u8,
                (v >> 8) as u8,
                v as u8,
            ));
        }
        let a = (v >> 24) as u8;
        return Some(Color32::from_rgba_unmultiplied(
            (v >> 16) as u8,
            (v >> 8) as u8,
            v as u8,
            a,
        ));
    }
    None
}

/// A color reference as written in XML: a role name (`PRIMARY` / `primary`),
/// a hex literal (`#6750A4`) or absent (`none` / empty).
#[derive(Clone, PartialEq, Debug)]
pub enum ColorRef {
    None,
    Role(String),
    Hex(Color32),
}

impl ColorRef {
    pub fn role(name: &str) -> ColorRef {
        ColorRef::Role(name.to_string())
    }

    #[allow(dead_code)]
    pub fn hex(c: Color32) -> ColorRef {
        ColorRef::Hex(c)
    }

    /// Parse a color attribute value. Empty / `none` -> `ColorRef::None`.
    pub fn parse(s: &str) -> ColorRef {
        let t = s.trim().trim_matches('"');
        if t.is_empty() || t.eq_ignore_ascii_case("none") || t.eq_ignore_ascii_case("transparent")
        {
            return ColorRef::None;
        }
        if t.starts_with('#') || (t.len() == 6 && t.chars().all(|c| c.is_ascii_hexdigit())) {
            if let Some(c) = parse_hex(t) {
                return ColorRef::Hex(c);
            }
        }
        ColorRef::Role(t.to_string())
    }

    /// Resolve against a scheme. `None` stays `None` (paint nothing).
    pub fn resolve(&self, scheme: Scheme, dark: bool) -> Option<Color32> {
        match self {
            ColorRef::None => None,
            ColorRef::Role(r) => resolve_role(r, scheme, dark),
            ColorRef::Hex(c) => Some(*c),
        }
    }

    /// The XML attribute value (roles in SCREAMING_SNAKE, like FolaMC XML).
    pub fn to_xml(&self) -> String {
        match self {
            ColorRef::None => String::new(),
            ColorRef::Role(r) => {
                crate::color::normalize_role(r).to_uppercase()
            }
            ColorRef::Hex(c) => format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b()),
        }
    }

    #[allow(dead_code)]
    pub fn label(&self) -> String {
        match self {
            ColorRef::None => "none".into(),
            ColorRef::Role(r) => r.clone(),
            ColorRef::Hex(c) => format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b()),
        }
    }
}

/// Multiply a color's alpha (no premultiplication bookkeeping - egui colors
/// are stored unpremultiplied in `Color32::from_rgb` form).
pub fn with_alpha(c: Color32, alpha: f32) -> Color32 {
    if alpha >= 1.0 {
        return c;
    }
    let a = (c.a() as f32 * alpha.clamp(0.0, 1.0)).round() as u8;
    egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_resolve_across_spellings() {
        for spelling in ["ON_SURFACE", "on-surface", "OnSurface", "on_surface"] {
            assert_eq!(role_index(spelling), role_index("on_surface"));
        }
        assert!(resolve_role("primary", Scheme::Baseline, false).is_some());
        assert!(resolve_role("BACKGROUND", Scheme::Baseline, false).is_some()); // alias
        assert!(role_index("not_a_role").is_none());
    }

    #[test]
    fn baseline_primary_is_official_purple() {
        // The official M3 baseline light primary: #6750A4.
        let c = resolve_role("primary", Scheme::Baseline, false).unwrap();
        assert_eq!((c.r(), c.g(), c.b()), (0x67, 0x50, 0xa4));
        let d = resolve_role("PRIMARY", Scheme::Baseline, true).unwrap();
        assert_eq!((d.r(), d.g(), d.b()), (0xd0, 0xbc, 0xff));
    }

    #[test]
    fn hex_parse() {
        assert_eq!(parse_hex("#6750A4"), Some(Color32::from_rgb(0x67, 0x50, 0xa4)));
        assert_eq!(parse_hex("6750a4"), Some(Color32::from_rgb(0x67, 0x50, 0xa4)));
        assert_eq!(parse_hex("zzz"), None);
    }

    #[test]
    fn alpha_multiplies() {
        let c = Color32::from_rgb(255, 100, 50);
        let a = with_alpha(c, 0.5);
        assert_eq!(a.a(), 128);
        assert_eq!(with_alpha(c, 1.5), c);
    }
}
