//! The element model: every node a design document can contain.

use crate::color::ColorRef;

/// The kind of an element. The tag name used in `.fxd` XML is the Debug form
/// without the `Kind::` prefix (`Rect`, `Ellipse`, `Text`, `Group`, ...).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ElementKind {
    Rect,
    Ellipse,
    Line,
    Text,
    Image,
    Group,
    Instance,
    /// M3 Expressive superellipse ("squircle") - the expressive signature.
    Squircle,
    /// M3 Expressive cookie shape (scalloped circle, `sides` scallops).
    Cookie,
    /// M3 Expressive soft burst (rounded star burst).
    Burst,
    Star,
    Polygon,
}

impl ElementKind {
    pub const ALL: [ElementKind; 12] = [
        ElementKind::Rect,
        ElementKind::Ellipse,
        ElementKind::Line,
        ElementKind::Text,
        ElementKind::Image,
        ElementKind::Group,
        ElementKind::Instance,
        ElementKind::Squircle,
        ElementKind::Cookie,
        ElementKind::Burst,
        ElementKind::Star,
        ElementKind::Polygon,
    ];

    pub fn tag(self) -> &'static str {
        match self {
            ElementKind::Rect => "Rect",
            ElementKind::Ellipse => "Ellipse",
            ElementKind::Line => "Line",
            ElementKind::Text => "Text",
            ElementKind::Image => "Image",
            ElementKind::Group => "Group",
            ElementKind::Instance => "Instance",
            ElementKind::Squircle => "Squircle",
            ElementKind::Cookie => "Cookie",
            ElementKind::Burst => "Burst",
            ElementKind::Star => "Star",
            ElementKind::Polygon => "Polygon",
        }
    }

    pub fn from_tag(tag: &str) -> Option<ElementKind> {
        ElementKind::ALL
            .iter()
            .copied()
            .find(|k| k.tag().eq_ignore_ascii_case(tag))
    }

    /// Kinds that use `sides` / `exponent`.
    pub fn has_sides(self) -> bool {
        matches!(
            self,
            ElementKind::Cookie | ElementKind::Burst | ElementKind::Star | ElementKind::Polygon
        )
    }

    pub fn has_shape_params(self) -> bool {
        self.has_sides() || self == ElementKind::Squircle
    }

    pub fn is_shape(self) -> bool {
        !matches!(self, ElementKind::Text | ElementKind::Group | ElementKind::Instance)
    }
}

/// Horizontal text alignment.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AlignH {
    Left,
    Center,
    Right,
}

impl AlignH {
    pub fn from_str(s: &str) -> AlignH {
        match s.trim().to_ascii_lowercase().as_str() {
            "center" | "middle" => AlignH::Center,
            "right" | "end" => AlignH::Right,
            _ => AlignH::Left,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            AlignH::Left => "left",
            AlignH::Center => "center",
            AlignH::Right => "right",
        }
    }
}

/// Vertical text alignment.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AlignV {
    Top,
    Center,
    Bottom,
}

impl AlignV {
    pub fn from_str(s: &str) -> AlignV {
        match s.trim().to_ascii_lowercase().as_str() {
            "center" | "middle" => AlignV::Center,
            "bottom" | "end" => AlignV::Bottom,
            _ => AlignV::Top,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            AlignV::Top => "top",
            AlignV::Center => "center",
            AlignV::Bottom => "bottom",
        }
    }
}

/// One node of the design tree. `x`/`y` are relative to the parent group
/// (or to the artboard origin when `parent` is `None`); `z` orders painting
/// among siblings (ascending).
#[derive(Clone, Debug)]
pub struct Element {
    pub id: String,
    pub name: String,
    pub kind: ElementKind,
    pub x: f32,
    pub y: f32,
    pub z: i64,
    pub w: f32,
    pub h: f32,
    /// Rotation in degrees, clockwise, around the element center.
    pub rotation: f32,
    /// Multiplies into the paint alpha (0..=1).
    pub opacity: f32,
    pub visible: bool,
    pub locked: bool,
    /// Parent group id (`None` = artboard root).
    pub parent: Option<String>,
    /// Fill (the `tonal` attribute in XML).
    pub fill: ColorRef,
    /// Outline color (the `stroke` attribute).
    pub stroke: ColorRef,
    pub stroke_w: f32,
    /// Corner radius in px; negative means "full" (stadium / circle).
    pub radius: f32,
    /// Point count for Cookie / Burst / Star / Polygon.
    pub sides: u8,
    /// Squircle exponent (2 = ellipse, 4 = classic squircle).
    pub exponent: f32,
    /// Text content / placeholder / label.
    pub text: String,
    /// M3 type role (`DisplayLarge`...). `None` = custom size.
    pub type_role: Option<String>,
    pub font_size: f32,
    pub bold: bool,
    pub italic: bool,
    /// Multiplier applied to the type role's line height (1.0 = default).
    pub line_height_factor: f32,
    /// Text color (the `on` attribute).
    pub color: ColorRef,
    pub align: AlignH,
    pub valign: AlignV,
    /// Image source path (Image kind).
    pub src: Option<String>,
    /// Referenced component id (Instance kind).
    pub component: Option<String>,
}

impl Element {
    /// A default element of `kind`, ready for `Design::add` to assign ids/z.
    pub fn new(kind: ElementKind) -> Element {
        let (w, h, fill) = match kind {
            ElementKind::Rect => (160.0, 100.0, ColorRef::role("primary")),
            ElementKind::Ellipse => (120.0, 120.0, ColorRef::role("secondary_container")),
            ElementKind::Line => (120.0, 0.0, ColorRef::None),
            ElementKind::Text => (220.0, 32.0, ColorRef::None),
            ElementKind::Image => (240.0, 160.0, ColorRef::role("surface_container")),
            ElementKind::Group => (160.0, 120.0, ColorRef::None),
            ElementKind::Instance => (160.0, 56.0, ColorRef::None),
            ElementKind::Squircle => (160.0, 160.0, ColorRef::role("tertiary_container")),
            ElementKind::Cookie => (160.0, 160.0, ColorRef::role("primary_container")),
            ElementKind::Burst => (200.0, 200.0, ColorRef::role("tertiary_container")),
            ElementKind::Star => (160.0, 160.0, ColorRef::role("error_container")),
            ElementKind::Polygon => (140.0, 140.0, ColorRef::role("secondary")),
        };
        Element {
            id: String::new(),
            name: kind.tag().to_string(),
            kind,
            x: 0.0,
            y: 0.0,
            z: 0,
            w,
            h,
            rotation: 0.0,
            opacity: 1.0,
            visible: true,
            locked: false,
            parent: None,
            fill,
            stroke: ColorRef::None,
            stroke_w: 0.0,
            radius: match kind {
                ElementKind::Image => 12.0,
                _ => 0.0,
            },
            sides: match kind {
                ElementKind::Cookie => 9,
                ElementKind::Burst => 12,
                ElementKind::Star => 5,
                _ => 3,
            },
            exponent: 4.0,
            text: match kind {
                ElementKind::Text => "Text".to_string(),
                ElementKind::Image => "image.png".to_string(),
                _ => String::new(),
            },
            type_role: match kind {
                ElementKind::Text => Some("BodyMedium".to_string()),
                _ => None,
            },
            font_size: 16.0,
            bold: false,
            italic: false,
            line_height_factor: 1.0,
            color: ColorRef::role("on_surface"),
            align: AlignH::Left,
            valign: AlignV::Center,
            src: match kind {
                ElementKind::Image => Some("image.png".to_string()),
                _ => None,
            },
            component: None,
        }
    }

    /// Rect corners in local (unrotated) space.
    #[allow(dead_code)]
    pub fn local_rect(&self) -> egui::Rect {
        egui::Rect::from_min_max(
            egui::pos2(self.x.min(self.x + self.w), self.y.min(self.y + self.h)),
            egui::pos2(
                (self.x + self.w).max(self.x),
                (self.y + self.h).max(self.y),
            ),
        )
    }
}

