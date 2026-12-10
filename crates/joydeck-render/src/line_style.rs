use joydeck_model::style::{Compound, Gradient, LineCap, LineJoin};
use kurbo::{Affine, BezPath, Cap, Join, ParamCurveArclen, Shape, Stroke};
use vello_cpu::{RenderContext, peniko};

use super::{
    Ctx, Fill, Line, Rgba, color, compound, paint, scale_of, stroke_dashes::square_dash_ends,
};

/// Paint presentation outlines in the line's own coordinate system.
#[allow(clippy::too_many_arguments)]
pub(crate) fn stroke(
    ctx: &mut RenderContext,
    rctx: &Ctx,
    line: &Line,
    ph: Option<Rgba>,
    path: &BezPath,
    extent: Option<&BezPath>,
    transform: Affine,
    weight: f64,
    alpha: f64,
) {
    let scale = scale_of(transform);
    let safe_scale = scale.max(1e-6);
    let width = weight.max(0.5 / safe_scale);
    let cap = match line.cap.unwrap_or_default() {
        LineCap::Round => Cap::Round,
        LineCap::Square => Cap::Square,
        LineCap::Flat => Cap::Butt,
    };
    let join = match line.join.unwrap_or_default() {
        LineJoin::Miter => Join::Miter,
        LineJoin::Bevel => Join::Bevel,
        LineJoin::Round => Join::Round,
    };
    let mut outline = Stroke::new(width)
        .with_join(join)
        .with_miter_limit(8.0)
        .with_caps(cap);

    let dashes = line.dash.as_ref().and_then(|dash| {
        let authored_width = weight.max(0.75);
        let lengths = dash
            .pattern()
            .iter()
            .map(|length| length * authored_width)
            .collect();
        let segments = limit_dash_count(path, dash_with_caps(lengths, cap, width));
        (!segments.is_empty() && segments.iter().all(|length| *length > 0.0)).then_some(segments)
    });
    let square_ends = dashes.is_some() && cap == Cap::Square;
    if let Some(lengths) = dashes.as_ref() {
        if square_ends {
            outline = outline.with_caps(Cap::Butt);
        }
        outline = outline.with_dashes(0.0, lengths.iter().copied());
    }

    let brush = stroke_brush(
        rctx,
        line.fill.as_ref(),
        ph,
        extent.unwrap_or(path),
        weight,
        alpha,
    );
    ctx.set_transform(transform);
    ctx.set_paint(brush);

    let profile = line.compound.unwrap_or_default();
    if profile != Compound::Single && weight * scale >= 1.5 {
        let tolerance = 0.1 / safe_scale;
        for &(left, right) in compound::bands(profile) {
            let mut band = outline.clone();
            band.width = (right - left) * weight;
            let displacement = ((left + right) * 0.5 - 0.5) * weight;
            ctx.set_stroke(band);
            ctx.stroke_path(&compound::offset(path, displacement, tolerance));
        }
    } else {
        ctx.set_stroke(outline);
        ctx.stroke_path(path);
        if let Some(lengths) = dashes.filter(|_| square_ends) {
            ctx.fill_path(&square_dash_ends(path, &lengths, width));
        }
    }
}

pub(super) fn stroke_brush(
    context: &Ctx,
    fill: Option<&Fill>,
    theme: Option<Rgba>,
    reference: &BezPath,
    width: f64,
    alpha: f64,
) -> vello_cpu::PaintType {
    match fill {
        Some(Fill::Solid { color: value }) => color(context.color(value, theme), alpha).into(),
        Some(Fill::Gradient(g)) if !g.stops.is_empty() => {
            line_gradient(context, g, theme, reference, width, alpha).into()
        }
        _ => color(Rgba::BLACK, alpha).into(),
    }
}

fn line_gradient(
    context: &Ctx,
    gradient: &Gradient,
    placeholder: Option<Rgba>,
    reference: &BezPath,
    width: f64,
    alpha: f64,
) -> peniko::Gradient {
    let half = width * 0.5;
    let bounds = paint::tile_box(reference.bounding_box().inflate(half, half), gradient.tile);
    let resolved = gradient
        .stops
        .iter()
        .map(|stop| (stop.pos, context.color(&stop.color, placeholder)))
        .collect();
    paint::gradient(&gradient.shape, resolved, bounds, alpha)
}

/// A round cap occupies half a stroke width at either end of a visible dash.
pub(crate) fn dash_with_caps(mut lengths: Vec<f64>, cap: Cap, width: f64) -> Vec<f64> {
    if cap == Cap::Round && lengths.len().is_multiple_of(2) && width.is_finite() && width > 0.0 {
        for [mark, gap] in lengths.as_chunks_mut::<2>().0 {
            *mark = (*mark - width).max(width * 1e-3);
            *gap += width;
        }
    }
    lengths
}

pub(crate) const MAX_DASHES: f64 = 20_000.0;

/// Enlarge subpixel periods uniformly to bound outline expansion.
pub(crate) fn limit_dash_count(path: &BezPath, mut lengths: Vec<f64>) -> Vec<f64> {
    let period = lengths.iter().sum::<f64>();
    if period.is_finite() && period > 0.0 {
        let length = path
            .segments()
            .map(|segment| segment.arclen(1e-2))
            .sum::<f64>();
        if !length.is_finite() {
            return Vec::new();
        }
        let copies = length / period;
        if copies > MAX_DASHES {
            let stretch = copies / MAX_DASHES;
            for length in &mut lengths {
                *length *= stretch;
            }
        }
    }
    lengths
}
