//! PresentationML direction presets. PowerPoint and WPS encode the direction in
//! presetID, not presetSubtype. Explicit geometry also lets other viewers play
//! the same path without relying on their own preset gallery.
use crate::{AnimClass, Animation};

pub const PRESETS: &[(&str, &str, u32)] = &[
    ("lines", "right", 63),
    ("lines", "down", 42),
    ("lines", "left", 35),
    ("lines", "up", 64),
    ("arcs", "right", 58),
    ("arcs", "down", 37),
    ("arcs", "left", 51),
    ("arcs", "up", 44),
    ("turns", "right", 36),
    ("turns", "down", 50),
    ("turns", "upRight", 57),
    ("turns", "up", 43),
];

/// Authored paths share the imported Animation::path and the presentation player's sampler.
/// Bound the editable polyline separately from the more permissive import parser.
pub const MAX_CUSTOM_POINTS: usize = 512;

/// Slide-relative offsets from the object's centre, never absolute canvas pixels. Quantize
/// on export to avoid serializing insignificant pointer noise or scientific notation.
pub fn custom_path(points: &[[f64; 2]]) -> Result<String, &'static str> {
    use std::fmt::Write as _;
    if !(2..=MAX_CUSTOM_POINTS).contains(&points.len()) || points[0] != [0., 0.] {
        return Err("a custom path must start at the origin and contain 2 to 512 points");
    }
    let mut path = String::from("M 0 0");
    let mut previous = [0., 0.];
    for point in &points[1..] {
        if !point.iter().all(|v| (-2.0..=2.0).contains(v)) {
            return Err("custom path coordinate outside two slide lengths");
        }
        let next = point.map(|v| (v * 1_000_000.).round() / 1_000_000. + 0.);
        if next == previous {
            return Err("empty segment in custom path");
        }
        write!(path, " L {} {}", next[0], next[1]).map_err(|_| "cannot format motion path")?;
        previous = next;
    }
    path.push_str(" E");
    Ok(path)
}

pub fn preset(id: u32) -> Option<(&'static str, &'static str)> {
    PRESETS.iter().find(|p| p.2 == id).map(|p| (p.0, p.1))
}

/// A line travels a quarter slide. An arc bows in the given direction;
/// a turn travels along one axis and rounds a corner onto the second axis.
fn geometry(id: u32) -> Option<&'static str> {
    Some(match id {
        63 => "M 0 0 L 0.25 0 E",
        42 => "M 0 0 L 0 0.25 E",
        35 => "M 0 0 L -0.25 0 E",
        64 => "M 0 0 L 0 -0.25 E",
        58 => "M 0 0 C 0.072 0.0833 0.072 0.1667 0 0.25 E",
        37 => "M 0 0 C 0.0833 0.072 0.1667 0.072 0.25 0 E",
        51 => "M 0 0 C -0.072 0.0833 -0.072 0.1667 0 0.25 E",
        44 => "M 0 0 C 0.0833 -0.072 0.1667 -0.072 0.25 0 E",
        36 => "M 0 0 L 0 0.125 C 0 0.194 0.056 0.25 0.125 0.25 L 0.25 0.25 E",
        50 => "M 0 0 L 0.125 0 C 0.194 0 0.25 0.056 0.25 0.125 L 0.25 0.25 E",
        57 => "M 0 0 L 0 -0.125 C 0 -0.194 0.056 -0.25 0.125 -0.25 L 0.25 -0.25 E",
        43 => "M 0 0 L 0.125 0 C 0.194 0 0.25 -0.056 0.25 -0.125 L 0.25 -0.25 E",
        _ => return None,
    })
}

pub fn set_direction(a: &mut Animation, direction: &str) -> Result<(), &'static str> {
    let &(_, _, id) = PRESETS
        .iter()
        .find(|p| a.class == AnimClass::Path && p.0 == a.effect && p.1 == direction)
        .ok_or("unsupported motion path or direction")?;
    let path = geometry(id).ok_or("missing motion path")?;
    a.preset_id = Some(id);
    a.preset_subtype = Some(0);
    a.option = direction.to_string();
    a.path = Some(path.into());
    Ok(())
}
