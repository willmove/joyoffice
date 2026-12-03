use super::*;
use crate::line_style::line_gradient;

fn end_points(path: &BezPath) -> Option<((Point, Point), (Point, Point))> {
    let points = || {
        path.elements().iter().flat_map(|element| {
            let slots = match *element {
                PathEl::MoveTo(p) | PathEl::LineTo(p) => [Some(p), None, None],
                PathEl::QuadTo(a, b) => [Some(a), Some(b), None],
                PathEl::CurveTo(a, b, c) => [Some(a), Some(b), Some(c)],
                PathEl::ClosePath => [None; 3],
            };
            slots.into_iter().flatten()
        })
    };
    let mut front = points();
    let first = front.next()?;
    let second = front.next()?;
    let near_start = std::iter::once(second)
        .chain(front)
        .find(|p| (*p - first).hypot() > 1e-6)
        .unwrap_or(second);

    let mut back = points().rev();
    let last = back.next()?;
    let previous = back.next()?;
    let near_end = std::iter::once(previous)
        .chain(back)
        .find(|p| (*p - last).hypot() > 1e-6)
        .unwrap_or(previous);
    Some(((first, near_start), (last, near_end)))
}

/// An arrowhead's width and length for a line `lw` wide. PowerPoint sizes them in multiples of
/// the line width (small 2, medium 3, large 5), but never smaller than for a 2 pt line.
pub(crate) fn head_size(e: &joydeck_model::style::LineEnd, lw: f64) -> (f64, f64) {
    let sz = |s: &str| match s {
        "sm" => 2.0,
        "lg" => 5.0,
        _ => 3.0,
    };
    let k = lw.max(2.0);
    (sz(&e.w) * k, sz(&e.len) * k)
}

/// How far back from the tip an open arrowhead's legs (`lw` wide) meet along their centre lines:
/// PowerPoint puts the outside of the point, not the legs' centre lines, on the line's end.
fn open_arrow_setback(wl: f64, ll: f64, lw: f64) -> f64 {
    let half = (wl / 2.0).atan2(ll);
    if half.sin() > 1e-6 {
        (lw / 2.0 / half.sin()).min(ll)
    } else {
        0.0
    }
}

/// How much of a `lw`-wide line to leave off at its start and end, under its arrowheads: up to
/// a triangle's base, into a stealth arrow's notch far enough for its barbs to cover the line's
/// corners, and to where an open arrow's legs meet. Ovals and diamonds sit on the end itself.
pub(crate) fn head_trims(line: &Line, lw: f64) -> (f64, f64) {
    // A square cap reaches half a width past the line's end: leave that off too.
    let cap = if line.cap == Some(joydeck_model::style::LineCap::Square) {
        lw / 2.0
    } else {
        0.0
    };
    let trim = |e: &Option<joydeck_model::style::LineEnd>| {
        let Some(e) = e else { return 0.0 };
        let (wl, ll) = head_size(e, lw);
        match e.kind.as_str() {
            "triangle" => ll + cap,
            "stealth" => (ll * (0.6 + 0.4 * lw / wl.max(1e-9))).min(ll) + cap,
            "arrow" => open_arrow_setback(wl, ll, lw.max(0.75)) + cap,
            _ => 0.0,
        }
    };
    (trim(&line.head), trim(&line.tail))
}

/// `path` with `start` left off the beginning of its first sub-path and `end` off the end of its
/// last (by arc length), where those are open. A sub-path shorter than its trims disappears.
pub(crate) fn trim_ends(path: &BezPath, start: f64, end: f64) -> BezPath {
    use kurbo::{ParamCurve, ParamCurveArclen};
    const ACC: f64 = 1e-3;
    let elements = path.elements();
    let mut starts = elements
        .iter()
        .enumerate()
        .skip(1)
        .filter_map(|(i, element)| matches!(element, PathEl::MoveTo(_)).then_some(i))
        .chain(std::iter::once(elements.len()));
    let mut begin = 0;
    let mut out = BezPath::new();
    let mut segments = Vec::new();
    for stop in &mut starts {
        let mut origin = Point::ZERO;
        let mut position = Point::ZERO;
        let mut closed = false;
        segments.clear();
        for &element in &elements[begin..stop] {
            let segment = match element {
                PathEl::MoveTo(p) => {
                    origin = p;
                    position = p;
                    continue;
                }
                PathEl::ClosePath => {
                    closed = true;
                    position = origin;
                    continue;
                }
                PathEl::LineTo(p) => kurbo::PathSeg::Line(kurbo::Line::new(position, p)),
                PathEl::QuadTo(a, p) => kurbo::PathSeg::Quad(kurbo::QuadBez::new(position, a, p)),
                PathEl::CurveTo(a, b, p) => {
                    kurbo::PathSeg::Cubic(kurbo::CubicBez::new(position, a, b, p))
                }
            };
            position = segment.end();
            segments.push(segment);
        }
        let (mut lo, mut hi) = (0, segments.len());
        if !closed && begin == 0 && start > 0.0 {
            let mut remaining = start;
            while lo < hi {
                let segment = &mut segments[lo];
                let length = segment.arclen(ACC);
                if length > remaining {
                    *segment = segment.subsegment(segment.inv_arclen(remaining, ACC)..1.0);
                    break;
                }
                remaining -= length;
                lo += 1;
            }
        }
        if !closed && stop == elements.len() && end > 0.0 {
            let mut remaining = end;
            while lo < hi {
                let segment = &mut segments[hi - 1];
                let length = segment.arclen(ACC);
                if length > remaining {
                    *segment = segment.subsegment(0.0..segment.inv_arclen(length - remaining, ACC));
                    break;
                }
                remaining -= length;
                hi -= 1;
            }
        }
        let kept = &segments[lo..hi];
        begin = stop;
        let Some(first) = kept.first() else { continue };
        out.move_to(first.start());
        for segment in kept {
            match segment {
                kurbo::PathSeg::Line(l) => out.line_to(l.p1),
                kurbo::PathSeg::Quad(q) => out.quad_to(q.p1, q.p2),
                kurbo::PathSeg::Cubic(c) => out.curve_to(c.p1, c.p2, c.p3),
            }
        }
        if closed {
            out.close_path();
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn arrowheads(
    ctx: &mut RenderContext,
    rctx: &Ctx,
    line: &Line,
    ph: Option<Rgba>,
    geo: &Geometry,
    rel: Affine,
    m: Affine,
    lw: f64,
) {
    let Some(sp) = geo.paths.iter().find(|p| p.stroke) else {
        return;
    };
    let Some(((a, a2), (b, b2))) = end_points(&sp.path) else {
        return;
    };
    // The outline's ends in the space the arrowheads are sized and drawn in.
    let (a, a2, b, b2) = (rel * a, rel * a2, rel * b, rel * b2);
    let col = match &line.fill {
        Some(Fill::Solid { color: c }) => rctx.color(c, ph),
        _ => Rgba::BLACK,
    };
    // A gradient line's heads take the gradient where they are.
    let grad = match &line.fill {
        Some(Fill::Gradient(g)) if !g.stops.is_empty() => {
            let mut moved = sp.path.clone();
            moved.apply_affine(rel);
            Some(line_gradient(rctx, g, ph, &moved, lw, 1.0))
        }
        _ => None,
    };
    let set_paint = |ctx: &mut RenderContext| match &grad {
        Some(g) => ctx.set_paint(g.clone()),
        None => ctx.set_paint(color(col, 1.0)),
    };
    for (end, tip, from) in [(&line.head, a, a2), (&line.tail, b, b2)] {
        let Some(e) = end else { continue };
        if e.kind == "none" {
            continue;
        }
        let (wl, ll) = head_size(e, lw);
        let dir = (tip - from).normalize();
        if !dir.x.is_finite() {
            continue;
        }
        let n = Vec2::new(-dir.y, dir.x);
        let base = tip - dir * ll;
        let mut p = BezPath::new();
        match e.kind.as_str() {
            "oval" => {
                let c = kurbo::Ellipse::new(tip, (ll / 2.0, wl / 2.0), dir.y.atan2(dir.x));
                p = c.to_path(0.05);
            }
            "diamond" => {
                p.move_to(tip + dir * ll / 2.0);
                p.line_to(tip + n * wl / 2.0);
                p.line_to(tip - dir * ll / 2.0);
                p.line_to(tip - n * wl / 2.0);
                p.close_path();
            }
            "stealth" => {
                p.move_to(tip);
                p.line_to(base + n * wl / 2.0);
                p.line_to(tip - dir * ll * 0.6);
                p.line_to(base - n * wl / 2.0);
                p.close_path();
            }
            "arrow" => {
                // Legs the line's width with round ends, meeting in a sharp point whose outside is
                // on the line's end.
                let leg = lw.max(0.75);
                let back = dir * open_arrow_setback(wl, ll, leg);
                let mut o = BezPath::new();
                o.move_to(base + n * wl / 2.0 - back);
                o.line_to(tip - back);
                o.line_to(base - n * wl / 2.0 - back);
                ctx.set_transform(m);
                set_paint(ctx);
                ctx.set_stroke(
                    kurbo::Stroke::new(leg)
                        .with_join(kurbo::Join::Miter)
                        .with_miter_limit(100.0)
                        .with_caps(kurbo::Cap::Round),
                );
                ctx.stroke_path(&o);
                continue;
            }
            _ => {
                p.move_to(tip);
                p.line_to(base + n * wl / 2.0);
                p.line_to(base - n * wl / 2.0);
                p.close_path();
            }
        }
        ctx.set_transform(m);
        set_paint(ctx);
        ctx.fill_path(&p);
    }
}
