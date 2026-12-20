//! The Material 3 type scale - the roles `.fxd` documents reference by name
//! (`role="DisplayLarge"`, `role="body_medium"`, ...). Sizes and line heights
//! follow the official M3 type ramp.

/// One type role of the M3 type scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeRole {
    pub size: f32,
    pub line_height: f32,
    /// 400 = regular, 500 = medium.
    pub weight: u16,
    pub name: &'static str,
    pub display: &'static str,
}

/// The M3 type scale (size / line-height / weight).
pub const TYPE_ROLES: [TypeRole; 15] = [
    TypeRole { size: 57.0, line_height: 64.0, weight: 400, name: "display_large", display: "DisplayLarge" },
    TypeRole { size: 45.0, line_height: 52.0, weight: 400, name: "display_medium", display: "DisplayMedium" },
    TypeRole { size: 36.0, line_height: 44.0, weight: 400, name: "display_small", display: "DisplaySmall" },
    TypeRole { size: 32.0, line_height: 40.0, weight: 400, name: "headline_large", display: "HeadlineLarge" },
    TypeRole { size: 28.0, line_height: 36.0, weight: 400, name: "headline_medium", display: "HeadlineMedium" },
    TypeRole { size: 24.0, line_height: 32.0, weight: 400, name: "headline_small", display: "HeadlineSmall" },
    TypeRole { size: 22.0, line_height: 28.0, weight: 400, name: "title_large", display: "TitleLarge" },
    TypeRole { size: 16.0, line_height: 24.0, weight: 500, name: "title_medium", display: "TitleMedium" },
    TypeRole { size: 14.0, line_height: 20.0, weight: 500, name: "title_small", display: "TitleSmall" },
    TypeRole { size: 16.0, line_height: 24.0, weight: 400, name: "body_large", display: "BodyLarge" },
    TypeRole { size: 14.0, line_height: 20.0, weight: 400, name: "body_medium", display: "BodyMedium" },
    TypeRole { size: 12.0, line_height: 16.0, weight: 400, name: "body_small", display: "BodySmall" },
    TypeRole { size: 14.0, line_height: 20.0, weight: 500, name: "label_large", display: "LabelLarge" },
    TypeRole { size: 12.0, line_height: 16.0, weight: 500, name: "label_medium", display: "LabelMedium" },
    TypeRole { size: 11.0, line_height: 16.0, weight: 500, name: "label_small", display: "LabelSmall" },
];

/// Look up a type role by any spelling (`DisplayLarge`, `display_large`,
/// `display-large`).
pub fn type_role(name: &str) -> Option<TypeRole> {
    let norm = crate::color::normalize_role(name);
    TYPE_ROLES
        .iter()
        .find(|r| r.name == norm || r.display.eq_ignore_ascii_case(name.trim()))
        .copied()
}

/// Font weight spelled the way FolaMC's XML writes it (`weight="semibold"`).
pub fn weight_from_str(s: &str) -> Option<u16> {
    match s.trim().to_ascii_lowercase().as_str() {
        "normal" | "regular" | "400" => Some(400),
        "medium" | "500" => Some(500),
        "semibold" | "600" => Some(600),
        "bold" | "700" => Some(700),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_roles_lookup_any_spelling() {
        for spelling in ["DisplayLarge", "display_large", "display-large", "DISPLAYLARGE"] {
            let r = type_role(spelling).unwrap();
            assert_eq!(r.size, 57.0);
        }
        assert_eq!(type_role("LabelLarge").unwrap().size, 14.0);
        assert!(type_role("nope").is_none());
    }

    #[test]
    fn weights_parse() {
        assert_eq!(weight_from_str("semibold"), Some(600));
        assert_eq!(weight_from_str("normal"), Some(400));
        assert_eq!(weight_from_str("heavy"), None);
    }
}
