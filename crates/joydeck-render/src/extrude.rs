//! 3-D extrusion (`a:sp3d extrusionH`, `a:extrusionClr`) seen through a turned camera, drawn in
//! 2-D: quads join the shape's outline on its front face to the same outline on its back face (the
//! camera's view of the depth axis), and the face is drawn on top as usual.
//!
//! Each side (one quad per flattened outline edge) is lit for its own normal by the shape's light
//! rig and material, and the sides are drawn farthest first. Without a turned camera an extrusion
//! points at the viewer and nothing of it shows.

use joydeck_color::{Rgba, SchemeSlot};
use joydeck_model::ColorRef;
use joydeck_model::resolve::Ctx;
use kurbo::{Affine, BezPath, PathEl, Point, Shape, Stroke, Vec2};
use vello_cpu::RenderContext;

use crate::camera::{self, Camera};
use crate::light::Lighting;

/// Outlines with more edges than this (after flattening) are not extruded.
const MAX_EDGES: usize = 4096;

/// An extrusion: its depth in points and its own colour, if set.
#[derive(Clone, Debug, PartialEq)]
pub struct Extrusion {
    pub depth: f64,
    pub color: Option<ColorRef>,
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let s = tag.find(&key)? + key.len();
    let rest = tag.get(s..)?;
    rest.get(..rest.find('"')?)
}

/// The extrusion in 3-D XML kept from the file (`a:sp3d extrusionH="…"` with an `a:scene3d`).
pub fn from_raw(raw: &str) -> Option<Extrusion> {
    if !raw.contains("scene3d") {
        return None;
    }
    let i = raw.find("sp3d ")?;
    let tag = raw.get(i..)?;
    let tag = tag.get(..tag.find('>')?)?;
    let depth = attr(tag, "extrusionH")?.parse::<f64>().ok()? / 12700.0;
    if !(depth.is_finite() && depth > 0.01) {
        return None;
    }
    let color = color_in(raw, "extrusionClr");
    Some(Extrusion {
        depth: depth.min(4000.0),
        color,
    })
}

/// The colour in the first `<a:{name}>` element of `raw` (an `srgbClr` or a `schemeClr`).
fn color_in(raw: &str, name: &str) -> Option<ColorRef> {
    let j = raw.find(&format!("{name}>"))?;
    let body = raw.get(j..)?;
    let end = body
        .find(&format!("/a:{name}"))
        .or_else(|| body.find(&format!("/{name}")))
        .unwrap_or(body.len());
    let body = body.get(..end)?;
    if let Some(k) = body.find("srgbClr ") {
        let v = attr(body.get(k..)?, "val")?;
        let n = u32::from_str_radix(v, 16).ok()?;
        Some(ColorRef::rgb(Rgba::rgb(
            (n >> 16) as u8,
            (n >> 8) as u8,
            n as u8,
        )))
    } else if let Some(k) = body.find("schemeClr ") {
        SchemeSlot::from_xml(attr(body.get(k..)?, "val")?).map(ColorRef::scheme)
    } else {
        None
    }
}

/// A 3-D contour: a band of `width` points around the shape's outline (`a:sp3d contourW`,
/// `a:contourClr`), drawn behind the face so only its outer half shows past the outline.
#[derive(Clone, Debug, PartialEq)]
pub struct Contour {
    pub width: f64,
    pub color: Option<ColorRef>,
}

/// The contour in 3-D XML kept from the file, if it has one.
pub fn contour_from_raw(raw: &str) -> Option<Contour> {
    let i = raw.find("sp3d ")?;
    let tag = raw.get(i..)?;
    let tag = tag.get(..tag.find('>')?)?;
    let width = attr(tag, "contourW")?.parse::<f64>().ok()? / 12700.0;
    if !(width.is_finite() && width > 0.01) {
        return None;
    }
    Some(Contour {
        width: width.min(2000.0),
        color: color_in(raw, "contourClr"),
    })
}

/// Draw `c` around `outline` (shape space, mapped by `m`), lit as a surface facing the viewer.
pub fn draw_contour(
    ctx: &mut RenderContext,
    outline: &BezPath,
    m: Affine,
    width: f64,
    color: Rgba,
    lit: &Lighting,
) {
    ctx.set_transform(m);
    ctx.set_paint(crate::color(lit.shade(color, [0.0, 0.0, 1.0]), 1.0));
    ctx.set_stroke(kurbo::Stroke::new(2.0 * width).with_join(kurbo::Join::Round));
    ctx.stroke_path(outline);
}

/// The camera's view of the depth axis: where the back face sits relative to the front face, in
/// the turned shape's space (the space `camera::affine` maps into).
pub fn back_offset(c: &Camera, depth: f64, w: f64, h: f64) -> Vec2 {
    let size = w.max(h);
    camera::project3(c, 0.0, 0.0, -depth, size) - camera::project3(c, 0.0, 0.0, 0.0, size)
}

/// The side colour before lighting: the extrusion colour, or the face's.
pub fn side_color(rctx: &Ctx, e: &Extrusion, face: Option<Rgba>) -> Rgba {
    e.color
        .as_ref()
        .map(|c| rctx.color(c, face))
        .or(face)
        .unwrap_or(Rgba::rgb(0x80, 0x80, 0x80))
}

/// Draw the sides of `outline` (shape space, `w` × `h`): one quad per edge between the front face
/// and the back face, each lit by `lit` for its own normal as camera `cam` sees it, farthest first.
/// `pre` maps the turned shape's space to the output and `turn` is the camera's turn.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    ctx: &mut RenderContext,
    outline: &BezPath,
    w: f64,
    h: f64,
    cam: &Camera,
    depth: f64,
    pre: Affine,
    turn: Affine,
    side: Rgba,
    lit: &Lighting,
) {
    let offset = back_offset(cam, depth, w, h);
    let px = (pre * offset.to_point() - pre * kurbo::Point::ZERO).hypot();
    if !px.is_finite() || px < 0.25 {
        return;
    }
    struct Side {
        front: [Point; 2],
        depth: f64,
        color: Rgba,
    }

    let mut sides = Vec::new();
    for ring in crate::contour::closed_rings(outline) {
        if ring.len() > MAX_EDGES {
            continue;
        }
        let orientation = if crate::contour::clockwise(&ring) {
            1.0
        } else {
            -1.0
        };
        for pair in ring.windows(2) {
            let a = pair[0];
            let b = pair[1];
            let edge = b - a;
            let length = edge.hypot();
            if !length.is_finite() || length < 1e-9 {
                continue;
            }
            let outward = (Vec2::new(edge.y, -edge.x) / length) * orientation;
            let normal = camera::rotate(cam, [outward.x, outward.y, 0.0]);
            if normal[2] < -0.02 {
                continue;
            }
            let mid = a.midpoint(b);
            sides.push(Side {
                front: [turn * a, turn * b],
                depth: camera::rotate(cam, [mid.x - w / 2.0, mid.y - h / 2.0, -depth / 2.0])[2],
                color: lit.shade(side, normal),
            });
        }
    }
    sides.sort_by(|a, b| a.depth.total_cmp(&b.depth));
    ctx.set_transform(pre);
    ctx.set_stroke(Stroke::new(0.6 / crate::scale_of(pre).max(1e-6)));
    let mut path = BezPath::new();
    for face in sides {
        let [a, b] = face.front;
        path.truncate(0);
        path.move_to(a);
        path.line_to(b);
        path.line_to(b + offset);
        path.line_to(a + offset);
        path.close_path();
        ctx.set_paint(crate::color(face.color, 1.0));
        ctx.fill_path(&path);
        // Close the antialiasing seams between adjacent faces.
        ctx.stroke_path(&path);
    }
}

pub(super) fn wireframe_back(raw: &str, preset: &str, w: f64, h: f64, pt: f64) -> Affine {
    let Some(extrusion) = from_raw(raw) else {
        return Affine::IDENTITY;
    };
    let depth = extrusion.depth * pt;
    if let Some(cam) = camera::from_raw(raw)
        && let Some(turn) = camera::affine(&cam, w, h)
        && turn.determinant().abs() > 1e-9
    {
        let inverse = turn.inverse();
        let offset = inverse * back_offset(&cam, depth, w, h).to_point() - inverse * Point::ZERO;
        return Affine::translate(offset);
    }

    // Fixed-front projections measured on PowerPoint 16. The named diagonal
    // and cardinal directions have the same shear length on oblique cameras.
    let (direction, shear, distance) = if let Some(direction) = preset.strip_prefix("legacyOblique")
    {
        (direction, 0.5, 0.0)
    } else if let Some(direction) = preset.strip_prefix("oblique") {
        (direction, 0.3, 0.0)
    } else if let Some(direction) = preset.strip_prefix("legacyPerspective") {
        (direction, 0.22, 6.25 * w.max(h))
    } else {
        return Affine::IDENTITY;
    };
    let diagonal = if distance > 0.0 {
        1.0
    } else {
        std::f64::consts::FRAC_1_SQRT_2
    };
    let axis = match direction {
        "TopLeft" => (-diagonal, -diagonal),
        "Top" => (0.0, -1.0),
        "TopRight" => (diagonal, -diagonal),
        "Left" => (-1.0, 0.0),
        "Right" => (1.0, 0.0),
        "BottomLeft" => (-diagonal, diagonal),
        "Bottom" => (0.0, 1.0),
        "BottomRight" => (diagonal, diagonal),
        _ => (0.0, 0.0),
    };
    let offset = Vec2::new(axis.0, axis.1) * (depth * shear);
    if distance <= 0.0 {
        return Affine::translate(offset);
    }
    let center = Vec2::new(w * 0.5, h * 0.5);
    let scale = distance / (distance + depth);
    Affine::translate(center + offset * scale) * Affine::scale(scale) * Affine::translate(-center)
}

fn wireframe_path(outline: &BezPath, back: Affine, pt: f64) -> BezPath {
    let mut edges = outline.clone();
    if back == Affine::IDENTITY {
        return edges;
    }
    edges.extend(outline.iter().map(|element| back * element));
    if outline.elements().len() > MAX_EDGES {
        return edges;
    }
    let smooth = outline
        .elements()
        .iter()
        .any(|element| matches!(element, PathEl::QuadTo(..) | PathEl::CurveTo(..)));
    let mut budget = 512;
    let front = back.inverse();
    for ring in crate::contour::closed_rings(outline) {
        if ring.len() > MAX_EDGES {
            continue;
        }
        if !smooth {
            for &point in &ring[..ring.len() - 1] {
                edges.move_to(point);
                edges.line_to(back * point);
            }
            continue;
        }

        // Sample curved side edges at fixed point intervals. Keep the back
        // and front outlines open, without diagonals through their interiors.
        let step = (8.0 * pt).max(0.25);
        let mut distance = 0.0;
        let mut next = 0.0;
        for pair in ring.windows(2) {
            let segment = pair[1] - pair[0];
            let length = segment.hypot();
            if length <= f64::EPSILON {
                continue;
            }
            while next < distance + length && budget > 0 {
                let point = pair[0] + segment * ((next - distance) / length);
                let mid = point.midpoint(back * point);
                if outline.winding(mid) == 0 || outline.winding(front * mid) == 0 {
                    edges.move_to(point);
                    edges.line_to(back * point);
                }
                next += step;
                budget -= 1;
            }
            if budget == 0 {
                break;
            }
            distance += length;
        }
        if budget == 0 {
            break;
        }
    }
    edges
}

pub(super) fn draw_wireframe(
    ctx: &mut RenderContext,
    outline: &BezPath,
    transform: Affine,
    back: Affine,
    pt: f64,
) {
    ctx.set_transform(transform);
    ctx.set_paint(crate::color(Rgba::rgb(0, 0, 0), 1.0));
    // Native wireframes use a narrow fixed-width pen, including curves,
    // independent of the drawing's visible or hidden line width.
    ctx.set_stroke(Stroke::new(1.375 * pt));
    ctx.stroke_path(&wireframe_path(outline, back, pt));
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "Test assertions"
)]
mod tests {
    use super::*;

    #[test]
    fn legacy_wireframe_keeps_front_back_and_corner_edges() {
        let rect = kurbo::Rect::new(0.0, 0.0, 135.0, 108.0).to_path(0.125);
        let raw = r#"<a:scene3d><a:camera prst="legacyObliqueTopRight"/></a:scene3d><a:sp3d prstMaterial="legacyWireframe" extrusionH="406400"/>"#;
        let back = wireframe_back(raw, "legacyObliqueTopRight", 135.0, 108.0, 1.0);
        let shift = 16.0 * std::f64::consts::FRAC_1_SQRT_2;
        assert_eq!(back * Point::ZERO, Point::new(shift, -shift));
        let edges = wireframe_path(&rect, back, 1.0);
        assert_eq!(edges.elements().len(), rect.elements().len() * 2 + 8);
        assert_eq!(
            edges.bounding_box(),
            kurbo::Rect::new(0.0, -shift, 135.0 + shift, 108.0)
        );
    }

    #[test]
    fn wireframe_camera_shear_and_perspective_project_the_rear_face() {
        let raw = r#"<a:scene3d/><a:sp3d extrusionH="635000"/>"#;
        let rect = kurbo::Rect::new(0.0, 0.0, 120.0, 120.0);
        let cardinal = wireframe_back(raw, "legacyObliqueRight", 120.0, 120.0, 1.0);
        assert_eq!(cardinal * rect.center(), Point::new(85.0, 60.0));
        let modern = wireframe_back(raw, "obliqueTop", 120.0, 120.0, 1.0);
        assert_eq!(modern * rect.center(), Point::new(60.0, 45.0));
        let perspective = wireframe_back(raw, "legacyPerspectiveFront", 120.0, 120.0, 1.0);
        assert_eq!(perspective * rect.center(), rect.center());
        assert_eq!(perspective.transform_rect_bbox(rect).width(), 112.5);
    }

    #[test]
    fn reads_depth_and_colour() {
        let raw = r#"<a:scene3d><a:camera prst="isometricOffAxis2Left"/><a:lightRig rig="threePt" dir="t"/></a:scene3d><a:sp3d extrusionH="381000"><a:extrusionClr><a:srgbClr val="C00000"/></a:extrusionClr></a:sp3d>"#;
        let e = from_raw(raw).unwrap();
        assert!((e.depth - 30.0).abs() < 1e-9);
        assert_eq!(e.color, Some(ColorRef::rgb(Rgba::rgb(0xC0, 0, 0))));
        assert!(
            from_raw(r#"<a:sp3d extrusionH="381000"/>"#).is_none(),
            "no scene: drawn flat"
        );
        assert!(from_raw(r#"<a:scene3d/><a:sp3d/>"#).is_none());
    }

    #[test]
    fn the_back_face_goes_away_from_the_viewer() {
        // Turned left about the vertical axis, the back face shows to the right... of the turned
        // face for a positive longitude, and nothing for a front camera.
        let c = Camera {
            lat: 0.0,
            lon: 30.0,
            rev: 0.0,
            dist: 0.0,
        };
        let o = back_offset(&c, 20.0, 100.0, 50.0);
        assert!((o.x.abs() - 10.0).abs() < 1e-9 && o.y.abs() < 1e-9, "{o:?}");
        let front = Camera {
            lat: 0.0,
            lon: 0.0,
            rev: 0.0,
            dist: 0.0,
        };
        assert!(back_offset(&front, 20.0, 100.0, 50.0).hypot() < 1e-9);
    }
}
