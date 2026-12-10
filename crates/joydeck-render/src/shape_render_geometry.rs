//! Resolve the shape geometry shared by editing, slide playback and output.

use super::*;

pub(crate) fn color(value: Rgba, opacity: f64) -> peniko::Color {
    let alpha = f64::from(value.a) * opacity.clamp(0.0, 1.0);
    peniko::Color::from_rgba8(value.r, value.g, value.b, alpha.round() as u8)
}

pub(crate) fn shade(color: Rgba, fill: FillMode) -> Rgba {
    let (tone, mix) = match fill {
        FillMode::Lighten => (Rgba::WHITE, 0.4),
        FillMode::LightenLess => (Rgba::WHITE, 0.2),
        FillMode::Darken => (Rgba::BLACK, 0.4),
        FillMode::DarkenLess => (Rgba::BLACK, 0.2),
        _ => return color,
    };
    color.lerp(tone.with_alpha(color.a), mix)
}

pub fn shape_geometry(shape: &Shape, width: f64, height: f64) -> Geometry {
    geometry_at_size(&shape.geom, width, height)
}

pub(crate) fn geometry_at_size(geometry: &Geom, width: f64, height: f64) -> Geometry {
    let paths = match geometry {
        Geom::Preset { name, adj } => {
            if let Some(geometry) = preset::build(name, width, height, adj)
                .or_else(|| preset::build("rect", width, height, &[]))
            {
                return geometry;
            }
            Vec::new()
        }
        Geom::Custom { paths } => paths
            .iter()
            .map(|source| {
                let axis_scale = |extent: f64, stored: f64| {
                    extent
                        / if stored > 0.0 {
                            stored
                        } else {
                            extent.max(1e-9)
                        }
                };
                let matrix = Affine::scale_non_uniform(
                    axis_scale(width, source.w),
                    axis_scale(height, source.h),
                );
                let path = joydeck_geom::custom_path::segments(&source.d)
                    .map(|element| matrix * element)
                    .collect();
                SubPath {
                    path,
                    fill: source.fill,
                    stroke: source.stroke,
                    even_odd: true,
                }
            })
            .collect(),
    };
    Geometry {
        paths,
        text_rect: Rect::new(0.0, 0.0, width, height),
        handles: Vec::new(),
        sites: Vec::new(),
    }
}

pub fn parse_path(encoded: &str) -> BezPath {
    joydeck_geom::custom_path::segments(encoded).collect()
}

pub fn camera_turn(ctx: &Ctx, shape: &Shape, width: f64, height: f64) -> Option<Affine> {
    match shape.kind {
        ShapeKind::Group { .. } | ShapeKind::Table(_) | ShapeKind::Chart(_) => None,
        _ => {
            let (effects, _) = resolve::effects(ctx, shape);
            let raw = effects.as_ref()?.raw3d.as_deref()?;
            camera::affine(&camera::from_raw(raw)?, width, height)
        }
    }
}

/// Resolve the uncropped image bounds inside the visible picture frame.
pub fn crop_dest(frame: Rect, [left, top, right, bottom]: [f64; 4]) -> Rect {
    let normalize = |crop: f64| {
        if crop.is_finite() {
            crop.clamp(-10.0, 0.99)
        } else {
            0.0
        }
    };
    let axis = |start: f64, length: f64, before: f64, after: f64| {
        let before = normalize(before);
        let span = (1.0 - before - normalize(after)).max(1e-6);
        let extent = length / span;
        let origin = start - before * extent;
        (origin, origin + extent)
    };
    let (x0, x1) = axis(frame.x0, frame.width(), left, right);
    let (y0, y1) = axis(frame.y0, frame.height(), top, bottom);
    Rect::new(x0, y0, x1, y1)
}

pub(crate) fn border_outside(picture: bool, effects: Option<&Effects>) -> bool {
    let scene_bevel = effects
        .filter(|fx| fx.bevel.is_some())
        .and_then(|fx| fx.raw3d.as_deref())
        .is_some_and(|scene| scene.contains("scene3d"));
    picture && !scene_bevel
}

pub(crate) fn outside_line(line: &Line, width: f64) -> Option<Line> {
    use joydeck_model::style::{Compound, Dash};
    if !matches!(line.compound, None | Some(Compound::Single)) {
        return None;
    }
    let mut line = line.clone();
    line.width = Some(2.0 * width);
    if let Some(dash) = line.dash.take() {
        let lengths = dash.pattern();
        let (pairs, remainder) = lengths.as_chunks::<2>();
        let mut pattern: Vec<_> = pairs
            .iter()
            .map(|pair| (pair[0] / 2.0, pair[1] / 2.0))
            .collect();
        if let [last] = remainder {
            pattern.push((*last / 2.0, 0.0));
        }
        line.dash = Some(Dash::Custom { pattern });
    }
    Some(line)
}

pub(crate) struct Caster<'a> {
    pub(crate) line: std::borrow::Cow<'a, Line>,
    pub(crate) ph: Option<Rgba>,
    pub(crate) alpha: f64,
    pub(crate) base: Affine,
    pub(crate) rel: Affine,
}

pub(crate) fn fill_opacity(
    ctx: &Ctx,
    fill: &Option<Fill>,
    placeholder: Option<Rgba>,
) -> Option<f64> {
    let alpha = |color| f64::from(ctx.color(color, placeholder).a);
    Some(match fill.as_ref()? {
        Fill::None => return None,
        Fill::Solid { color } => alpha(color) / 255.0,
        Fill::Gradient(gradient) if !gradient.stops.is_empty() => {
            gradient
                .stops
                .iter()
                .map(|stop| alpha(&stop.color) / 255.0)
                .sum::<f64>()
                / gradient.stops.len() as f64
        }
        _ => 1.0,
    })
}

pub(crate) fn shadow_local(
    shadow: &joydeck_model::style::Shadow,
    width: f64,
    height: f64,
) -> Affine {
    let (x, y) = match shadow.align.as_str() {
        "tl" => (0.0, 0.0),
        "t" => (0.5, 0.0),
        "tr" => (1.0, 0.0),
        "l" => (0.0, 0.5),
        "r" => (1.0, 0.5),
        "bl" => (0.0, 1.0),
        "b" => (0.5, 1.0),
        "br" => (1.0, 1.0),
        _ => (0.5, 0.5),
    };
    let x_skew = shadow.kx.to_radians().tan();
    let y_skew = shadow.ky.to_radians().tan();
    let transform = Affine::new([
        shadow.sx,
        shadow.sy * y_skew,
        shadow.sx * x_skew,
        shadow.sy,
        0.0,
        0.0,
    ]);
    if transform.is_finite() {
        let center = Vec2::new(width * x, height * y);
        Affine::translate(center) * transform * Affine::translate(-center)
    } else {
        Affine::IDENTITY
    }
}

pub(crate) fn pre_translate(transform: Affine, delta: Vec2) -> Affine {
    Affine::translate(delta) * transform
}

pub(crate) fn scale_of(transform: Affine) -> f64 {
    transform.determinant().abs().sqrt()
}

pub(crate) fn blur(sigma: f64) -> Filter {
    let std_deviation = sigma.clamp(0.0, 500.0) as f32;
    Filter::from_primitive(FilterPrimitive::GaussianBlur {
        std_deviation,
        edge_mode: EdgeMode::None,
    })
}

pub(crate) fn drawable(geometry: &Geometry, matrix: Affine, width: f64, height: f64) -> bool {
    const MAX_DEVICE_EXTENT: f64 = 1e7;
    let mut bounds = Rect::new(0.0, 0.0, width, height);
    // Accumulate each control box directly. Concatenating the outlines would allocate a second path.
    for sub in &geometry.paths {
        if !sub.path.is_finite() {
            return false;
        }
        if !sub.path.is_empty() {
            bounds = bounds.union(sub.path.control_box());
        }
    }
    let pixels = matrix.transform_rect_bbox(bounds);
    pixels.is_finite() && pixels.width().max(pixels.height()) <= MAX_DEVICE_EXTENT
}
