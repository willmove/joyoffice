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
