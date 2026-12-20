//! XML animations - the `.fxd` counterpart of FolaMC's `<Animate>` elements:
//! one animation per target node, one shared clock, every animated property
//! written as a `from:to` span and sampled along an M3 Expressive motion token.

use crate::motion::{builtin_token, sample_bezier, MotionToken};

/// A property an animation can interpolate, written `from:to` in XML.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnimProp {
    Opacity,
    OffsetX,
    OffsetY,
    Rotation,
    Scale,
    Radius,
    Width,
    Height,
}

impl AnimProp {
    pub const ALL: [AnimProp; 8] = [
        AnimProp::Opacity,
        AnimProp::OffsetX,
        AnimProp::OffsetY,
        AnimProp::Rotation,
        AnimProp::Scale,
        AnimProp::Radius,
        AnimProp::Width,
        AnimProp::Height,
    ];

    pub fn xml_name(self) -> &'static str {
        match self {
            AnimProp::Opacity => "opacity",
            AnimProp::OffsetX => "offset_x",
            AnimProp::OffsetY => "offset_y",
            AnimProp::Rotation => "rotation",
            AnimProp::Scale => "scale",
            AnimProp::Radius => "radius",
            AnimProp::Width => "width",
            AnimProp::Height => "height",
        }
    }

    #[allow(dead_code)]
    pub fn from_xml_name(name: &str) -> Option<AnimProp> {
        AnimProp::ALL
            .iter()
            .copied()
            .find(|p| p.xml_name().eq_ignore_ascii_case(name.trim()))
    }
}

/// What starts an animation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trigger {
    OnLoad,
    Loop,
    Click,
    Hover,
}

impl Trigger {
    pub const ALL: [Trigger; 4] = [Trigger::OnLoad, Trigger::Loop, Trigger::Click, Trigger::Hover];

    pub fn from_str(s: &str) -> Trigger {
        match s.trim().to_ascii_lowercase().as_str() {
            "loop" | "repeat" => Trigger::Loop,
            "click" | "onclick" | "press" => Trigger::Click,
            "hover" | "onhover" => Trigger::Hover,
            _ => Trigger::OnLoad,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Trigger::OnLoad => "onLoad",
            Trigger::Loop => "loop",
            Trigger::Click => "onClick",
            Trigger::Hover => "onHover",
        }
    }
}

/// One animation: a target, a motion token, and a set of `from:to` spans.
#[derive(Clone, Debug)]
pub struct Animation {
    pub id: String,
    pub name: String,
    /// Target element id.
    pub target: String,
    /// Motion token name (see `motion.rs`); falls back to
    /// `expressive_default_spatial`.
    pub token: String,
    /// Duration override in ms; `None` = the token's own duration.
    pub duration_ms: Option<f32>,
    pub delay_ms: f32,
    pub trigger: Trigger,
    pub enabled: bool,
    /// (property, from, to) triples, in declaration order.
    pub spans: Vec<(AnimProp, f32, f32)>,
}

impl Animation {
    pub fn new(target: impl Into<String>) -> Animation {
        Animation {
            id: String::new(),
            name: "Animation".to_string(),
            target: target.into(),
            token: "expressive_default_spatial".to_string(),
            duration_ms: None,
            delay_ms: 0.0,
            trigger: Trigger::OnLoad,
            enabled: true,
            spans: vec![(AnimProp::Opacity, 0.0, 1.0)],
        }
    }

    pub fn token_def(&self) -> MotionToken {
        builtin_token(&self.token).unwrap_or(crate::motion::EXPRESSIVE_DEFAULT_SPATIAL)
    }

    pub fn duration(&self) -> f32 {
        self.duration_ms.unwrap_or_else(|| self.token_def().duration_ms)
    }

    pub fn bezier(&self) -> [f32; 4] {
        self.token_def().bezier
    }

    #[allow(dead_code)]
    pub fn span_text(&self, prop: AnimProp) -> Option<String> {
        self.spans
            .iter()
            .find(|(p, _, _)| *p == prop)
            .map(|(_, a, b)| format!("{a}:{b}"))
    }

    /// Sample every span at wall time `t_ms`, easing included. The eased
    /// progress intentionally overshoots (`>1` control points) - that
    /// overshoot is the expressive bounce.
    pub fn sample(&self, t_ms: f32) -> Vec<(AnimProp, f32)> {
        let duration = self.duration().max(1.0);
        let delayed = t_ms - self.delay_ms;
        if delayed <= 0.0 {
            return self.spans.iter().map(|(p, a, _)| (*p, *a)).collect();
        }
        let raw = (delayed / duration).clamp(0.0, 1.0);
        let eased = sample_bezier(self.bezier(), raw);
        self.spans
            .iter()
            .map(|(p, a, b)| (*p, a + (b - a) * eased))
            .collect()
    }
}

/// Global playback state (the timeline's transport).
#[derive(Clone, Debug)]
pub struct Playback {
    /// Repeat everything forever (loop animations do this on their own).
    #[allow(dead_code)]
    pub loop_all: bool,
    pub start: std::time::Instant,
}

impl Playback {
    pub fn elapsed_ms(&self) -> f32 {
        self.start.elapsed().as_secs_f32() * 1000.0
    }
}

/// Parse a `from:to` span attribute (`opacity="0:1"`).
pub fn parse_span(s: &str) -> Option<(f32, f32)> {
    let s = s.trim();
    let (a, b) = s.split_once(':')?;
    let from: f32 = a.trim().parse().ok()?;
    let to: f32 = b.trim().parse().ok()?;
    Some((from, to))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_parse() {
        assert_eq!(parse_span("0:1"), Some((0.0, 1.0)));
        assert_eq!(parse_span(" 12 : -8 "), Some((12.0, -8.0)));
        assert_eq!(parse_span("junk"), None);
        assert_eq!(parse_span("0"), None);
    }

    #[test]
    fn sampling_starts_at_from_ends_at_to() {
        let mut a = Animation::new("e1");
        a.spans = vec![(AnimProp::OffsetY, 24.0, 0.0), (AnimProp::Opacity, 0.0, 1.0)];
        let t0 = a.sample(0.0);
        assert!(t0.iter().any(|(p, v)| *p == AnimProp::OffsetY && (v - 24.0).abs() < 1e-4));
        assert!(t0.iter().any(|(p, v)| *p == AnimProp::Opacity && *v == 0.0));
        let t1 = a.sample(a.duration() + 10.0);
        assert!(t1.iter().any(|(p, v)| *p == AnimProp::OffsetY && v.abs() < 1e-4));
        assert!(t1.iter().any(|(p, v)| *p == AnimProp::Opacity && (v - 1.0).abs() < 1e-4));
    }

    #[test]
    fn delay_holds_the_from_value() {
        let mut a = Animation::new("e1");
        a.delay_ms = 200.0;
        a.spans = vec![(AnimProp::Opacity, 0.0, 1.0)];
        let s = a.sample(100.0);
        assert!(s.iter().all(|(_, v)| *v == 0.0));
    }

    #[test]
    fn prop_names_round_trip() {
        for p in AnimProp::ALL {
            assert_eq!(AnimProp::from_xml_name(p.xml_name()), Some(p));
        }
        assert_eq!(AnimProp::from_xml_name("OFFSET_X"), Some(AnimProp::OffsetX));
    }
}
