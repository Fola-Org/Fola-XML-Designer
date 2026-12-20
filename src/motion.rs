//! Material 3 Expressive motion tokens - the same tokens, durations and
//! cubic-bezier curves FolaMC's declarative XML screens use, ported so `.fxd`
//! documents animate with the identical Fola expressive feel.
//!
//! M3 Expressive defines motion as springs, and publishes the cubic-bezier +
//! duration pair each spring resolves to on platforms that cannot run a
//! physical oscillator. Both voices live here:
//!
//! | token                     | bezier               | duration |
//! |---------------------------|----------------------|----------|
//! | `expressive_fast_spatial`   | 0.42, 1.67, 0.21, 0.90 | 350 ms |
//! | `expressive_default_spatial`| 0.38, 1.21, 0.22, 1.00 | 500 ms |
//! | `expressive_slow_spatial`  | 0.39, 1.29, 0.35, 0.98  | 650 ms |
//! | `expressive_fast_effects`   | 0.31, 0.94, 0.34, 1.00  | 150 ms |
//!
//! The `> 1` control points are the expressive overshoot: the curve travels
//! past 1.0 and settles back - the "bounce" a damped spring produces.
//! (Ported from FolaMC's `src/lib/ui-kit/src/xml/motion.rs`, GPL-3.0.)

/// One M3 Expressive motion token.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionToken {
    /// Duration of the resolved curve, in milliseconds.
    pub duration_ms: f32,
    /// CSS-style cubic-bezier control points (x1, y1, x2, y2).
    pub bezier: [f32; 4],
    /// The spring response the bezier pair was resolved from, in milliseconds.
    pub spring_response_ms: f32,
    /// The spring damping ratio the bezier pair was resolved from.
    pub spring_damping: f32,
}

/// Shared-axis screen changes, tab switches, quick entrances.
pub const EXPRESSIVE_FAST_SPATIAL: MotionToken = MotionToken {
    duration_ms: 350.0,
    bezier: [0.42, 1.67, 0.21, 0.90],
    spring_response_ms: 350.0,
    spring_damping: 0.80,
};

/// Page and section entrances - the default expressive spatial curve.
pub const EXPRESSIVE_DEFAULT_SPATIAL: MotionToken = MotionToken {
    duration_ms: 500.0,
    bezier: [0.38, 1.21, 0.22, 1.00],
    spring_response_ms: 500.0,
    spring_damping: 0.80,
};

/// Fullscreen layers and large shape morphs.
pub const EXPRESSIVE_SLOW_SPATIAL: MotionToken = MotionToken {
    duration_ms: 650.0,
    bezier: [0.39, 1.29, 0.35, 0.98],
    spring_response_ms: 650.0,
    spring_damping: 0.80,
};

/// Press feedback, quick state flips, small fades.
pub const EXPRESSIVE_FAST_EFFECTS: MotionToken = MotionToken {
    duration_ms: 150.0,
    bezier: [0.31, 0.94, 0.34, 1.00],
    spring_response_ms: 150.0,
    spring_damping: 1.00,
};

/// The M3 "standard" easing (kept alongside the expressive set).
pub const STANDARD: MotionToken = MotionToken {
    duration_ms: 300.0,
    bezier: [0.2, 0.0, 0.0, 1.0],
    spring_response_ms: 300.0,
    spring_damping: 1.0,
};

/// Every built-in token, in declaration order.
pub const BUILTIN_TOKENS: [(&str, MotionToken); 5] = [
    ("expressive_fast_spatial", EXPRESSIVE_FAST_SPATIAL),
    ("expressive_default_spatial", EXPRESSIVE_DEFAULT_SPATIAL),
    ("expressive_slow_spatial", EXPRESSIVE_SLOW_SPATIAL),
    ("expressive_fast_effects", EXPRESSIVE_FAST_EFFECTS),
    ("standard", STANDARD),
];

/// Look up a built-in token by name.
pub fn builtin_token(name: &str) -> Option<MotionToken> {
    BUILTIN_TOKENS
        .iter()
        .find(|(id, _)| *id == name)
        .map(|(_, token)| *token)
}

/// Resolve an easing name to a bezier. Accepts a built-in token name, one of
/// the M3 easing aliases, a raw `x1,y1,x2,y2` list, or `linear`.
pub fn resolve_easing(name: &str) -> [f32; 4] {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("linear") {
        return [0.0, 0.0, 1.0, 1.0];
    }
    if let Some(token) = builtin_token(trimmed) {
        return token.bezier;
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "standard" | "ease" => [0.2, 0.0, 0.0, 1.0],
        "decelerate" | "ease_out" | "ease-out" => [0.0, 0.0, 0.0, 1.0],
        "accelerate" | "ease_in" | "ease-in" => [0.3, 0.0, 1.0, 1.0],
        "emphasized" => [0.05, 0.7, 0.1, 1.0],
        "ease_in_out" | "ease-in-out" => [0.42, 0.0, 0.58, 1.0],
        _ => {
            // Raw "x1,y1,x2,y2"
            let parts: Vec<f32> = trimmed
                .split([',', ' '])
                .filter(|s| !s.is_empty())
                .filter_map(|s| s.parse().ok())
                .collect();
            if parts.len() == 4 {
                [parts[0], parts[1], parts[2], parts[3]]
            } else {
                EXPRESSIVE_DEFAULT_SPATIAL.bezier
            }
        }
    }
}

/// A CSS `cubic-bezier(x1, y1, x2, y2)` sampler.
///
/// `t` is progress along x, so the curve parameter is solved for `x(s) = t`
/// before y is sampled - otherwise the curve reads far slower than the same
/// control points do in CSS. The result is intentionally not clamped: the
/// expressive curves overshoot past 1.0, and that overshoot is the bounce.
pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let (cx, cy) = (3.0 * x1, 3.0 * y1);
    let (bx, by) = (3.0 * (x2 - x1) - cx, 3.0 * (y2 - y1) - cy);
    let (ax, ay) = (1.0 - cx - bx, 1.0 - cy - by);

    let sample_x = |s: f32| ((ax * s + bx) * s + cx) * s;
    let sample_y = |s: f32| ((ay * s + by) * s + cy) * s;
    let slope_x = |s: f32| (3.0 * ax * s + 2.0 * bx) * s + cx;

    // Newton-Raphson first (the curve is smooth and monotonic in x for the
    // M3 control points), bisection as the fallback.
    let mut s = t;
    for _ in 0..8 {
        let error = sample_x(s) - t;
        if error.abs() < 1e-6 {
            return sample_y(s);
        }
        let slope = slope_x(s);
        if slope.abs() < 1e-6 {
            break;
        }
        s = (s - error / slope).clamp(0.0, 1.0);
    }

    let (mut low, mut high) = (0.0f32, 1.0f32);
    s = t;
    for _ in 0..32 {
        let x = sample_x(s);
        if (x - t).abs() < 1e-6 {
            break;
        }
        if x < t {
            low = s;
        } else {
            high = s;
        }
        s = (low + high) / 2.0;
    }
    sample_y(s)
}

/// Sample a bezier by control points.
pub fn sample_bezier(bezier: [f32; 4], t: f32) -> f32 {
    cubic_bezier(bezier[0], bezier[1], bezier[2], bezier[3], t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_tokens_resolve_by_name() {
        assert_eq!(
            builtin_token("expressive_fast_spatial"),
            Some(EXPRESSIVE_FAST_SPATIAL)
        );
        assert_eq!(
            builtin_token("expressive_default_spatial"),
            Some(EXPRESSIVE_DEFAULT_SPATIAL)
        );
        assert_eq!(builtin_token("standard_spatial"), None);
    }

    #[test]
    fn curves_start_at_zero_and_end_at_one() {
        for (_, token) in BUILTIN_TOKENS {
            for t in [0.0f32, 1.0] {
                let y = sample_bezier(token.bezier, t);
                assert!((y - t).abs() < 1e-3, "{token:?} at {t} -> {y}");
            }
        }
    }

    #[test]
    fn spatial_tokens_overshoot() {
        // The expressive bounce: the curve must travel past 1.0 somewhere in
        // the middle of the run, then settle back to 1.0.
        for (_, token) in [
            ("fast", EXPRESSIVE_FAST_SPATIAL),
            ("default", EXPRESSIVE_DEFAULT_SPATIAL),
            ("slow", EXPRESSIVE_SLOW_SPATIAL),
        ] {
            let peak = (1..=99)
                .map(|step| sample_bezier(token.bezier, step as f32 / 100.0))
                .fold(0.0f32, f32::max);
            assert!(peak > 1.0, "{token:?} never overshoots");
        }
    }

    #[test]
    fn easing_aliases_resolve() {
        assert_eq!(resolve_easing("linear"), [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(resolve_easing("Ease-Out"), [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(resolve_easing("0.1,0.2,0.3,0.4"), [0.1, 0.2, 0.3, 0.4]);
        assert_eq!(resolve_easing("junk"), EXPRESSIVE_DEFAULT_SPATIAL.bezier);
    }
}
